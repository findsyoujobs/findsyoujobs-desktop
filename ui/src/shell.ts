import { call, on } from "./api/client";
import type { AppInfo, Language, ListedCountry, Settings, SettingsPatch } from "./api/types";
import { computersLanguage } from "./countries";
import { languages, type Translate, translator } from "./i18n/i18n";

const systems = ["macos", "windows", "linux"] as const;
export type System = (typeof systems)[number];

type Picks = Pick<Settings, "language" | "theme">;
export type Change = Pick<SettingsPatch, "language" | "theme" | "country" | "scoring_cap" | "spend_limit_day_usd" | "spend_limit_month_usd" | "extra_usage_allowed" | "autopilot_apply" | "autopilot_min_score">;
type Waiting = { phase: "waiting" };
type Failed = { phase: "failed"; t: Translate; settings: Picks; error: unknown; retry: () => void };
export type Unsaved = { change: Change; error: unknown; retry: () => void };
export type Ready = {
  phase: "ready";
  t: Translate;
  settings: Settings;
  picked: Settings;
  info: AppInfo;
  countries: readonly ListedCountry[];
  system: System;
  unsaved: Unsaved | undefined;
  /** Tells if the core kept the change. */
  save: (change: Change) => Promise<boolean>;
};
export type Shell = Waiting | Failed | Ready;
export type ShellStore = { read: () => Shell; subscribe: (changed: () => void) => () => void };

const themes = ["light", "system", "dark"] as const;

/** The kept language and theme, which the core writes in the page's address so that the first paint has them. */
function picksInTheAddress(): Picks {
  const address = new URLSearchParams(location.search);
  const language = (Object.keys(languages) as Language[]).find((code) => code === address.get("language"));
  const theme = themes.find((name) => name === address.get("theme"));
  return { language: language ?? "en", theme: theme ?? "system" };
}

function systemOf(info: AppInfo): System {
  const system = systems.find((name) => name === info.os);
  if (system === undefined) {
    throw new Error(`app.info names the OS ${info.os}, and the app ships for ${systems.join(", ")}`);
  }
  return system;
}

/** Takes the computer's language until the user picks a language or a country, which keeps a country. */
async function firstLanguage(kept: Settings): Promise<Settings> {
  const language = computersLanguage();
  return kept.country !== null || language === undefined || language === kept.language ? kept : call("settings.update", { language });
}

/** Asks the core for the settings and the app's info, and keeps the page's language, direction and theme in step with them. `moved` hears that the core kept another country. */
export function startShell(moved: () => void): ShellStore {
  const darkSystem = matchMedia("(prefers-color-scheme: dark)");
  const watchers = new Set<() => void>();
  const untilTheCoreAnswers = picksInTheAddress();
  let shell: Shell;
  let changedEarly = false;
  let settingsChanged = (): void => {
    changedEarly = true;
  };

  function paint(): void {
    const { language, theme } = shell.phase === "waiting" ? untilTheCoreAnswers : shell.settings;
    const page = document.documentElement;
    page.lang = language;
    page.dir = languages[language].dir;
    page.dataset["theme"] = theme === "system" ? (darkSystem.matches ? "dark" : "light") : theme;
  }

  function show(next: Shell): void {
    shell = next;
    paint();
    for (const changed of watchers) {
      changed();
    }
  }

  function run(t: Translate, settings: Settings, info: AppInfo, countries: readonly ListedCountry[]): void {
    let now: Ready = { phase: "ready", t, settings, picked: settings, info, countries, system: systemOf(info), unsaved: undefined, save };
    let saves: Promise<unknown> = Promise.resolve();
    let queued = 0;

    function save(change: Change): Promise<boolean> {
      queued += 1;
      const saved = saves.then(() => keep(change));
      saves = saved;
      now = { ...now, picked: { ...now.picked, ...change } };
      show(now);
      return saved;
    }

    async function keep(change: Change): Promise<boolean> {
      let isKept = false;
      try {
        await languages[change.language ?? now.settings.language].load();
        await take(await call("settings.update", change));
        now = { ...now, unsaved: undefined };
        isKept = true;
      } catch (error: unknown) {
        reportError(error);
        now = { ...now, unsaved: { change, error, retry: () => void save(change) } };
      }
      queued -= 1;
      showKept();
      return isKept;
    }

    async function readAgain(): Promise<void> {
      try {
        await take(await call("settings.get", {}));
        showKept();
      } catch (error: unknown) {
        reportError(error);
      }
    }

    async function take(kept: Settings): Promise<void> {
      if (kept.country !== now.settings.country) moved();
      const words = await translator(kept.language);
      const { unsaved } = now;
      const isHeld = unsaved && Object.entries(unsaved.change).every(([name, value]) => Object.is(kept[name as keyof Change], value));
      now = { ...now, t: words, settings: kept, unsaved: isHeld ? undefined : unsaved };
    }

    function showKept(): void {
      if (queued === 0) {
        now = { ...now, picked: now.settings };
      }
      show(now);
    }

    settingsChanged = () => {
      saves = saves.then(readAgain);
    };
    show(now);
    if (changedEarly) settingsChanged();
  }

  async function open(): Promise<void> {
    show({ phase: "waiting" });
    let settings: Picks = { ...untilTheCoreAnswers, language: "en" };
    try {
      const kept = await firstLanguage(await call("settings.get", {}));
      const t = await translator(kept.language);
      settings = kept;
      const [info, { countries }] = await Promise.all([call("app.info", {}), call("countries.list", {})]);
      run(t, kept, info, countries);
    } catch (error: unknown) {
      reportError(error);
      show({ phase: "failed", t: await translator(settings.language), settings, error, retry: () => void open() });
    }
  }

  darkSystem.addEventListener("change", paint);
  void on("settings.changed", () => settingsChanged()).catch(reportError);
  void open();

  return {
    read: () => shell,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
  };
}
