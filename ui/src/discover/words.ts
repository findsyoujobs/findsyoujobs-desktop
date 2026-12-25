import type { Pay, Workplace } from "../api/types";
import type { Translate } from "../i18n/i18n";

const day = 86_400_000;

/** Every kind of job board the core reads, by the name its site gives itself. */
export const boards: Readonly<Record<string, string>> = {
  ashby: "Ashby",
  bamboohr: "BambooHR",
  breezy: "Breezy",
  greenhouse: "Greenhouse",
  lever: "Lever",
  personio: "Personio",
  recruitee: "Recruitee",
  smartrecruiters: "SmartRecruiters",
  teamtailor: "Teamtailor",
  workable: "Workable",
  workday: "Workday",
};

export function boardName(source: string): string {
  const name = boards[source];
  if (name === undefined) {
    throw new Error(`the core names the job board ${source}, and ui/src/discover/words.ts has no name for it`);
  }
  return name;
}

/** A moment as a date and a time, such as "Dec 25, 11:02 AM". It stays true while the window stands open. */
export function moment(language: string, at: number): string {
  return new Intl.DateTimeFormat(language, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }).format(at);
}

/** How long ago a day was, such as "today" or "2 days ago". */
export function ago(language: string, at: number, style: "long" | "narrow"): string {
  const days = Math.round((new Date(at).setHours(0, 0, 0, 0) - new Date().setHours(0, 0, 0, 0)) / day);
  const words = new Intl.RelativeTimeFormat(language, { numeric: "auto", style });
  if (days > -60) return words.format(days, "day");
  if (days > -730) return words.format(Math.round(days / 30.4), "month");
  return words.format(Math.round(days / 365), "year");
}

/** A year's pay in the user's own number format, or the posting's own words when the core is not sure of the amount. */
export function payWords(t: Translate, language: string, { min, max, currency, text }: Pay): string {
  if (currency === null || (min === null && max === null)) return text;
  const money = new Intl.NumberFormat(language, { style: "currency", currency, notation: "compact", maximumFractionDigits: 1 });
  if (max === null) return t("discover.pay.from", { pay: money.format(min ?? 0) });
  if (min === null) return t("discover.pay.up_to", { pay: money.format(max) });
  const ends = [...new Set([money.format(min), money.format(max)])];
  return t("discover.pay.year", { pay: ends.join("–") });
}

export function place(t: Translate, company: string, location: string, workplace: Workplace): string {
  return [company, location, workplace === "unknown" ? "" : t(`discover.workplace.${workplace}`)].filter((part) => part !== "").join(" · ");
}

export function daysWords(language: string, days: number): string {
  const [amount, unit] = days === 1 ? [24, "hour"] : [days, "day"];
  return new Intl.NumberFormat(language, { style: "unit", unit, unitDisplay: "long" }).format(amount);
}

export function count(language: string, number: number): string {
  return new Intl.NumberFormat(language).format(number);
}
