import { createInstance, type TFunction } from "i18next";
import type { Language } from "../api/types";
import type en from "./locales/en.json";

declare module "i18next" {
  interface CustomTypeOptions {
    resources: { translation: typeof en };
  }
}

type LanguageEntry = { dir: "ltr" | "rtl"; load: () => Promise<{ default: typeof en }> };

export type Translate = TFunction;

/** The UI's languages, each with its reading direction. */
export const languages: Readonly<Record<Language, LanguageEntry>> = {
  en: { dir: "ltr", load: () => import("./locales/en.json") },
  de: { dir: "ltr", load: () => import("./locales/de.json") },
  es: { dir: "ltr", load: () => import("./locales/es.json") },
  fr: { dir: "ltr", load: () => import("./locales/fr.json") },
  hi: { dir: "ltr", load: () => import("./locales/hi.json") },
  it: { dir: "ltr", load: () => import("./locales/it.json") },
  ja: { dir: "ltr", load: () => import("./locales/ja.json") },
  nl: { dir: "ltr", load: () => import("./locales/nl.json") },
  pl: { dir: "ltr", load: () => import("./locales/pl.json") },
  pt: { dir: "ltr", load: () => import("./locales/pt.json") },
  ru: { dir: "ltr", load: () => import("./locales/ru.json") },
  zh: { dir: "ltr", load: () => import("./locales/zh.json") },
  ar: { dir: "rtl", load: () => import("./locales/ar.json") },
};

/** The translator of 1 language. A key it lacks shows as the key, never as English. */
export async function translator(language: Language): Promise<Translate> {
  const { default: translation } = await languages[language].load();
  return createInstance().init({
    lng: language,
    resources: { [language]: { translation } },
  });
}
