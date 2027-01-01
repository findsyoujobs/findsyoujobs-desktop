import type { JobList, JobRow, Language, LastRead, MissingBoards, Pay, SearchPart, Sources } from "../api/types";
import { countryName } from "../countries";
import type { Translate } from "../i18n/i18n";

const day = 86_400_000;

/** Every kind of job board the core reads, by the name its site gives itself. */
export const boards: Readonly<Record<string, string>> = {
  arbeitnow: "Arbeitnow",
  arbeitsagentur: "Arbeitsagentur",
  ashby: "Ashby",
  bamboohr: "BambooHR",
  breezy: "Breezy",
  foundit: "foundit",
  glassdoor: "Glassdoor",
  greenhouse: "Greenhouse",
  hackernews: "Hacker News",
  indeed: "Indeed",
  instahyre: "Instahyre",
  lever: "Lever",
  naukri: "Naukri",
  personio: "Personio",
  recruitee: "Recruitee",
  reed: "Reed",
  remoteok: "Remote OK",
  remotive: "Remotive",
  rss: "RSS",
  smartrecruiters: "SmartRecruiters",
  teamtailor: "Teamtailor",
  weworkremotely: "We Work Remotely",
  workable: "Workable",
  workday: "Workday",
  xing: "XING",
};

/** The job boards that the core can't read in any country yet. */
const planned: Readonly<Record<string, string>> = {
  adzuna: "Adzuna",
  cvlibrary: "CV-Library",
  cwjobs: "CWJobs",
  linkedin: "LinkedIn",
  seek: "Seek",
  stepstone: "StepStone",
  totaljobs: "Totaljobs",
};

/** The name of each part of a job search. */
export const parts = {
  title: "wanted.titles",
  place: "wanted.places",
  workplace: "discover.where",
  job_type: "wanted.types",
  pay: "wanted.pay",
  company: "wanted.companies",
  keyword: "wanted.words",
  age: "discover.within",
} as const satisfies Record<SearchPart, string>;

export function boardName(source: string): string {
  const name = boards[source] ?? planned[source];
  if (name === undefined) {
    throw new Error(`the core names the job board ${source}, and ui/src/discover/words.ts has no name for it`);
  }
  return name;
}

/** Each country beside the job boards that the app can't read there yet, such as "Adzuna and CV-Library". */
export function unreadBoards(language: Language, missing: readonly MissingBoards[]): { country: string; boards: string }[] {
  const names = new Intl.ListFormat(language);
  return missing.map(({ country, boards }) => ({ country: countryName(language, country), boards: names.format(boards.map(boardName)) }));
}

/** The company a job board belongs to, or the board's address while the app does not know its name. */
export function companyName({ company, url }: { company: string | null; url: string }): string {
  return company ?? url.replace("https://", "");
}

/** A moment as a date and a time, such as "Dec 25, 11:02 AM". It stays true while the window stands open. */
export function moment(language: string, at: number): string {
  return new Intl.DateTimeFormat(language, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }).format(at);
}

/** A moment near now, such as "9:00 AM" today and "Dec 25, 9:00 AM" on another day. */
export function soon(language: string, at: number): string {
  const isToday = new Date(at).toDateString() === new Date().toDateString();
  return isToday ? new Intl.DateTimeFormat(language, { hour: "numeric", minute: "2-digit" }).format(at) : moment(language, at);
}

/** What the last scan got from a job board, and when. */
export function lastRead(t: Translate, language: string, read: LastRead | null): string {
  if (read === null) return t("discover.follow.unread");
  return t("discover.follow.read", { number: count(language, read.jobs), when: moment(language, read.at) });
}

/** When the next scan starts by itself, or what starts it when no time does. */
export function nextScan(t: Translate, language: string, { scan_every, next_scan_at }: Pick<Sources, "scan_every" | "next_scan_at">): string {
  if (scan_every === "app_open") return t("discover.next_open");
  if (scan_every === "off") return t("discover.next_press", { scan: t("discover.scan") });
  return next_scan_at === null ? "" : t("discover.next_scan", { when: moment(language, next_scan_at) });
}

