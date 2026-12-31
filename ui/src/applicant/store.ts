import { CoreError, call, on } from "../api/client";
import type { Applicant, ErrorCode, Facts } from "../api/types";

/** The code the core refuses each of these facts with. */
const reasons: readonly (readonly [keyof Facts, ErrorCode])[] = [
  ["email", "email_invalid"],
  ["phone", "phone_invalid"],
  ["linkedin", "not_a_web_link"],
  ["github", "not_a_web_link"],
  ["website", "not_a_web_link"],
];

export type Sends = { key: string; companies: readonly string[] };
type Failed = { error: unknown; retry: () => void };
export type Known = {
  phase: "known";
  /** What the user typed, which the core may still be saving. */
  applicant: Applicant;
  unsaved: Failed | undefined;
  /** Each fact that did not save for what it says, as the user typed it. */
  refused: ReadonlyMap<keyof Facts, { typed: string; code: ErrorCode }>;
  /** The question whose answer did not save. */
  unanswered: (Failed & { key: string }) | undefined;
  /** The question answered last, and the employers whose form the core sends for it. */
  sent?: Sends | undefined;
};
export type ApplicantState = { phase: "loading" } | { phase: "unopened"; error: unknown } | Known;
export type ApplicantStore = {
  read: () => ApplicantState;
  subscribe: (changed: () => void) => () => void;
  /** Reads the details again. */
  open: () => void;
  save: (patch: Partial<Facts>) => void;
  /** Keeps a text that its field can't turn into a fact, until the next save of that fact. */
  hold: (name: keyof Facts, typed: string) => void;
  /** Keeps the answer. When it `sends`, each form that waited for it alone goes out. */
  answer: (key: string, answer: string, sends: boolean) => void;
};

/** Keeps what the app puts in forms in step with the core, again each time a form moves. It asks nothing before the first `open`. */
export function startApplicant(): ApplicantStore {
  const watchers = new Set<() => void>();
  let state: ApplicantState = { phase: "loading" };
  let turns = Promise.resolve();
  let queued = 0;
  let kept: Applicant | undefined;

  function show(next: ApplicantState): void {
    state = next;
    for (const changed of watchers) {
      changed();
    }
  }

  function change(next: Partial<Known>): void {
    if (state.phase === "known") show({ ...state, ...next });
  }

  /** Does `ask` after the earlier ones. The screen shows the core's answer once no newer one waits. */
  function inTurn(ask: () => Promise<Applicant>, failed: (error: unknown) => void): void {
    queued += 1;
    turns = turns.then(async () => {
      try {
        kept = await ask();
      } catch (error: unknown) {
        reportError(error);
        failed(error);
      }
      queued -= 1;
      if (kept === undefined || queued > 0) return;
      if (state.phase === "known") change({ applicant: kept });
      else show({ phase: "known", applicant: kept, unsaved: undefined, refused: new Map(), unanswered: undefined });
    });
  }

  function save(patch: Partial<Facts>): void {
    if (state.phase !== "known") return;
    const { applicant } = state;
    const refused = new Map([...state.refused].filter(([name]) => !(name in patch)));
    change({ applicant: { ...applicant, facts: { ...applicant.facts, ...patch } }, refused });
    inTurn(
      async () => {
        const saved = await call("applicant.save", { ...(kept ?? applicant).facts, ...patch });
        change({ unsaved: undefined });
        return saved;
      },
      (error) => {
        if (!refuse(patch, error)) change({ unsaved: { error, retry: () => save(patch) } });
      },
    );
  }

  function hold(name: keyof Facts, typed: string, code: ErrorCode = "invalid_input"): void {
    if (state.phase === "known") change({ refused: new Map(state.refused).set(name, { typed, code }) });
  }

  /** Keeps what the user typed beside the reason, when the core refused a fact of `patch` for what it says. */
  function refuse(patch: Partial<Facts>, error: unknown): boolean {
    if (!(error instanceof CoreError)) return false;
    for (const [name, code] of reasons) {
      const typed = patch[name];
      if (typeof typed === "string" && code === error.code) {
        hold(name, typed, code);
        return true;
      }
    }
    return false;
  }

  function answer(key: string, words: string, sends: boolean): void {
    inTurn(
      async () => {
        const kept = await call("applicant.answer", { key, answer: words, sends });
        change({ unanswered: undefined, sent: { key, companies: kept.sends } });
        return kept.applicant;
      },
      (error) => change({ unanswered: { key, error, retry: () => answer(key, words, sends) } }),
    );
  }

  function load(): void {
    inTurn(
      () => call("applicant.get", {}),
      (error) => {
        if (state.phase !== "known") show({ phase: "unopened", error });
      },
    );
  }

  on("operation.changed", ({ kind, progress }) => {
    if (kind === "apply" && progress === null && state.phase === "known") load();
  }).catch(reportError);

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open() {
      if (state.phase === "unopened") show({ phase: "loading" });
      change({ sent: undefined });
      load();
    },
    save,
    hold,
    answer,
  };
}
