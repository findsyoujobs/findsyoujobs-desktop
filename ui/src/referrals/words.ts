import type { AskKind, JobReferral, LimitOn, PeopleAccount, PersonStanding, ReferralPerson, Referrals, SentAsk, SitePause } from "../api/types";
import { count, daysWords, moment } from "../discover/words";
import type { IconName } from "../icons";
import type { Ready } from "../shell";

/** The most characters the site takes in the note of an invite. */
export const mostInNote = 200;
const day = 86_400_000;
const stale = 60 * day;

export const chips: Readonly<Record<PersonStanding, string>> = {
  found: "bg-fill text-ink2",
  no_reply: "bg-fill text-ink2",
  declined: "bg-fill text-ink2",
  queued: "bg-warnSoft text-warnInk",
  replied: "bg-warnSoft text-warnInk",
  not_confirmed: "bg-warnSoft text-warnInk",
  checking: "bg-accSoft text-accText",
  invite_sent: "bg-accSoft text-accText",
  message_sent: "bg-accSoft text-accText",
  accepted: "bg-goodSoft text-goodInk",
  referred: "bg-goodSoft text-goodInk",
  paused: "bg-badSoft text-bad",
};

/** Whose turn it is. Nobody has a turn with a person the app did not ask. */
export type Turn = "on_you" | "on_them" | "finished";
const turns: Readonly<Record<PersonStanding, Turn | undefined>> = {
  found: undefined,
  replied: "on_you",
  queued: "on_them",
  paused: "on_them",
  checking: "on_them",
  invite_sent: "on_them",
  message_sent: "on_them",
  accepted: "on_them",
  referred: "finished",
  declined: "finished",
  no_reply: "finished",
  not_confirmed: "finished",
};

export type Shown = { search: string; company: string; turn: Turn | "any" };

function isToday(at: number): boolean {
  return new Date(at).toDateString() === new Date().toDateString();
}

function clock(language: string, at: number): string {
  return new Intl.DateTimeFormat(language, { hour: "numeric", minute: "2-digit" }).format(at);
}

/** A moment by itself, such as "10:05 AM" today and "Dec 17, 10:05 AM" on another day. */
export function stamp({ settings: { language } }: Ready, at: number): string {
  return isToday(at) ? clock(language, at) : moment(language, at);
}

/** A day such as "Dec 17", or the time when the day is today. */
export function stampDay({ settings: { language } }: Ready, at: number): string {
  return isToday(at) ? clock(language, at) : new Intl.DateTimeFormat(language, { month: "short", day: "numeric" }).format(at);
}

/** A moment inside a sentence, such as "at 10:05 AM" today and "Dec 17 at 10:05 AM" on another day. */
export function whenSaid(shell: Ready, at: number): string {
  const { t, settings } = shell;
  const time = clock(settings.language, at);
  if (isToday(at)) return t("referrals.today_at", { time });
  return t("referrals.day_at", { day: stampDay(shell, at), time });
}

/** 1 person of 1 application. */
export type Row = { job: JobReferral; person: ReferralPerson };

export function rowsOf(jobs: readonly JobReferral[]): Row[] {
  return jobs.flatMap((job) => job.people.map((person) => ({ job, person })));
}

function matches({ job, person }: Row, { search, company, turn }: Shown): boolean {
  const words = `${person.name} ${person.headline}`.toLowerCase();
  return words.includes(search.trim().toLowerCase()) && (company === "" || job.company === company) && (turn === "any" || turns[person.standing] === turn);
}

/** The applications with the people that the filters let through. One with nobody shows only while no filter is on, or while its employer is a question that waits on the candidate. */
export function shownJobs(jobs: readonly JobReferral[], shown: Shown): JobReferral[] {
  const isSearched = shown.search.trim() !== "";
  const isFiltered = isSearched || shown.turn !== "any";
  return jobs
    .filter(({ company }) => shown.company === "" || company === shown.company)
    .map((job) => ({ ...job, people: job.people.filter((person) => !person.is_archived && matches({ job, person }, shown)) }))
    .filter(({ people, companies }) => !isFiltered || people.length > 0 || (companies.length > 0 && shown.turn === "on_you" && !isSearched));
}

