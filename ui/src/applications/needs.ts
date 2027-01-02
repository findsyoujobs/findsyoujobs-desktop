import type { ApplicationCard, FormRun, FormState } from "../api/types";
import { count } from "../discover/words";
import type { Translate } from "../i18n/i18n";
import type { Ready } from "../shell";
import { because, needsTheUser } from "../usage/holds";

/** Where an application stands that is not sent yet. `act` is the 1 thing that moves it on. */
export type Standing = { is: "going" | "needs_user" | "stopped"; of: "form" | "resume"; says: string; act?: string };

const acts = {
  answered: "applications.needs.send",
  captcha: "applications.needs.finish",
  email_code: "applications.needs.finish",
  account: "applications.needs.finish",
  file: "applications.needs.finish",
  closed: "applications.put.remove",
  unconfirmed: "applications.needs.tell",
  not_sent: "failed.retry",
  stopped: "failed.retry",
  tested: "sending.start",
} as const satisfies Record<Exclude<FormState, "filling" | "questions">, string>;

/** Whether a person can finish the form and the app can't. */
export function isForAPerson(form: FormState | null): boolean {
  return form === "captcha" || form === "email_code" || form === "account" || form === "file";
}

/** What the app does with an application now or what it needs, or undefined when it is neither. */
export function standing(shell: Ready, { form, waits_for, resume, stage, open_questions, is_archived, is_sent, run_wants }: ApplicationCard): Standing | undefined {
  const { t, settings } = shell;
  if (is_archived) return undefined;
  if (run_wants !== null) return { is: "needs_user", of: "form", says: t(`applications.needs.is.${run_wants}`) };
  const isWaiting = form === null || form === "not_sent" || form === "stopped" || form === "tested";
  if (isWaiting && !is_sent && (stage === "queued" || stage === "seeking_referral")) {
    if (resume === "writing") return { is: "going", of: "resume", says: t("tailored.badge.writing") };
    if (resume === "not_written") return { is: "needs_user", of: "resume", says: t("tailored.badge.not_written"), act: t("tailored.write") };
  }
  if (form === null) return undefined;
  if (waits_for !== null) return { is: needsTheUser(waits_for) ? "needs_user" : "going", of: "form", says: because(shell, waits_for) };
  const says = t(`applications.needs.is.${form}`);
  if (form === "filling") return { is: "going", of: "form", says };
  const act = form === "questions" ? t("applications.needs.answer", { number: count(settings.language, open_questions) }) : t(acts[form]);
  return { is: form === "stopped" || form === "tested" ? "stopped" : "needs_user", of: "form", says, act };
}

/** What became of a form. A test run that stops before Submit ends as `failed` too. */
export function outcome(t: Translate, { status, code }: Pick<FormRun, "status" | "code">): string {
  return t(code === "stopped_before_submit" ? "sending.tested" : `sending.status.${status}`);
}

/** What `standing` says of an application, as 1 line. */
export function line({ says, act }: Standing): string {
  return act === undefined ? says : `${says}. ${act}`;
}

export function needsUser(shell: Ready, cards: readonly ApplicationCard[]): number {
  return cards.filter((card) => standing(shell, card)?.is === "needs_user").length;
}
