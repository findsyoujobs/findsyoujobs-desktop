import { call } from "../api/client";
import type { ApplicationForm } from "../api/types";

type Act = "start" | "stop" | "settle" | "code";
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
  /** Says that a mail is about this application. */
  pick: (mail: string) => void;
  /** Says that none of the mails is about this application, so that the app never asks about them again. */
  pickNone: (mails: string[]) => void;
  /** Gives the form the code that the employer mailed. */
  code: (code: string) => void;
  /** Keeps the answer to a question of the form. After the last one the core fills and sends it. */
  answer: (key: string, words: string) => void;
};

/** Asks the core about 1 form, 1 question at a time, so that the last answer is the newest. `changed` hears that the user changed something. */
export function startSending(changed: () => void): SendingStore {
  const watchers = new Set<() => void>();
  let state: SendingState = { form: { phase: "loading" } };
  let turn = Promise.resolve();

  function show(next: SendingState): void {
    state = next;
    for (const changed of watchers) {
      changed();
    }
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
      showForm(id, { form: { phase: "shown", form }, step: run?.progress_note ?? undefined });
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
        showForm(id, { form: { phase: "shown", form: await work(id) } });
        changed();
      } catch (error: unknown) {
        reportError(error);
        showForm(id, { failed: { act: name, error, retry: () => act(name, work) } });
      }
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
      if (step === "code" || form.form.code !== null) inTurn(() => load(id));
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
    pick(mail_id) {
      act("settle", async (id) => {
        await call("mail.attach", { mail_id, application_id: id });
        return call("apply.get", { id });
      });
    },
    pickNone(mail_ids) {
      act("settle", async (id) => {
        await call("mail.detach", { mail_ids, application_id: id });
        return call("apply.get", { id });
      });
    },
    code: (code) => act("code", (id) => call("apply.code", { id, code })),
    answer(key, words) {
      act("settle", async (id) => {
        await call("applicant.answer", { key, answer: words });
        return call("apply.get", { id });
      });
    },
  };
}