/** The next scan in a few words, beside the last one. It says nothing if only a press starts it. */
export function comingScan(t: Translate, language: string, { scan_every, next_scan_at }: Pick<Sources, "scan_every" | "next_scan_at">): string {
  if (scan_every === "app_open") return t("discover.next_opens");
  return next_scan_at === null ? "" : t("discover.next", { when: soon(language, next_scan_at) });
}

/** How long work took, such as "7 minutes 24 seconds", or "7m 24s" when it is narrow. */
export function lasted(language: string, ms: number, unitDisplay: "long" | "narrow" = "long"): string {
  const seconds = Math.max(1, Math.round(ms / 1000));
  const words = (unit: "minute" | "second", amount: number): string => new Intl.NumberFormat(language, { style: "unit", unit, unitDisplay }).format(amount);
  const [minutes, rest] = [Math.floor(seconds / 60), seconds % 60];
  return [minutes > 0 ? words("minute", minutes) : "", rest > 0 ? words("second", rest) : ""].filter((part) => part !== "").join(" ");
}

/** How long ago a day was, such as "today" or "2 days ago". */
export function ago(language: string, at: number, style: "long" | "narrow"): string {
  const days = Math.round((new Date(at).setHours(0, 0, 0, 0) - new Date().setHours(0, 0, 0, 0)) / day);
  const words = new Intl.RelativeTimeFormat(language, { numeric: "auto", style });
  if (days > -60) return words.format(days, "day");
  if (days > -730) return words.format(Math.round(days / 30.4), "month");
  return words.format(Math.round(days / 365), "year");
}

/** The 2 ends of a year's pay, such as "$113K–$159K", or nothing when the core is not sure of the amount. */
export function payEnds(language: string, { min, max, currency }: Pay): string | undefined {
  const amounts = [min, max].filter((amount) => amount !== null);
  if (currency === null || amounts.length === 0) return undefined;
  const money = new Intl.NumberFormat(language, { style: "currency", currency, notation: "compact", maximumFractionDigits: 1 });
  return [...new Set(amounts.map((amount) => money.format(amount)))].join("–");
}

/** A year's pay in the user's own number format, or the posting's own words when the core is not sure of the amount. */
export function payWords(t: Translate, language: string, pay: Pay): string {
  const ends = payEnds(language, pay);
  if (ends === undefined) return pay.text;
  if (pay.max === null) return t("discover.pay.from", { pay: ends });
  if (pay.min === null) return t("discover.pay.up_to", { pay: ends });
  return t("discover.pay.year", { pay: ends });
}

/** Who hires and where. A job that names no place says so, or that the app has not read its page yet. */
export function place(t: Translate, { company, location, names_place, is_place_unread, workplace }: Pick<JobRow, "company" | "location" | "names_place" | "is_place_unread" | "workplace">, saysHow: boolean): string {
  const isSaid = location.toLowerCase().replace(/[^a-z]/g, "").includes(workplace);
  const how = workplace === "unknown" || isSaid || (names_place && !saysHow) ? "" : t(`discover.workplace.${workplace}`);
  const unnamed = workplace === "remote" ? "discover.no_country" : "discover.no_place";
  const nowhere = names_place ? "" : t(is_place_unread ? "discover.place_unread" : unnamed);
  return [company, location, how, nowhere].filter((part) => part !== "").join(" · ");
}

export function daysWords(language: string, days: number): string {
  const [amount, unit] = days === 1 ? [24, "hour"] : [days, "day"];
  return new Intl.NumberFormat(language, { style: "unit", unit, unitDisplay: "long" }).format(amount);
}

/** How many jobs have an unclear place, beside the `clear` ones of the same list if it has some, and how many of them wait for a page read. */
export function unclearWords(t: Translate, language: string, { unclear, unclear_unread }: Pick<JobList, "unclear" | "unclear_unread">, clear: number): string {
  const number = count(language, unclear);
  const words = clear > 0 ? t("discover.unclear.number", { clear: count(language, clear), number }) : t("discover.unclear.only", { number });
  return unclear_unread > 0 ? `${words} · ${t("discover.unclear.unread", { number: count(language, unclear_unread) })}` : words;
}

export function count(language: string, number: number): string {
  return new Intl.NumberFormat(language).format(number);
}
