import type { Billing, CostSource, KnownProvider, LimitUse, UsageSummary } from "../api/types";
import { count } from "../discover/words";
import { dollars } from "../dollars";
import type { Translate } from "../i18n/i18n";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import { type Kept, type ModelsState, type Payer, payerOf } from "./models";

/** What 1 call likely costs at most, in dollars, by the dearest model of the app's price list (`coding-agent/specs/ui.md` section 4.2). */
const likely = { score: 0.08, tailor: 0.17, apply: 0.18, mail: 0.02 } as const;
type Work = keyof typeof likely;

type Payment = Billing | "plan_only" | "covered" | "unknown";

/** How the user pays for a call. Only the tool of a plan goes past the end of its plan for money, as far as the user allows it. */
function paymentOf({ settings }: Ready, payer: Payer | undefined): Payment {
  if (payer?.billing !== "plan") return payer?.billing ?? "unknown";
  if (payer.command === null) return "covered";
  return settings.extra_usage_allowed ? "plan" : "plan_only";
}

function each(shell: Ready, payer: Payer | undefined, atMost: number): string {
  return shell.t(`models.each_cost.${paymentOf(shell, payer)}`, { cost: dollars(shell.settings.language, atMost) });
}

/** What each call of a kind of work likely costs the user, or nothing if no model does that work. */
export function eachCost(shell: Ready, models: ModelsState, work: Work): string {
  const payer = payerOf(models, work);
  return payer === null ? "" : each(shell, payer, likely[work]);
}

/** What all calls of a kind of work likely cost the user together. */
export function allCost(shell: Ready, models: ModelsState, work: Work, calls: number): string {
  const payer = payerOf(models, work);
  if (calls < 2 || payer === null || paymentOf(shell, payer) !== "per_call") return eachCost(shell, models, work);
  const usd = (value: number): string => dollars(shell.settings.language, value);
  return shell.t("models.all_cost.per_call", { cost: usd(likely[work]), total: usd(likely[work] * calls) });
}

/** The spend limit that stops the calls first and how many it lets through, or nothing if they stay within both. `before` is how many other calls go first. */
export function limitWords({ t, settings: { language } }: Ready, models: ModelsState, { day, month }: UsageSummary, work: Work, calls: number, before: number): string {
  if (payerOf(models, work)?.billing !== "per_call") return "";
  const room = ({ limit_usd, spend_usd }: LimitUse): number => (limit_usd === null ? Infinity : Number(((limit_usd - spend_usd) / likely[work]).toFixed(6)) - before);
  const [span, { limit_usd }, fits] = room(month) < room(day) ? (["month", month, room(month)] as const) : (["day", day, room(day)] as const);
  if (limit_usd === null || calls <= fits) return "";
  const number = count(language, Math.max(0, Math.ceil(fits)));
  return t(`models.all_cost.over_${span}`, { limit: dollars(language, limit_usd), number, total: count(language, calls) });
}

/** What 1 more call to a provider likely costs, whatever its work. */
export function anyCost(shell: Ready, payer: Payer): string {
  return each(shell, payer, Math.max(...Object.values(likely)));
}

type Way = Exclude<CostSource, "extra_usage">;

/** What a call cost, by the app's ledger. `say` has the words for each way to know it. If the plan was used up, that comes first. */
export function paidWords(t: Translate, source: CostSource, usd: number | null, say: (way: Way) => string): string {
  if (source !== "extra_usage") return say(source);
  return joined(t("models.beyond_plan"), say(usd === null ? "unknown" : "provider"));
}

/** What the call that reads a resume costs the user. Nobody knows who pays for it until the providers open. */
export function readCost(shell: Ready, payer: Payer | undefined): string {
  return shell.t(`models.call_cost.${paymentOf(shell, payer)}`);
}

/** What the call that checks a provider costs the user. */
export function checkCost(shell: Ready, payer: Payer): string {
  return payer.billing === "per_call" ? shell.t("models.call_cost.small") : readCost(shell, payer);
}

/** Names the call that starts once `known` gets the user's work, and its cost, or nothing if a model was asked to read the kept resume before. */
export function readsResume(shell: Ready, { resumeWaits }: Kept, known: KnownProvider): string {
  return resumeWaits ? joined(shell.t(known.connection === null ? "models.connecting_reads" : "models.work_reads"), readCost(shell, known)) : "";
}
