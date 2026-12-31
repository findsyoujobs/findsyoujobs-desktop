import type { Input } from "../api/client";
import type { JobReferral, MeterUse, PeopleAccount, PeoplePatch, PeopleSettings, ReferralPerson, Referrals, SentAsk } from "../api/types";
import { application } from "./tracker";

const hour = 3_600_000;

export const choices: PeopleSettings = { asks_first: true, note_asks: true, people_per_job: 2, wait_days: 2, membership: "free", risk_pct: 100, back_off: "safest" };

/** The account of a candidate who connected no site. */
const off: PeopleAccount = {
  site: "LinkedIn",
  sent_url: "https://www.linkedin.com/mynetwork/invitation-manager/sent/",
  state: "off",
  state_since: 0,
  name: "",
  checked_at: null,
  read_at: null,
  pause: null,
  meters: [
    { meter: "notes", windows: [{ span: "month", used: 2, most: 3, own: null }], free_at: null },
    { meter: "invites", windows: [{ span: "day", used: 6, most: 13, own: null }, { span: "week", used: 21, most: 50, own: null }], free_at: null },
    { meter: "messages", windows: [{ span: "day", used: 4, most: 17, own: null }, { span: "week", used: 31, most: 83, own: null }], free_at: null },
  ],
  settings: choices,
  signing_in: null,
  is_reading: false,
};

export function account(more: Partial<PeopleAccount> = {}): PeopleAccount {
  const now = Date.now();
  return { ...off, state: "connected", state_since: now - 48 * hour, name: "Asha Raman", checked_at: now - 2 * hour, read_at: now - 2 * hour, ...more };
}

export function ask(more: Partial<SentAsk> = {}): SentAsk {
  return { id: "ask-1", kind: "invite", text: "Hi Mira, I would like to get a referral for the role of Backend Engineer at Lumen Health.", state: "queued", goes_at: null, sent_at: null, settled_at: null, spent_notes: null, ...more };
}

export function person(name: string, more: Partial<ReferralPerson> = {}): ReferralPerson {
  const handle = name.toLowerCase().replace(/[^a-z]+/g, "-");
  return {
    contact_id: handle,
    name,
    url: `https://www.linkedin.com/in/${handle}/`,
    headline: "Backend Engineer, payments",
    location: "Berlin",
    degree: 2,
    role: "peer",
    found_at: Date.now() - 30 * hour,
    standing: "found",
    since: Date.now() - 30 * hour,
    not_asked: null,
    accepted_at: null,
    is_never: false,
    is_archived: false,
    asks: [],
    replies: [],
    ...more,
  };
}

export function job(title: string, company: string, more: Partial<JobReferral> = {}): JobReferral {
  return {
    application_id: `application of ${company}`,
    job_id: `job of ${company}`,
    title,
    company,
    location: "Berlin",
    score: 86,
    stage: "seeking_referral",
    applies_at: Date.now() + 40 * hour,
    applies_because: "days_over",
    ended_at: null,
    is_searching: false,
    is_searched: true,
    companies: [],
    people: [],
    ...more,
  };
}

/** What the core knows of the people and the asks, and what each action leaves behind. */
export function fakeReferrals() {
  let list: Referrals = { account: off, jobs: [] };
  let signIns = 0;

  function change(next: Partial<PeopleAccount>): PeopleAccount {
    list = { ...list, account: { ...list.account, ...next } };
    return list.account;
  }

  function everybody(next: (person: ReferralPerson) => ReferralPerson): void {
    list = { ...list, jobs: list.jobs.map((one) => ({ ...one, people: one.people.map(next) })) };
  }

  return {
    hold(more: Partial<PeopleAccount>, ...jobs: JobReferral[]): void {
      list = { account: account(more), jobs };
    },
    change,
    /** The operation of the newest sign-in. */
    signIn: () => `sign-in-${signIns}`,
    /** Moves a person to another standing, as the app's work does. */
    stand(name: string, standing: ReferralPerson["standing"]): void {
      everybody((one) => (one.name === name ? { ...one, standing, asks: one.asks.map((sent) => ({ ...sent, goes_at: null })) } : one));
    },
    run(name: string, input: unknown): unknown {
      const { id } = input as { id?: string };
      switch (name) {
        case "referrals.list":
          return list;
        case "people.get":
        case "people.check":
          return list.account;
        case "people.connect":
          signIns += 1;
          return change({ signing_in: `sign-in-${signIns}` });
        case "people.disconnect":
          return change({ state: "off", name: "", checked_at: null });
        case "people.resume":
          return change({ state: "connected" });
        case "people.set": {
          const { limit, ...choice } = input as PeoplePatch;
          const { meters, settings } = list.account;
          const set = ({ meter, windows, ...use }: MeterUse): MeterUse => ({ ...use, meter, windows: windows.map((one) => (limit?.meter === meter && limit.span === one.span ? { ...one, most: limit.most ?? 13, own: limit.most ?? null } : one)) });
          return change({ settings: { ...settings, ...choice }, meters: meters.map(set) });
        }
        case "contacts.sync":
          return change({ is_reading: true });
        case "referrals.discover":
          list = { ...list, jobs: list.jobs.map((one) => (one.application_id === id ? { ...one, is_searching: true } : one)) };
          return {};
        case "referrals.resolve_company": {
          const { handle = null } = input as Input<"referrals.resolve_company">;
          const found = { companies: [], is_searching: handle !== null, is_searched: handle === null };
          list = { ...list, jobs: list.jobs.map((one) => (one.application_id === id ? { ...one, ...found } : one)) };
          return {};
        }
        case "referrals.start": {
          const card = application("Backend Engineer", "Lumen Health", "seeking_referral");
          list = { ...list, jobs: [job("Backend Engineer", "Lumen Health", { job_id: String(id), is_searching: true, is_searched: false, applies_at: Date.now() + 48 * hour })] };
          return card;
        }
        case "asks.stop":
          everybody((one) => (one.asks.some((sent) => sent.id === id) ? { ...one, standing: "found", not_asked: "stopped", asks: one.asks.map((sent) => ({ ...sent, state: "cancelled" })) } : one));
          return {};
        case "contacts.never_ask":
          everybody((one) => (one.contact_id === id ? { ...one, is_never: true } : one));
          return {};
        default:
          return undefined;
      }
    },
  };
}
