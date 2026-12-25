import type { Language, ListedCountry } from "./api/types";
import { languages } from "./i18n/i18n";

const computer = (): Intl.Locale => new Intl.Locale(navigator.language);

export function countryName(language: Language, code: string): string {
  return new Intl.DisplayNames(language, { type: "region" }).of(code) ?? code;
}

/** Every country under its name in `language`, in that language's order. */
export function byName(language: Language, countries: readonly ListedCountry[]): { code: string; name: string }[] {
  const names = new Intl.DisplayNames(language, { type: "region" });
  const { compare } = new Intl.Collator(language);
  return countries.map(({ code }) => ({ code, name: names.of(code) ?? code })).sort((one, other) => compare(one.name, other.name));
}

/** The country the computer is set to, if the app lists it. */
export function computersCountry(countries: readonly ListedCountry[]): string | undefined {
  const { region } = computer();
  return countries.find(({ code }) => code === region)?.code;
}

/** The language the computer is set to, if the app speaks it. */
export function computersLanguage(): Language | undefined {
  const { language } = computer();
  return (Object.keys(languages) as Language[]).find((code) => code === language);
}
