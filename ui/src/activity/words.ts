import type { RequestedBy, SentAct, Settings } from "../api/types";
import { soon } from "../discover/words";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";

/** When an act happened, such as "9:42 AM" today, "Dec 14, 9:42 AM" in this year and "Dec 15, 2025, 9:42 AM" before it. */
export function happened({ language }: Settings, at: number): string {
  if (new Date(at).getFullYear() === new Date().getFullYear()) return soon(language, at);
  return new Intl.DateTimeFormat(language, { year: "numeric", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }).format(at);
}

const starters = { user: "user", agent: "agent", schedule: "app", app: "app" } as const satisfies Record<RequestedBy, string>;

/** Who started an act, or nothing if the app does not know any more. */
export function startedBy({ t }: Ready, { started_by }: SentAct): string {
  return started_by === null ? "" : t(`applications.by.${starters[started_by]}`);
}

/** Where an act went: the company and the job of a form, or the person, their company and the site. */
export function wentTo({ action, title, company, person }: SentAct, site: string | null): string {
  const parts = action === "submit" ? [company, title] : [person, company, site];
  return parts.filter((part) => part !== null && part !== "").join(" · ");
}

function said({ t }: Pick<Ready, "t">, words: string, from: SentAct["evidence_from"]): string {
  if (words === "") return "";
  if (from === "mail") return t("activity.proof.mail", { words });
  return URL.canParse(words) ? t("activity.proof.arrived") : t("activity.proof.page", { words });
}

function ofForm({ t }: Ready, { settled, status, evidence_from, words, code }: SentAct): string {
  if (evidence_from === "user") return t(settled === "sent" ? "activity.proof.you_sent" : "activity.proof.you_not_sent");
  if (status === "already_applied") return t("sending.status.already_applied");
  if (settled === "not_confirmed") return t("activity.proof.none");
  return joined(settled === "sent" ? "" : t(`error.${code ?? "submit_refused"}`), said({ t }, words, evidence_from));
}

function ofAsk({ t, settings }: Ready, { settled, settled_at, accepted_at, why }: SentAct, site: string | null): string {
  if (settled === "not_sent") return why === null ? "" : t(`referrals.not_asked.${why}`, { site });
  if (accepted_at !== null) return t("activity.proof.accepted", { when: happened(settings, accepted_at) });
  if (settled_at === null) return t("referrals.step.checking", { site });
  return settled === "sent" ? t("activity.proof.site", { site, when: happened(settings, settled_at) }) : t("referrals.step.not_confirmed", { site });
}

/** What proves how an act settled, or what is missing. */
export function proof(shell: Ready, act: SentAct, site: string | null): string {
  return act.action === "submit" ? ofForm(shell, act) : ofAsk(shell, act, site);
}
