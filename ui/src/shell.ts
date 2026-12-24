import { call } from "./api/client";
import type { Settings } from "./api/types";
import { languages, type Translate, translator } from "./i18n/i18n";

type Picks = Pick<Settings, "language" | "theme">;
type Waiting = { phase: "waiting" };
type Failed = { phase: "failed"; t: Translate; error: unknown; retry: () => void };
export type Unsaved = { change: Partial<Picks>; error: unknown; retry: () => void };
export type Ready = {
  phase: "ready";
  t: Translate;
  settings: Settings;
  picked: Settings;
  unsaved: Unsaved | undefined;
  save: (change: Partial<Picks>) => void;
};
export type Shell = Waiting | Failed | Ready;
export type ShellStore = { read: () => Shell; subscribe: (changed: () => void) => () => void };

const untilTheCoreAnswers: Picks = { language: "en", theme: "system" };

/** Asks the core for the settings, and keeps the page's language, direction and theme in step with them. */
export function startShell(): ShellStore {
  const darkSystem = matchMedia("(prefers-color-scheme: dark)");
  const watchers = new Set<() => void>();
  let shell: Shell;

  function paint(): void {
    const { language, theme } = shell.phase === "ready" ? shell.settings : untilTheCoreAnswers;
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

  function run(t: Translate, settings: Settings): void {
    let now: Ready = { phase: "ready", t, settings, picked: settings, unsaved: undefined, save };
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
    try {
      const settings = await call("settings.get", {});
      run(await translator(settings.language), settings);
    } catch (error: unknown) {
      reportError(error);
      show({ phase: "failed", t: await translator(untilTheCoreAnswers.language), error, retry: () => void open() });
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
