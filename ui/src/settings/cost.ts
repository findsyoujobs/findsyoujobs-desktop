import type { Billing, KnownProvider } from "../api/types";
import type { Translate } from "../i18n/i18n";
import { joined } from "../usage/holds";
import type { Kept } from "./models";

/** What the call that reads a resume costs the user. Nobody knows who pays for it until the providers open. */
export function readCost(t: Translate, billing: Billing | undefined): string {
  return t(`models.call_cost.${billing ?? "unknown"}`);
}

/** What the call that checks a provider costs the user. */
export function checkCost(t: Translate, billing: Billing): string {
  return t(`models.call_cost.${billing === "per_call" ? "small" : billing}`);
}

/** Names the call that starts once `known` gets the user's work, and its cost, or nothing if a model was asked to read the kept resume before. */
export function readsResume(t: Translate, { resumeWaits }: Kept, { connection, billing }: KnownProvider): string {
  return resumeWaits ? joined(t(connection === null ? "models.connecting_reads" : "models.work_reads"), readCost(t, billing)) : "";
}
