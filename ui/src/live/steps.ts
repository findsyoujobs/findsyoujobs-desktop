import type { Application, ApplicationCard, ApplicationForm, MailKind, Pause, RunStep, RunSteps, StepField } from "../api/types";
import { dueDay, shortDay } from "../applications/dates";
import { standing } from "../applications/needs";
import { count } from "../discover/words";
import type { Ready } from "../shell";
import { because, goesOn, joined } from "../usage/holds";

/** A button of a step: it hands over the page of the application, or says that its form was not sent. */
export type Act = { name: string; tip?: string; of: "page" | "unsent" };

/** 1 step of an application. A run ended at the step that `waits`, or that is `stopped` or `failed`. `isFar` says that nobody knows yet what comes before it. */
export type Step = {
  says: string;
  is: "done" | "now" | "ask" | "next" | "waits" | "stopped" | "failed";
  at?: number | null;
  isFar?: boolean;
  /** What the cross of a step that stopped or failed means. */
  cross?: string;
  /** Whether the app does this beside the step that it shows. */
  isBeside?: boolean;
  /** What the app does now, or why it waits. */
  line?: string | undefined;
  fields?: readonly StepField[];
  act?: Act | undefined;
  /** What the candidate can say in place of `act`. */
  other?: Act | undefined;
  /** What the candidate says or does in the step itself. `name` is the button of the last 2. */
  asks?: "code" | "questions" | "sent" | "finish" | "send" | "write" | undefined;
  name?: string | undefined;
  /** Whether the step shows the resume. */
  isResume?: boolean;
  /** Whether the app stops before this step, where it can. */
  pause?: Pause | undefined;
};

export type Known = { application: Application; form: ApplicationForm | undefined; run: RunSteps | undefined; step: string | undefined; isTaken: boolean; pause: Pause | undefined };

const titles = {
  opening: "row.open", opened: "row.opened", puzzle: "applications.needs.is.captcha", pressed: "row.pressed", sent: "row.sent", refused: "error.submit_refused",
  code_asked: "applications.needs.is.email_code",
} as const satisfies { [kind in RunStep["kind"]]?: string };
const ends = { done: "done", now: "now", planned: "next", waiting: "waits", stopped: "stopped", failed: "failed" } as const satisfies { [state in RunStep["state"]]: Step["is"] };
const starts = ["chrome", "resume", "opening"] as const;
const told: readonly MailKind[] = ["confirmation", "interview", "assessment", "rejection", "offer"];

/** Whether a run at `step` has not opened its form yet. */
export function isStarting(step: string | undefined): boolean {
  return step === undefined || starts.some((name) => name === step);
}

function starting(t: Ready["t"], step: string | undefined): string {
  return t(`sending.step.${starts.find((name) => name === step) ?? "opening"}`);
}

function isNamed(kind: RunStep["kind"]): kind is keyof typeof titles {
  return kind in titles;
}

/** Whether the press of the app on Submit may have sent the form: the page has asked for nothing more since. */
function hasPressed({ steps }: RunSteps): boolean {
  const answers = steps.filter(({ kind }) => kind === "pressed" || kind === "refused" || kind === "code_asked");
  return answers.at(-1)?.kind === "pressed";
}

/** Whether a run goes on that the candidate can still stop. The steps hear of its end before the form does. */
export function canStop({ form, run, step }: Pick<Known, "form" | "run" | "step">): boolean {
  return form !== undefined && form.going !== null && step !== "sending" && (run === undefined || (run.ended_at === null && !hasPressed(run)));
}

/** What happened around the form: who wrote the resume, where the application moved, and what the employer mailed. */
function around({ t, settings }: Ready, { history, mails }: Application): Step[] {
  const steps = history.flatMap(({ kind, at, to_stage, made_by, mail, reply }): Step[] => {
    if (kind === "resume_written") return [{ says: t("row.resume_done"), is: "done", at, isResume: true }];
    if (kind === "logged" || kind === "resume_edited") return [{ says: t(`applications.history.${kind}`), is: "done", at, isResume: kind === "resume_edited" }];
    if (reply !== null) return [{ says: t(`applications.history.replied.${reply.answer}`, { name: reply.name }), is: "done", at }];
    if (kind === "stage_change" && to_stage !== null && mail === null && made_by !== "app") return [{ says: t("applications.history.stage_change", { stage: t(`applications.stage.${to_stage}`) }), is: "done", at }];
    return [];
  });
  const read = mails.filter(({ kind }) => told.includes(kind)).map(({ kind, received_at, subject, due_on }): Step => ({ says: kind === "confirmation" ? t("row.receipt") : t(`applications.mail.kind.${kind}`), is: "done", at: received_at, line: kind === "confirmation" ? undefined : due_on === null ? subject : `${subject} · ${t("applications.mail.due", { date: dueDay(settings.language, due_on) })}` }));
  return [...steps, ...read];
}

