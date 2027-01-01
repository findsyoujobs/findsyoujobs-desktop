import type { RequestedBy, SentAct } from "../api/types";
import { soon } from "../discover/words";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";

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
