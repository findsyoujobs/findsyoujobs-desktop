import { useState } from "react";
import type { Hold, HoldReason, UsageSummary } from "../api/types";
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
  return until === null ? "" : t(isLimit(reason) ? "holds.resets" : "holds.next", { when: moment(settings.language, until) });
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

/** A hold that ends only when the user does something, or that costs them a day when they do not. */
function needsTheUser({ reason, until }: Hold): boolean {
  return isLimit(reason) || reason === "auth_failed" || until === null;
}

function identity({ reason, provider, model, detail, until }: Hold): string {
  return JSON.stringify([reason, provider, model, detail, isLimit(reason) ? until : null]);
}

type BannerProps = { shell: Ready; hold: Hold; summary: UsageSummary | undefined; open: (place: "usage" | "models") => void; hide: () => void };

function Banner({ shell, hold, summary, open, hide }: BannerProps) {
  const { t, settings } = shell;
  const { reason, provider, model, waiting } = hold;
  const about = isLimit(reason)
    ? summary && spentWords(shell, summary, reason === "spend_limit_day" ? "day" : "month")
    : provider && `${[t(`models.name.${provider}`), model].filter((part) => part !== null).join(", ")}.`;
  const waits = waiting === 0 ? "" : t("holds.waiting", { number: count(settings.language, waiting) });
  return (
    <div role="alert" className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-line bg-badSoft px-[18px] py-2.5">
      <span className="text-bad">
        <Icon name="alert" size={17} />
      </span>
      <p className="min-w-0 flex-[1_1_320px] text-[13px] leading-[1.5]">
        <strong className="font-extrabold text-bad">{because(shell, hold)}</strong> {joined(about ?? "", goesOn(shell, hold), waits)}
      </p>
      <button
        type="button"
        onClick={() => open(isLimit(reason) ? "usage" : "models")}
        className="min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white"
      >
        {t(isLimit(reason) ? "holds.raise" : "discover.score.add_model")}
      </button>
      <button type="button" aria-label={t("holds.hide")} title={t("holds.hide")} onClick={hide} className="grid size-[34px] shrink-0 place-items-center rounded-[9px] text-ink2">
        <Icon name="x" size={16} />
      </button>
    </div>
  );
}

/** Across the top of every screen: what stopped the app's AI work and needs the user. */
export function Banners({ shell, holds, summary, open }: Pick<BannerProps, "shell" | "summary" | "open"> & { holds: readonly Hold[] }) {
  const [hidden, setHidden] = useState<readonly string[]>([]);
  return (
    <div>
      {holds
        .filter((hold) => needsTheUser(hold) && !hidden.includes(identity(hold)))
        .map((hold) => (
          <Banner key={identity(hold)} shell={shell} hold={hold} summary={summary} open={open} hide={() => setHidden([...hidden, identity(hold)])} />
        ))}
    </div>
  );
}
