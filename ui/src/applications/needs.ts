import type { ApplicationCard, FormState, MailStatus } from "../api/types";
import { count } from "../discover/words";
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
  which_mail: "applications.needs.pick",
  not_sent: "failed.retry",
  stopped: "failed.retry",
} as const satisfies Record<Exclude<FormState, "filling" | "questions" | "unconfirmed">, string>;

/** Whether a person can finish the form and the app can't. */
export function isForAPerson(form: FormState | null): boolean {
  return form === "captcha" || form === "email_code" || form === "account" || form === "file";
}

/** What the app does with an application now or what it needs, or undefined when it is neither. */
export function standing(shell: Ready, { form, waits_for, resume, stage, open_questions, is_archived, is_sent }: ApplicationCard): Standing | undefined {
  const { t, settings } = shell;
  if (is_archived) return undefined;
  const isWaiting = form === null || form === "not_sent" || form === "stopped";
  if (isWaiting && !is_sent && (stage === "queued" || stage === "seeking_referral")) {
    if (resume === "writing") return { is: "going", of: "resume", says: t("tailored.badge.writing") };
    if (resume === "not_written") return { is: "needs_user", of: "resume", says: t("tailored.badge.not_written"), act: t("tailored.write") };
  }
  if (form === null) return undefined;
  if (waits_for !== null) return { is: needsTheUser(waits_for) ? "needs_user" : "going", of: "form", says: because(shell, waits_for) };
  const says = t(`applications.needs.is.${form}`);
  if (form === "filling") return { is: "going", of: "form", says };
  if (form === "unconfirmed") return { is: "stopped", of: "form", says };
  const act = form === "questions" ? t("applications.needs.answer", { number: count(settings.language, open_questions) }) : t(acts[form]);
  return { is: form === "stopped" ? "stopped" : "needs_user", of: "form", says, act };
}

/** What `standing` says of an application, as 1 line. */
export function line({ says, act }: Standing): string {
  return act === undefined ? says : `${says}. ${act}`;
}

/** Whether a form went out with no proof of it, which a receipt in the mailbox can still give. */
export function isUnconfirmed({ form, is_archived }: ApplicationCard): boolean {
  return form === "unconfirmed" && !is_archived;
}

/** Why the app reads no mail, or undefined while it does. */
export function whyNoMail({ is_on, mailbox }: MailStatus): "off" | "refused" | undefined {
  if (!is_on || mailbox === null || mailbox.reads === null) return "off";
  return mailbox.error_code === "mail_refused" ? "refused" : undefined;
}

/** How many applications need the user. All that wait for a mailbox the app can't read are 1 need, because 1 act moves them all on. */
export function needsUser(shell: Ready, cards: readonly ApplicationCard[], mail: MailStatus | undefined): number {
  const waits = cards.filter((card) => standing(shell, card)?.is === "needs_user").length;
  return waits + Number(mail !== undefined && whyNoMail(mail) !== undefined);
}
