import type { KnownProvider } from "../api/types";
import type { Translate } from "../i18n/i18n";
import type { Kept } from "./models";

/** Names the paid call that starts once `known` gets the user's work, or nothing if a model was asked to read the kept resume before. */
export function readsResume(t: Translate, { resumeWaits }: Kept, { connection, billing }: KnownProvider): string {
  if (!resumeWaits || billing === "free") return "";
  return t(connection === null ? "models.connecting_reads" : "models.work_reads");
}
