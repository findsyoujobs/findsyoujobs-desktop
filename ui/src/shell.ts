import { call } from "./api/client";
import type { AppInfo, Language, Settings } from "./api/types";
import { languages, type Translate, translator } from "./i18n/i18n";

const systems = ["macos", "windows", "linux"] as const;
export type System = (typeof systems)[number];

type Picks = Pick<Settings, "language" | "theme">;
type Waiting = { phase: "waiting" };
type Failed = { phase: "failed"; t: Translate; settings: Picks; error: unknown; retry: () => void };
export type Unsaved = { change: Partial<Picks>; error: unknown; retry: () => void };
export type Ready = {
  phase: "ready";
  t: Translate;
  settings: Settings;
  picked: Settings;
  info: AppInfo;
  system: System;
  unsaved: Unsaved | undefined;
  save: (change: Partial<Picks>) => void;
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

/** Asks the core for the settings and the app's info, and keeps the page's language, direction and theme in step with them. */
export function startShell(): ShellStore {
  const darkSystem = matchMedia("(prefers-color-scheme: dark)");
  const watchers = new Set<() => void>();
  const untilTheCoreAnswers = picksInTheAddress();
  let shell: Shell;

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

  function run(t: Translate, settings: Settings, info: AppInfo): void {
    let now: Ready = { phase: "ready", t, settings, picked: settings, info, system: systemOf(info), unsaved: undefined, save };
    let saves = Promise.resolve();
    let queued = 0;

    function save(change: Partial<Picks>): void {
      queued += 1;
      saves = saves.then(() => keep(change));
      now = { ...now, picked: { ...now.picked, ...change } };
      show(now);
    }

    async function keep(change: Partial<Picks>): Promise<void> {
      try {
        await languages[change.language ?? now.settings.language].load();
        const kept = await call("settings.update", change);
        const words = await translator(kept.language);
        now = { ...now, t: words, settings: kept, unsaved: undefined };
      } catch (error: unknown) {
        reportError(error);
        now = { ...now, unsaved: { change, error, retry: () => save(change) } };
      }
      queued -= 1;
      if (queued === 0) {
        now = { ...now, picked: now.settings };
      }
      show(now);
    }

    show(now);
  }

  async function open(): Promise<void> {
    show({ phase: "waiting" });
    let settings: Picks = { ...untilTheCoreAnswers, language: "en" };
    try {
      const kept = await call("settings.get", {});
      const t = await translator(kept.language);
      settings = kept;
      run(t, kept, await call("app.info", {}));
    } catch (error: unknown) {
      reportError(error);
      show({ phase: "failed", t: await translator(settings.language), settings, error, retry: () => void open() });
    }
  }

  darkSystem.addEventListener("change", paint);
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
