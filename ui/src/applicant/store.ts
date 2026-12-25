import { call } from "../api/client";
import type { Applicant, Facts } from "../api/types";

type Failed = { error: unknown; retry: () => void };
export type Known = {
  phase: "known";
  /** What the user typed, which the core may still be saving. */
  applicant: Applicant;
  unsaved: Failed | undefined;
  /** The question whose answer did not save. */
  unanswered: (Failed & { key: string }) | undefined;
};
export type ApplicantState = { phase: "loading" } | { phase: "unopened"; error: unknown } | Known;
export type ApplicantStore = {
  read: () => ApplicantState;
  subscribe: (changed: () => void) => () => void;
  /** Reads the details again. */
  open: () => void;
  save: (patch: Partial<Facts>) => void;
  answer: (key: string, answer: string) => void;
};

/** Keeps what the app puts in forms in step with the core. It asks nothing before the first `open`. */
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
      else show({ phase: "known", applicant: kept, unsaved: undefined, unanswered: undefined });
    });
  }

  function save(patch: Partial<Facts>): void {
    if (state.phase !== "known") return;
    const { applicant } = state;
    change({ applicant: { ...applicant, facts: { ...applicant.facts, ...patch } } });
    inTurn(
      async () => {
        const saved = await call("applicant.save", { ...(kept ?? applicant).facts, ...patch });
        change({ unsaved: undefined });
        return saved;
      },
      (error) => change({ unsaved: { error, retry: () => save(patch) } }),
    );
  }

  function answer(key: string, words: string): void {
    inTurn(
      async () => {
        const answered = await call("applicant.answer", { key, answer: words });
        change({ unanswered: undefined });
        return answered;
      },
      (error) => change({ unanswered: { key, error, retry: () => answer(key, words) } }),
    );
  }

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
      inTurn(
        () => call("applicant.get", {}),
        (error) => {
          if (state.phase !== "known") show({ phase: "unopened", error });
        },
      );
    },
    save,
    answer,
  };
}
