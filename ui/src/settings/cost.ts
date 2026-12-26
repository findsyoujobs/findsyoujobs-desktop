import type { Billing, CostSource, KnownProvider } from "../api/types";
import { dollars } from "../dollars";
import type { Translate } from "../i18n/i18n";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import { type Kept, type ModelsState, payerOf } from "./models";

/** What 1 call likely costs at most, in dollars, by the dearest model of the app's price list (`coding-agent/specs/ui.md` section 4.2). */
const likely = { score: 0.08, tailor: 0.17, apply: 0.18, mail: 0.02 } as const;
type Work = keyof typeof likely;

function each({ t, settings }: Ready, billing: Billing | undefined, atMost: number): string {
  return t(`models.each_cost.${billing ?? "unknown"}`, { cost: dollars(settings.language, atMost) });
}

/** What each call of a kind of work likely costs the user, or nothing if no model does that work. */
export function eachCost(shell: Ready, models: ModelsState, work: Work): string {
  const billing = payerOf(models, work);
  return billing === null ? "" : each(shell, billing, likely[work]);
}

/** What 1 more call to a provider likely costs, whatever its work. */
export function anyCost(shell: Ready, { billing }: KnownProvider): string {
  return each(shell, billing, Math.max(...Object.values(likely)));
}

type Way = Exclude<CostSource, "extra_usage">;

/** What a call cost, by the app's ledger. `say` has the words for each way to know it. If the plan was used up, that comes first. */
export function paidWords(t: Translate, source: CostSource, usd: number | null, say: (way: Way) => string): string {
  if (source !== "extra_usage") return say(source);
  return joined(t("models.beyond_plan"), say(usd === null ? "unknown" : "provider"));
}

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