/** What an ended run left on its last page: the answers that went in the form, and the ones that it had ready when it stopped to ask. */
function leftOn({ t }: Ready, { at, page, fields }: RunStep, is: Step["is"], filled: readonly StepField[]): Step[] {
  const ready = is === "waits" ? fields.filter(({ state, source }) => state === "planned" && source !== null) : [];
  const steps: Step[] = [];
  if (filled.length > 0) steps.push({ says: t("row.filled", { number: filled.length }), is: is === "waits" ? "done" : is, at, fields: filled });
  if (ready.length > 0) steps.push({ says: t("row.decided", { number: ready.length }), is, at, fields: ready });
  return steps.length > 0 || is === "done" ? steps : [{ says: t("row.page", { number: page }), is, at }];
}

/** What the run did, and does now. The pages of a run that ended are 1 step. */
function didOf(shell: Ready, { form, run, step, isTaken, pause }: Known): Step[] {
  const { t } = shell;
  if (run === undefined) return [];
  const isLive = run.ended_at === null;
  const [last] = form?.runs ?? [];
  if (!isLive && run.steps.length === 0 && last && last.submitted_at !== null) return [{ says: t("row.pressed"), is: "done", at: last.submitted_at }];
  const filled = run.steps.flatMap(({ fields }) => fields).filter(({ state }) => state === "filled");
  const lastPage = run.steps.filter(({ kind }) => kind === "page").at(-1);
  const asks = run.steps.filter(({ kind, state }) => state === "waiting" && isNamed(kind)).at(-1);
  const isBack = run.steps.some(({ kind, state }) => kind === "handed_back" && state !== "done");
  const hold = form?.going?.waits_for;
  return run.steps.flatMap((one): Step[] => {
    const { kind, at, page, fields } = one;
    const state = isLive && isBack && one === lastPage ? "now" : one.state;
    const isPast = step === "yours" || (pause === "reached" && kind === "page") || (asks !== undefined && asks !== one);
    const is = !isLive || state === "done" ? ends[state] : isPast ? "done" : state === "waiting" && kind !== "page" ? "ask" : "now";
    if (kind === "page") {
      if (!isLive) return one === lastPage ? leftOn(shell, one, is, filled) : [];
      const busy = fields.find(({ state }) => state === "writing" || state === "typing");
      const does = busy ? t(busy.state === "writing" ? "row.writing" : "row.typing", { question: busy.label }) : state === "now" ? t(step === "sending" ? "sending.step.sending" : "sending.step.filling") : undefined;
      return [{ says: t("row.page", { number: page }), is, at, fields: is === "done" ? fields : [], line: is === "done" ? undefined : hold ? joined(because(shell, hold), goesOn(shell, hold)) : does }];
    }
    if (!isNamed(kind)) return [];
    const line = { opening: starting(t, step), pressed: t("sending.step.sending"), puzzle: t(run.may_be_out ? "error.submit_unconfirmed" : "live.captcha_strip") };
    const isAsking = is === "ask" && !isTaken;
    return [{
      says: t(titles[kind]), is, at, asks: isAsking && kind === "code_asked" ? "code" : undefined, act: isAsking && kind === "puzzle" ? { name: t("live.take"), of: "page" } : undefined,
      line: (is === "now" || is === "ask") && !isTaken && kind in line ? line[kind as keyof typeof line] : undefined,
    }];
  });
}

/** What a form that ended asks of the candidate. */
function askedBy({ form, resume }: ApplicationCard): Step["asks"] {
  if (form === "questions") return "questions";
  if (form === "unconfirmed") return "sent";
  return form === "not_sent" || form === "stopped" || form === "tested" || (form === "answered" && resume === "out_of_date") ? "send" : "finish";
}

