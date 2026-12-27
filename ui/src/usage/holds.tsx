import { useState } from "react";
import type { Hold, HoldReason, Provider, UsageSummary } from "../api/types";
import { count, moment } from "../discover/words";
import { dollars } from "../dollars";
import { Icon } from "../icons";
import type { Ready } from "../shell";

type Limit = Extract<HoldReason, "spend_limit_day" | "spend_limit_month">;

function isLimit(reason: HoldReason): reason is Limit {
  return reason === "spend_limit_day" || reason === "spend_limit_month";
}

/** Why model calls wait. */
export function because({ t }: Pick<Ready, "t">, { reason }: Hold): string {
  return isLimit(reason) ? t(`holds.${reason}`) : t(`error.${reason}`);
}

/** When the calls go on by themselves, or nothing when they wait for the user. */
export function goesOn({ t, settings }: Ready, { reason, until }: Hold): string {
  const next = reason === "extra_usage_off" ? "holds.plan_resets" : "holds.next";
  return until === null ? "" : t(isLimit(reason) ? "holds.resets" : next, { when: moment(settings.language, until) });
}

/** Tells if no press starts a call, because a plan is used up and has not reset yet. */
export function waitsForReset({ reason, until }: Hold): boolean {
  return reason === "extra_usage_off" && until !== null;
}

/** How far a spend limit is used, such as "Spent today: $3.02 of $3.00." */
export function spentWords({ t, settings: { language } }: Ready, { month, day }: UsageSummary, span: "day" | "month"): string {
  const { spend_usd, limit_usd } = span === "day" ? day : month;
  const spend = dollars(language, spend_usd);
  return limit_usd === null ? t(`usage.spent.${span}`, { spend }) : t(`usage.spent_of.${span}`, { spend, limit: dollars(language, limit_usd) });
}

export function joined(...parts: readonly string[]): string {
  return parts.filter((part) => part !== "").join(" ");
}

/** A hold that ends only when the user does something, or sooner if they do, or that costs them a day when they do not. */
function needsTheUser({ reason, until }: Hold): boolean {
  return isLimit(reason) || reason === "auth_failed" || reason === "extra_usage_off" || until === null;
}

/** Tells if the user can let the calls go on now, by another model for a used-up plan. */
export function canGoOnSooner(hold: Hold): boolean {
  return needsTheUser(hold) || hold.reason === "quota_exceeded";
}

type Place = "usage" | "models";

/** Where the user ends a hold. */
export function placeOf({ reason }: Hold): Place {
  return isLimit(reason) ? "usage" : "models";
}

const ways = { usage: "holds.raise", models: "discover.score.add_model", resume: "discover.score.add_resume" } as const;

/** The words of the button that opens a place. */
export function opens({ t }: Pick<Ready, "t">, place: keyof typeof ways): string {
  return t(ways[place]);
}

function identity({ reason, provider, model, detail, until }: Hold): string {
  return JSON.stringify([reason, provider, model, detail, isLimit(reason) ? until : null]);
}

type Open = (place: Place) => void;
type StripProps = { shell: Ready; isWarning?: boolean; title: string; line: string; place: Place; open: Open; hide: () => void };

function Strip({ shell, isWarning = false, title, line, place, open, hide }: StripProps) {
  const { t } = shell;
  const ink = isWarning ? "text-warnInk" : "text-bad";
  return (
    <div role="alert" className={`flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-line px-[18px] py-2.5 ${isWarning ? "bg-warnSoft" : "bg-badSoft"}`}>
      <span className={ink}>
        <Icon name="alert" size={17} />
      </span>
      <p className="min-w-0 flex-[1_1_320px] text-[13px] leading-[1.5]">
        <strong className={`font-extrabold ${ink}`}>{title}</strong> {line}
      </p>
      <button type="button" onClick={() => open(place)} className="min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white">
        {opens(shell, place)}
      </button>
      <button type="button" aria-label={t("holds.hide")} title={t("holds.hide")} onClick={hide} className="grid size-[34px] shrink-0 place-items-center rounded-[9px] text-ink2">
        <Icon name="x" size={16} />
      </button>
    </div>
  );
}

type BannerProps = { shell: Ready; hold: Hold; summary: UsageSummary | undefined; open: Open; hide: () => void };

function Banner({ shell, hold, summary, open, hide }: BannerProps) {
  const { t, settings } = shell;
  const { reason, provider, model, waiting } = hold;
  const about = isLimit(reason)
    ? summary && spentWords(shell, summary, reason === "spend_limit_day" ? "day" : "month")
    : provider && `${[t(`models.name.${provider}`), model].filter((part) => part !== null).join(", ")}.`;
  const waits = waiting === 0 ? "" : t("holds.waiting", { number: count(settings.language, waiting) });
  return <Strip shell={shell} title={because(shell, hold)} line={joined(about ?? "", goesOn(shell, hold), waits)} place={placeOf(hold)} open={open} hide={hide} />;
}

/** Says that the calls of a plan cost extra now. Hidden, it stays away for as long as they do. */
function PaidExtra({ shell, plan, summary, open }: Omit<BannerProps, "hold" | "hide"> & { plan: Provider }) {
  const [isHidden, setIsHidden] = useState(false);
  if (isHidden) return null;
  const { t } = shell;
  const line = joined(`${t(`models.name.${plan}`)}.`, summary ? spentWords(shell, summary, "day") : "");
  return <Strip shell={shell} isWarning title={t("holds.paid_extra")} line={line} place="models" open={open} hide={() => setIsHidden(true)} />;
}

type BannersProps = Pick<BannerProps, "shell" | "summary" | "open"> & { holds: readonly Hold[]; paidExtra: readonly Provider[] };

/** Across the top of every screen: what stopped the app's AI work and needs the user, and the plans whose calls cost extra now. */
export function Banners({ shell, holds, paidExtra, summary, open }: BannersProps) {
  const [hidden, setHidden] = useState<readonly string[]>([]);
  return (
    <div>
      {paidExtra.map((plan) => (
        <PaidExtra key={plan} shell={shell} plan={plan} summary={summary} open={open} />
      ))}
      {holds
        .filter((hold) => needsTheUser(hold) && !hidden.includes(identity(hold)))
        .map((hold) => (
          <Banner key={identity(hold)} shell={shell} hold={hold} summary={summary} open={open} hide={() => setHidden([...hidden, identity(hold)])} />
        ))}
    </div>
  );
}
