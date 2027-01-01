import type { Billing, CallPrice, CostSource, Kind, KnownProvider, LimitUse, UsageSummary } from "../api/types";
import { count } from "../discover/words";
import { cents, dollars } from "../dollars";
import type { Translate } from "../i18n/i18n";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import { type Kept, type ModelsState, type Payer, payerOf } from "./models";

/** What 1 call likely costs at most, in dollars, by the dearest model of the app's price list (`coding-agent/specs/ui.md` section 4.2). */
const likely = { score: 0.08, tailor: 0.17, apply: 0.18, mail: 0.02, draft: 0.05 } as const;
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

/** What calls at the price of the core cost the user. `inDollars` says it for each payer but a plan and a model on this computer. */
function priced(shell: Ready, models: ModelsState, { provider }: CallPrice, usd: number | null, inDollars: (cost: string) => string): string {
  const payment = paymentOf(shell, models.phase === "kept" ? models.providers.find((known) => known.provider === provider) : undefined);
  if (payment !== "per_call" && payment !== "unknown") return shell.t(`models.each_cost.${payment}`);
  return usd === null ? shell.t("wanted.paid.unknown") : inDollars(wholeCents(shell, usd));
}

function wholeCents({ settings }: Ready, usd: number): string {
  return dollars(settings.language, Math.ceil(usd * 100 - 1e-6) / 100);
}

/** `words` with the dollars at which a run starts no more calls. */
export function withMost(shell: Ready, words: string, usd: number | null): string {
  return usd === null ? words : shell.t("discover.score.at_most", { words, total: wholeCents(shell, usd) });
}

/** `words` with what the calls of a press cost together, or that nobody knows it. A plan names no dollars. */
export function withPrice(shell: Ready, models: ModelsState, words: string, price: CallPrice | null, calls: number): string {
  if (calls === 0) return words;
  if (price?.each_usd != null) return withMost(shell, words, price.each_usd * calls);
  const payer = models.phase === "kept" ? models.providers.find(({ provider }) => provider === price?.provider) : undefined;
  return payer?.billing === "per_call" ? shell.t("discover.score.unpriced", { words }) : words;
}

/** What the calls of a press cost the user. Once they cost `total` together, the core starts no more. */
export function mostCost(shell: Ready, models: ModelsState, price: CallPrice | null, total: number | null): string {
  return price === null ? "" : priced(shell, models, price, total, (cost) => shell.t("models.all_cost.per_call", { total: cost }));
}

/** What a call at the price of the core likely costs the user. */
export function oneCost(shell: Ready, models: ModelsState, price: CallPrice): string {
  return priced(shell, models, price, price.each_usd, (cost) => shell.t("models.each_cost.per_call", { cost }));
}

/** The spend limit that can stop the calls first, what is spent of it, and how many calls start before the core holds the rest, at the price `each`. Nothing if they stay within both. The core starts a call while anything is left, so the last one can end over the limit. `before` is how many other calls go first. */
export function limitWords({ t, settings: { language } }: Ready, { day, month }: UsageSummary, each: number, calls: number, before: number): string {
  const aHair = 1e-6;
  const left = ({ limit_usd, spend_usd }: LimitUse): number => (limit_usd === null ? Infinity : (limit_usd - spend_usd) / each - before);
  const first = left(month) < left(day) ? month : day;
  if (first.limit_usd === null || calls <= left(first) + aHair) return "";
  const starts = Math.ceil(left(first) - aHair);
  const money = { spent: cents(language, first.spend_usd), limit: dollars(language, first.limit_usd) };
  return starts > 0 ? t("models.all_cost.over", { ...money, number: count(language, starts) }) : t("models.all_cost.over_none", money);
}

/** What the calls of a plan likely cost, by who pays for each kind of its work. Nothing if no call has a known price. */
export function planCost(shell: Ready, models: ModelsState, works: readonly Kind[]): string {
  const priced = works.filter((work): work is Work => work in likely && payerOf(models, work) !== null);
  const atMost = Math.max(...priced.map((work) => likely[work]));
  return [...new Set(priced.map((work) => each(shell, payerOf(models, work) ?? undefined, atMost)))].join(" ");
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
export function readsResume(shell: Ready, { resumeWaits }: Kept, known: KnownProvider | undefined): string {
  return resumeWaits ? joined(shell.t("models.reads"), readCost(shell, known)) : "";
}
