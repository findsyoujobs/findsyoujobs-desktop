import type { ApplicationCard, FormState } from "../api/types";
import { count } from "../discover/words";
import type { Ready } from "../shell";
import { because, needsTheUser } from "../usage/holds";
import { dueDay, shortDay } from "./dates";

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
} as const satisfies Record<Exclude<FormState, "filling" | "questions">, string>;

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
  const act = form === "questions" ? t("applications.needs.answer", { number: count(settings.language, open_questions) }) : t(acts[form]);
  return { is: form === "stopped" ? "stopped" : "needs_user", of: "form", says, act };
}

/** What `standing` says of an application, as 1 line. */
export function line({ says, act }: Standing): string {
  return act === undefined ? says : `${says}. ${act}`;
}

/** Where an application stands that the app does nothing with and that needs nothing, and how good that is. */
export function stands({ t, settings: { language } }: Ready, { stage, stage_since, news }: ApplicationCard): { says: string; tone: "warn" | "good" | "mute" } {
  const named = t(`applications.stage.${stage}`);
  if (stage === "interviewing" && news?.kind === "assessment") {
    return { says: news.due_on === null ? t("applications.next.test_open") : t("applications.next.test", { date: dueDay(language, news.due_on) }), tone: "warn" };
  }
  if (stage === "interviewing" && news?.kind === "interview") return { says: t("applications.next.replied", { date: shortDay(language, news.received_at) }), tone: "good" };
  const since = stage === "rejected" && news?.kind === "rejection" ? news.received_at : stage_since;
  return { says: stage === "applied" ? named : `${named} · ${shortDay(language, since)}`, tone: stage === "rejected" ? "mute" : "good" };
}

/** What the row of an application says under the company. */
export function rowLine(shell: Ready, card: ApplicationCard, now: Standing | undefined): string {
  const { t, settings } = shell;
  const { form, stage, resume, news, applied_at } = card;
  if (now !== undefined) return form === "questions" && now.act !== undefined ? now.act : now.says;
  if (stage === "queued" && resume !== null) return t(`tailored.badge.${resume}`);
  if (stage === "applied" && news?.kind === "confirmation") return t("applications.next.receipt");
  if (stage === "applied" && applied_at !== null) return t("applications.sent", { date: shortDay(settings.language, applied_at) });
  return stands(shell, card).says;
}

export function needsUser(shell: Ready, cards: readonly ApplicationCard[]): number {
  return cards.filter((card) => !card.is_settled && standing(shell, card)?.is === "needs_user").length;
}
