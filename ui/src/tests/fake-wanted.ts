import type { Input } from "../api/client";
import type { Prefs, Step, WantedPlace } from "../api/types";

const order: readonly Step[] = ["language", "model", "resume", "wanted", "done"];
const currencies: Readonly<Record<string, string>> = { DE: "EUR", FR: "EUR", IN: "INR", US: "USD" };
const cities: readonly WantedPlace[] = [
  { geonames_id: 2950159, label: "Berlin, Germany", kind: "city" },
  { geonames_id: 5083330, label: "Berlin, New Hampshire, United States", kind: "city" },
  { geonames_id: null, label: "Remote", kind: "remote" },
];
const titles = ["Platform Engineer", "Platform Software Engineer", "Data Engineer"];

/** The core's onboarding and search preferences as the app sees them. A model finds `resumeTitles` in the resume. */
export function fakeWanted(first: Step, kept: Partial<Prefs>) {
  let step = first;
  let prefs: Omit<Prefs, "default_currency"> = {
    titles: [],
    places: [],
    workplaces: ["remote", "hybrid", "onsite"],
    job_types: ["full_time", "part_time", "contract", "temporary", "internship", "volunteer", "per_diem", "other"],
    pay_floor: null,
    freshness_days: null,
    exclude_companies: [],
    exclude_keywords: [],
    suggested: null,
    ...kept,
  };
  const resumeTitles = ["Backend Engineer", "Site Reliability Engineer"];
  const starts = (text: string, words: string): boolean => words.toLowerCase().startsWith(text.toLowerCase());

  function answer(country: string | null): Prefs {
    return { ...prefs, default_currency: country === null ? null : (currencies[country] ?? null) };
  }

  return {
    step: () => step,
    prefs: () => prefs,
    run(name: string, input: unknown, country: string | null): unknown {
      switch (name) {
        case "onboarding.state":
          return { step };
        case "onboarding.complete":
          if ((input as Input<"onboarding.complete">).step === step) step = order[order.indexOf(step) + 1] ?? "done";
          return { step };
        case "prefs.get":
          return answer(country);
        case "prefs.save":
          prefs = { ...prefs, ...(input as Input<"prefs.save">) };
          return answer(country);
        case "titles.from_resume":
          prefs = { ...prefs, titles: prefs.titles.length === 0 ? resumeTitles : prefs.titles, suggested: { titles: resumeTitles, is_old: false } };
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