/** What comes after, as far as the app knows: what it does now, what it needs, and the press on Submit. */
function aheadOf(shell: Ready, { application: { card }, form, run, step, isTaken, pause }: Known): Step[] {
  const { t } = shell;
  if (run?.ended_at === null && step === "yours") {
    const asks: Step = { says: t("applications.needs.is.submit"), is: "ask", line: t("live.yours_strip") };
    return [isTaken ? asks : { ...asks, act: { name: t("live.take"), of: "page" }, other: { name: t("live.unsent"), tip: t("live.unsent_tip"), of: "unsent" } }];
  }
  const planned = run?.ended_at === null ? run.steps.filter(({ state }) => state === "planned").map(({ kind }) => kind) : [];
  const submit = (isFar: boolean): Step => ({ says: t("row.submit"), is: "next", isFar, pause, line: pause === "asked" ? t("row.pauses") : undefined });
  if (planned.length > 0) {
    const sends = !planned.includes("stop_before_submit") && !planned.includes("next_page_or_stop");
    if (pause === "reached") return [{ says: t("row.submit"), is: "ask", line: t(run?.pause === "had_page" ? "row.had_page" : "row.full"), act: { name: t("row.submit"), of: "page" } }];
    return [sends ? submit(true) : { says: t("row.stop"), is: "next", isFar: true }];
  }
  const going = form?.going ?? null;
  if (run?.ended_at === null && run.steps.length > 0) return [];
  if (going !== null && run !== undefined && run.ended_at !== null) return [];
  if (going !== null) {
    const waits = going.waits_for ? joined(because(shell, going.waits_for), goesOn(shell, going.waits_for)) : joined(t("live.queued"), t("live.turn"));
    const isRunning = going.state === "running";
    return [{ says: t("row.open"), is: isRunning ? "now" : "next", line: isRunning ? starting(t, step) : waits }, submit(true)];
  }
  const now = standing(shell, card);
  const canSend = card.origin === "discovered" && !card.is_sent && !card.is_archived && (card.stage === "queued" || card.stage === "seeking_referral");
  const last = form?.runs[0];
  const why = last?.status === "interrupted" ? t("row.closed") : last?.code && last.code !== "needs_answer" && last.code !== "cancelled" ? t(`error.${last.code}`) : undefined;
  const open: Step = { says: t("row.open"), is: "next", ...(now === undefined && { asks: "send", name: t("sending.start") }) };
  if (now === undefined) return canSend ? [open, submit(true)] : [];
  const hold = now.of === "resume" ? card.waits_for : null;
  const asks = now.act === undefined ? undefined : now.of === "resume" ? "write" : askedBy(card);
  const ask: Step = { asks, name: now.act, says: asks === "questions" ? t("row.only_you", { number: count(shell.settings.language, card.open_questions) }) : hold ? t("tailored.badge.writing") : now.says, is: now.is === "going" ? "now" : "ask", line: hold ? joined(because(shell, hold), goesOn(shell, hold)) : now.of === "form" ? why : undefined };
  if (now.of === "resume") return [ask, open, submit(true)];
  return canSend && card.form !== "closed" ? [ask, submit(asks !== "questions")] : [ask];
}

/** Every step of an application that the app knows: what happened, what it does now and what comes next. */
export function stepsOf(shell: Ready, known: Known): Step[] {
  const ahead = aheadOf(shell, known);
  const did = didOf(shell, known).filter(({ says }) => !ahead.some((next) => next.says === says));
  const done = [...around(shell, known.application), ...did];
  done.sort((one, other) => (one.at ?? Infinity) - (other.at ?? Infinity));
  const { settled_at } = known.application.card;
  const settled: Step[] = settled_at === null ? [] : [{ says: shell.t("nav.settled"), is: "done", at: settled_at }];
  return [...done, ...ahead, ...settled];
}

/** The time of a step of today, and the day of an older one. */
export function timeOf({ settings: { language } }: Ready, at: number): string {
  const isToday = new Date(at).toDateString() === new Date().toDateString();
  return isToday ? new Intl.DateTimeFormat(language, { timeStyle: "short" }).format(at) : shortDay(language, at);
}
