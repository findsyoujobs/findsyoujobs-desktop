import type { Sees } from "../api/types";
import type { ApplicationsState } from "../applications/tracker";
import type { DiscoverState } from "../discover/store";
import type { Translate } from "../i18n/i18n";
import type { Screen } from "../Sidebar";

/** What the screen behind Casey shows: for the core, and in the user's words. `job` is an open job that the user can still apply to. */
export type View = { sees: Sees; words: string; job: { company: string; score: number | undefined } | undefined };

/** Discover shows its open job, and Applications the application the user opened. */
export function viewOf(t: Translate, screen: Screen, { detail }: DiscoverState, { opened }: ApplicationsState): View {
  const job = screen === "discover" && detail?.phase === "shown" ? detail.job : undefined;
  const application = screen === "applications" && opened?.detail.phase === "found" ? opened.detail.application.card : undefined;
  const about = job ?? application;
  return {
    sees: { screen, job_id: job?.id ?? null, application_id: application?.id ?? null },
    job: job && !job.is_tracked && job.closed_at === null ? { company: job.company, score: job.fit?.score } : undefined,
    words: [t(`nav.${screen}`), about === undefined ? "" : t("casey.at", { title: about.title, company: about.company })].filter((part) => part !== "").join(", "),
  };
}