function replied({ jobs }: Referrals): number {
  return new Set(rowsOf(jobs).filter(({ person }) => person.standing === "replied").map(({ person }) => person.contact_id)).size;
}

/** What waits for the candidate: the replies, and each employer that they have to find on the site. */
export function waitingOnYou(list: Referrals): number {
  const unclear = list.jobs.filter(({ companies }) => companies.length > 0);
  return replied(list) + new Set(unclear.map(({ company }) => company)).size;
}

/** The asks that did not go out yet. */
export function queued({ jobs }: Referrals): SentAsk[] {
  return rowsOf(jobs).flatMap(({ person }) => person.asks.filter(({ state }) => state === "queued"));
}

/** The pause that stops all work on the site. A limit stops 1 kind alone. */
export function pauseOfAll({ pauses }: PeopleAccount): SitePause | undefined {
  return pauses.find(({ meter }) => meter === null);
}

/** The limit that stops 1 kind of work. */
export function limitOn({ pauses }: PeopleAccount, kind: LimitOn): SitePause | undefined {
  return pauses.find(({ meter }) => meter === kind);
}

/** Tells if the time that a pause names has passed. The app goes on once it has read the site. */
export function isOver({ until }: SitePause): boolean {
  return until !== null && until <= Date.now();
}

/** Tells if nothing goes out now, because of the site or because the candidate has to do something there. */
export function isHeld(account: PeopleAccount): boolean {
  return account.state !== "connected" || pauseOfAll(account) !== undefined;
}

/** What the header says after the screen's name. */
export function summary(shell: Ready, list: Referrals): string {
  const { t, settings } = shell;
  const { account, jobs } = list;
  const words = (key: "people" | "companies" | "asks_today" | "asks_paused" | "replies", number: number): string => t(`referrals.${key}`, { count: number, number: count(settings.language, number) });
  const people = new Set(rowsOf(jobs).map(({ person }) => person.contact_id)).size;
  if (people === 0) return t("referrals.nobody");
  const companies = new Set(jobs.filter((job) => job.people.length > 0).map(({ company }) => company)).size;
  const asks = queued(list);
  const goOut = isHeld(account) ? asks.length : asks.filter(({ goes_at }) => goes_at !== null && isToday(goes_at)).length;
  const replies = replied(list);
  return [
    t("referrals.found_at", { people: words("people", people), companies: words("companies", companies) }),
    ...(goOut > 0 ? [words(isHeld(account) ? "asks_paused" : "asks_today", goOut)] : []),
    ...(replies > 0 ? [words("replies", replies)] : []),
  ].join(" · ");
}

function held(shell: Ready, account: PeopleAccount, kind: AskKind | undefined): string {
  const { t } = shell;
  const { state, state_since, settings, site } = account;
  const pause = pauseOfAll(account);
  if (state === "signed_out") return t("referrals.held.signed_out", { when: stamp(shell, state_since) });
  if (state === "checkpoint") return t("referrals.held.checkpoint", { site });
  if (state === "to_continue") return t("referrals.held.to_continue");
  if (state === "off") return t("referrals.held.off", { site });
  if (pause !== undefined) {
    if (pause.until === null) return t("referrals.held.for_good", { site });
    return isOver(pause) ? t("referrals.held.over", { site }) : t("referrals.held.until", { when: stamp(shell, pause.until) });
  }
  if (!settings.asks_first) return t("referrals.held.asks_off");
  const limited = kind === "message" ? "messages" : "invites";
  return limitOn(account, limited) ? t(`referrals.banner.over_${limited}`, { site }) : t("referrals.step.soon");
}

