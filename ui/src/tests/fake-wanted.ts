import type { Input } from "../api/client";
import type { ErrorCode, Prefs, Step, TitlesCall, WantedPlace } from "../api/types";

const order: readonly Step[] = ["language", "model", "resume", "wanted", "chrome", "mailbox", "people", "done"];
const currencies: Readonly<Record<string, string>> = { DE: "EUR", FR: "EUR", IN: "INR", US: "USD" };
const cities: readonly WantedPlace[] = [
  { geonames_id: 2950159, label: "Berlin, Germany", kind: "city" },
  { geonames_id: 5083330, label: "Berlin, New Hampshire, United States", kind: "city" },
  { geonames_id: null, label: "Remote", kind: "remote" },
];
const countries: Readonly<Record<string, WantedPlace>> = {
  DE: { geonames_id: 2921044, label: "Germany", kind: "country" },
  FR: { geonames_id: 3017382, label: "France", kind: "country" },
  IN: { geonames_id: 1269750, label: "India", kind: "country" },
  US: { geonames_id: 6252001, label: "United States", kind: "country" },
};
const running: TitlesCall = { state: "running", error_code: null, model: "open/small", cost_usd: null, cost_source: null, waits_for: null };
const titles = ["Platform Engineer", "Platform Software Engineer", "Data Engineer"];

/** The core's onboarding and search preferences as the app sees them. A model finds `resumeTitles` in the resume at once, unless the test holds it. */
export function fakeWanted(first: Step, kept: Partial<Prefs>) {
  let step = first;
  let site: string | null = "LinkedIn";
  let isHeld = false;
  let calls = 0;
  let prefs: Omit<Prefs, "default_currency" | "places"> & { places: WantedPlace[] | undefined } = {
    titles: [],
    places: undefined,
    workplaces: ["remote", "hybrid", "onsite"],
    job_types: ["full_time", "part_time", "contract", "temporary", "internship", "volunteer", "per_diem", "other"],
    pay_floor: null,
    freshness_days: null,
    exclude_companies: [],
    exclude_keywords: [],
    scan_every: "day",
    suggested: null,
    titles_call: null,
    ...kept,
  };
  const resumeTitles = ["Backend Engineer", "Site Reliability Engineer"];
  const starts = (text: string, words: string): boolean => words.toLowerCase().startsWith(text.toLowerCase());

  function answer(country: string | null): Prefs {
    const home = country === null ? undefined : countries[country];
    return { ...prefs, places: prefs.places ?? (home ? [home] : []), default_currency: country === null ? null : (currencies[country] ?? null) };
  }

  /** Ends the call for titles, and gives the event the core sends for it. */
  function end(how?: ErrorCode | "interrupted") {
    const paid = { ...running, cost_usd: 0.0042, cost_source: "provider" as const };
    if (how === undefined) {
      const suggested = { titles: resumeTitles, is_old: false };
      prefs = { ...prefs, titles: prefs.titles.length === 0 ? resumeTitles : prefs.titles, suggested, titles_call: { ...paid, state: "succeeded" } };
    } else if (how === "interrupted") {
      prefs = { ...prefs, titles_call: { ...paid, state: "interrupted", cost_usd: null, cost_source: "unknown" } };
    } else {
      prefs = { ...prefs, titles_call: { ...paid, state: "failed", error_code: how } };
    }
    const { state = "succeeded", error_code = null } = prefs.titles_call ?? {};
    return { type: "operation.changed", id: "titles-1", kind: "titles", state, error_code, progress: null, progress_note: null };
  }

  function ask(): void {
    calls += 1;
    prefs = { ...prefs, titles_call: running };
    if (!isHeld) end();
  }

  return {
    step: () => step,
    prefs: () => prefs,
    /** This build has no module for a site of people, so its setup ends at the mailbox. */
    knowsNoSite: () => {
      site = null;
    },
    /** How many times a model was asked for titles. */
    calls: () => calls,
    hold: () => {
      isHeld = true;
    },
    end,
    askOnce(): void {
      if (prefs.titles_call === null) ask();
    },
    resumeSaved(isEdit: boolean): void {
      const { suggested, titles_call } = prefs;
      prefs = { ...prefs, titles_call: isEdit ? titles_call : null, suggested: suggested && { ...suggested, is_old: true } };
    },
    run(name: string, input: unknown, country: string | null): unknown {
      switch (name) {
        case "onboarding.state":
          return { step, site };
        case "onboarding.complete":
          if ((input as Input<"onboarding.complete">).step === step) step = order[order.indexOf(step) + 1] ?? "done";
          if (step === "people" && site === null) step = "done";
          return { step, site };
        case "prefs.get":
          return answer(country);
        case "prefs.save":
          prefs = { ...prefs, ...(input as Input<"prefs.save">) };
          return answer(country);
        case "titles.from_resume":
          ask();
          return answer(country);
        case "titles.suggest":
          return { titles: titles.filter((title) => starts((input as Input<"titles.suggest">).text, title)) };
        case "places.suggest":
          return { places: cities.filter(({ label }) => starts((input as Input<"places.suggest">).text, label)) };
        default:
          return undefined;
      }
    },
  };
}
