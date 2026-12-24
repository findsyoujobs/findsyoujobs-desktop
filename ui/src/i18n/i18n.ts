import { createInstance, type TFunction } from "i18next";
import type { Language } from "../api/types";
import type en from "./locales/en.json";

declare module "i18next" {
  interface CustomTypeOptions {
    resources: { translation: typeof en };
  }
}

type LanguageEntry = { name: string; dir: "ltr" | "rtl"; load: () => Promise<{ default: typeof en }> };

export type Translate = TFunction;

/** The UI's languages, in the order the language list shows them, each under its own name. */
export const languages: Readonly<Record<Language, LanguageEntry>> = {
  en: { name: "English", dir: "ltr", load: () => import("./locales/en.json") },
  de: { name: "Deutsch", dir: "ltr", load: () => import("./locales/de.json") },
  es: { name: "Español", dir: "ltr", load: () => import("./locales/es.json") },
  fr: { name: "Français", dir: "ltr", load: () => import("./locales/fr.json") },
  hi: { name: "हिन्दी", dir: "ltr", load: () => import("./locales/hi.json") },
  it: { name: "Italiano", dir: "ltr", load: () => import("./locales/it.json") },
  ja: { name: "日本語", dir: "ltr", load: () => import("./locales/ja.json") },
  nl: { name: "Nederlands", dir: "ltr", load: () => import("./locales/nl.json") },
  pl: { name: "Polski", dir: "ltr", load: () => import("./locales/pl.json") },
  pt: { name: "Português", dir: "ltr", load: () => import("./locales/pt.json") },
  ru: { name: "Русский", dir: "ltr", load: () => import("./locales/ru.json") },
  zh: { name: "中文", dir: "ltr", load: () => import("./locales/zh.json") },
  ar: { name: "العربية", dir: "rtl", load: () => import("./locales/ar.json") },
};

/** The translator of 1 language. A key it lacks shows as the key, never as English. */
export async function translator(language: Language): Promise<Translate> {
  const { default: translation } = await languages[language].load();
  return createInstance().init({
    lng: language,
    resources: { [language]: { translation } },
    interpolation: { escapeValue: false },
  });
}