/** What the app does next for a person, or what the candidate does. */
export function nextStep(shell: Ready, account: PeopleAccount, { job, person }: Row): string {
  const { t, settings } = shell;
  const { site } = account;
  const next = person.asks.find(({ state }) => state === "queued");
  switch (person.standing) {
    case "found":
      if (person.not_asked !== null) return t(`referrals.not_asked.${person.not_asked}`, { site });
      if (job.ended_at !== null) return t("referrals.step.too_late");
      return t("referrals.step.found", { number: count(settings.language, account.settings.people_per_job) });
    case "accepted":
    case "queued": {
      if (next === undefined) return t("referrals.step.reading");
      if (next.goes_at === null) return held(shell, account, next.kind);
      const when = whenSaid(shell, next.goes_at);
      if (next.kind === "message") return t("referrals.step.message", { when });
      if (next.text === "") return t(next.spent_notes === null ? "referrals.step.bare" : "referrals.step.none_left", { when });
      return [t("referrals.step.noted", { when }), ...(next.spent_notes === null ? [] : [t("referrals.step.last_note")])].join(" ");
    }
    case "paused":
      return held(shell, account, next?.kind);
    case "checking":
      return t("referrals.step.checking", { site });
    case "invite_sent":
    case "message_sent":
    case "no_reply":
      return t("referrals.step.waiting", { when: stampDay(shell, person.since + stale) });
    case "replied":
      return t("referrals.step.replied");
    case "referred":
      return t("referrals.step.referred");
    case "declined":
      return t("referrals.step.declined");
    case "not_confirmed":
      return t("referrals.step.not_confirmed", { site });
  }
}

/** Why the app picked a person, from their job and how near they are. */
export function whyPicked({ t }: Ready, { role, degree }: ReferralPerson): string {
  const near = degree === 1 || degree === 2 || degree === 3 ? t(`referrals.why_near.${degree}`) : "";
  return [t(`referrals.why_role.${role}`), near].filter((part) => part !== "").join(" ");
}

/** The words for the state of a person. A queued message is no invite. */
export function chipWords({ t }: Ready, { standing, asks }: ReferralPerson): string {
  const isMessage = standing === "queued" && asks.find(({ state }) => state === "queued")?.kind === "message";
  return t(isMessage ? "referrals.message_queued" : `referrals.standing.${standing}`);
}

/** The button that opens the words of the asks to a person, or nothing when there are none. */
export function readWords({ t }: Ready, { asks, replies }: ReferralPerson): string | undefined {
  const [first] = asks;
  if (first === undefined) return undefined;
  if (replies.length > 0) return t("referrals.read.thread");
  if (asks.length > 1) return t("referrals.read.both");
  if (first.kind === "message") return t("referrals.read.message");
  return t(first.text === "" ? "referrals.read.invite" : "referrals.read.note");
}

/** What the pill of an application says about its wait. */
export function waitPill(shell: Ready, { applies_at, applies_because, ended_at, people }: JobReferral, wait: number): { icon: IconName; tone: string; words: string } | undefined {
  const { t, settings } = shell;
  if (applies_at !== null && applies_because !== null) {
    const isAsked = people.some(({ asks }) => asks.some(({ goes_at, sent_at }) => sent_at !== null || (goes_at !== null && goes_at < applies_at)));
    const because = applies_because === "days_over" && !isAsked ? "days_unasked" : applies_because;
    const words = t(`referrals.applies.${because}`, { when: whenSaid(shell, applies_at), days: daysWords(settings.language, wait) });
    return { icon: "clock", tone: "bg-accSoft text-accText", words };
  }
  if (ended_at === null) return undefined;
  const answered = people.find(({ replies }) => replies.some(({ answer, read_at }) => (answer === "yes" || answer === "other") && read_at <= ended_at));
  if (answered === undefined) return { icon: "clock", tone: "bg-fill text-ink3", words: t("referrals.ended.over", { when: whenSaid(shell, ended_at) }) };
  return { icon: "check", tone: "bg-goodSoft text-goodInk", words: t("referrals.ended.reply", { name: answered.name, when: whenSaid(shell, ended_at) }) };
}
