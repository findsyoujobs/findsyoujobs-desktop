import { call } from "../api/client";
import type { ApplicationForm } from "../api/types";

type Act = "start" | "stop" | "settle" | "code" | "pictures";
type Form = { phase: "loading" } | { phase: "unopened"; error: unknown } | { phase: "shown"; form: ApplicationForm };
/** How the app fills and sends the form of 1 application. `step` is what it does now, in the core's word. */
export type SendingState = { id?: string; form: Form; step?: string; isReviewing?: boolean; failed?: { act: Act; error: unknown; retry: () => void } };
export type SendingStore = {
  read: () => SendingState;
  subscribe: (changed: () => void) => () => void;
  open: (id: string) => void;
  /** Hears what an operation does now. */
  moved: (operation: string, step: string | null) => void;
  /** Shows what goes out and to whom, or takes it away. */
  review: (isReviewing: boolean) => void;
  start: () => void;
  stop: (operation: string) => void;
  settle: (run: string, sent: boolean) => void;
  /** Opens the folder with the pictures of a run. */
  pictures: (run: string) => void;
  /** Gives the form the code that the employer mailed. */
  code: (code: string) => void;
  /** Keeps what the user types as an answer, before they save it. */
  draft: (key: string, words: string) => void;
  /** Keeps the answer to a question of the form. After the last one the core fills and sends it. */
  answer: (key: string, words: string) => void;
  /** Keeps the answers to several questions, in their order. */
  answerAll: (said: readonly (readonly [key: string, words: string])[]) => void;
};

/** Asks the core about 1 form, 1 question at a time, so that the last answer is the newest. `changed` hears that the user changed something. */
export function startSending(changed: () => void): SendingStore {
  const watchers = new Set<() => void>();
  let state: SendingState = { form: { phase: "loading" } };
  let turn = Promise.resolve();
  /** What the user typed by question, until the core has it. */
  const typed = new Map<string, string>();
  let unkept: SendingState["failed"];

  function show(next: SendingState): void {
    state = next;
    for (const changed of watchers) {
      changed();
    }
  }

  /** The form with the words on the screen, which the core may not have yet. */
  function withTyped(form: ApplicationForm): Form {
    return { phase: "shown", form: { ...form, questions: form.questions.map((one) => ({ ...one, draft: typed.get(one.key) ?? one.draft })) } };
  }

  function showForm(id: string, next: Partial<SendingState>): void {
    if (state.id === id) show({ ...state, ...next });
  }

  function inTurn(work: () => Promise<void>): void {
    turn = turn.then(work);
  }

  async function load(id: string): Promise<void> {
    try {
      const form = await call("apply.get", { id });
      const run = form.going && (await call("operations.get", { id: form.going.operation_id }));
      showForm(id, { form: withTyped(form), step: run?.progress_note ?? undefined });
    } catch (error: unknown) {
      reportError(error);
      showForm(id, { form: { phase: "unopened", error } });
    }
  }

  function act(name: Act, work: (id: string) => Promise<ApplicationForm>): void {
    const { id } = state;
    if (id === undefined) return;
    showForm(id, { failed: undefined });
    inTurn(async () => {
      try {
        showForm(id, { form: withTyped(await work(id)) });
        changed();
      } catch (error: unknown) {
        reportError(error);
        showForm(id, { failed: { act: name, error, retry: () => act(name, work) } });
      }
    });
  }

  function keep(): void {
    inTurn(async () => {
      try {
        for (let [first] = typed; first !== undefined; [first] = typed) {
          const [key, draft] = first;
          await call("applicant.draft", { key, draft });
          if (typed.get(key) === draft) typed.delete(key);
        }
        if (unkept !== undefined && state.failed === unkept) show({ ...state, failed: undefined });
      } catch (error: unknown) {
        reportError(error);
        unkept = { act: "settle", error, retry: keep };
        show({ ...state, failed: unkept });
      }
    });
  }

  function answerAll(said: readonly (readonly [key: string, words: string])[]): void {
    act("settle", async (id) => {
      for (const [key, answer] of said) {
        await call("applicant.answer", { key, answer });
        typed.delete(key);
      }
      return call("apply.get", { id });
    });
  }

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open(id) {
      if (state.id !== id) show({ id, form: { phase: "loading" } });
      inTurn(() => load(id));
    },
    moved(operation, step) {
      const { id, form } = state;
      if (id === undefined || form.phase !== "shown" || form.form.going?.operation_id !== operation) return;
      show({ ...state, step: step ?? undefined });
      if (step === "code" || step === "yours" || form.form.code !== null) inTurn(() => load(id));
    },
    review: (isReviewing) => show({ ...state, isReviewing }),
    start() {
      act("start", (id) => {
        showForm(id, { step: undefined, isReviewing: false });
        return call("apply.start", { id });
      });
    },
    stop(operation) {
      act("stop", async (id) => {
        await call("operations.cancel", { id: operation });
        return call("apply.get", { id });
      });
    },
    settle: (run_id, sent) => act("settle", () => call("apply.settle", { run_id, sent })),
    pictures(run_id) {
      act("pictures", async (id) => {
        await call("apply.show_pictures", { run_id });
        return call("apply.get", { id });
      });
    },
    code: (code) => act("code", (id) => call("apply.code", { id, code })),
    draft(key, words) {
      typed.set(key, words);
      if (state.form.phase === "shown") show({ ...state, form: withTyped(state.form.form) });
      keep();
    },
    answer: (key, words) => answerAll([[key, words]]),
    answerAll,
  };
}
