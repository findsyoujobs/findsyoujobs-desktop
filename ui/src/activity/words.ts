import type { RequestedBy, RunLine, SentAct } from "../api/types";
import { count, soon } from "../discover/words";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import type { Group } from "./store";

const starters = { user: "applications.by.user", agent: "applications.by.agent", schedule: "activity.by_schedule", app: "applications.by.app" } as const satisfies Record<RequestedBy, string>;

/** The name of each choice of the filter "Kind". */
export const groupWords = { discover: "nav.discover", applications: "nav.applications", referrals: "nav.referrals", mailbox: "settings.mailbox", casey: "models.work.chat", models: "settings.models" } as const satisfies Record<Group, string>;

/** Who started a run or an act, or nothing if the app does not know any more. */
export function startedBy({ t }: Ready, by: RequestedBy | null): string {
  return by === null ? "" : t(starters[by]);
}

function named(...parts: readonly (string | null)[]): string {
  return parts.filter((part) => part !== null && part !== "").join(" · ");
}

/** What a run was about: how many runs it stands for, or the chat, the person, the company and the job. */
export function about({ t, settings }: Ready, { kind, runs, chat, person, company, title }: RunLine): string {
  if (runs > 1) return t(kind === "score" ? "activity.jobs" : "activity.checks", { number: count(settings.language, runs) });
  return named(chat, person, company, title);
}

/** Where an act went: the company and the job of a form, or the person, their company and the site. */
export function wentTo({ action, title, company, person }: SentAct, site: string | null): string {
  return action === "submit" ? named(company, title) : named(person, company, site);
}

function ofForm({ t }: Ready, { settled, status, evidence_from, words, code }: SentAct): string {
  if (evidence_from === "user") return t(settled === "sent" ? "activity.proof.you_sent" : "activity.proof.you_not_sent");
  if (status === "already_applied") return t("sending.status.already_applied");
  if (settled === "not_confirmed") return t("activity.proof.none");
  const said = words === "" ? "" : t(evidence_from === "mail" ? "activity.proof.mail" : "activity.proof.page", { words });
  return joined(settled === "sent" || code === null ? "" : t(`error.${code}`), said);
}

function ofAsk({ t, settings }: Ready, { settled, settled_at, why }: SentAct, site: string | null): string {
  if (settled === "not_sent") return why === null ? "" : t(`referrals.not_asked.${why}`, { site });
  if (settled_at === null) return t("referrals.step.checking", { site });
  return settled === "sent" ? t("activity.proof.site", { site, when: soon(settings.language, settled_at) }) : t("referrals.step.not_confirmed", { site });
}

/** What proves how an act settled, or what is missing. */
export function proof(shell: Ready, act: SentAct, site: string | null): string {
  return act.action === "submit" ? ofForm(shell, act) : ofAsk(shell, act, site);
}
