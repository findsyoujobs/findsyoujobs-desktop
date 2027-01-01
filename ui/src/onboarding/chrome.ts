import { call, on } from "../api/client";
import type { InstalledChrome } from "../api/types";

const download = "https://www.google.com/chrome/";

export type Answer = { phase: "ready"; chrome: InstalledChrome } | { phase: "old"; version: string; needs: string } | { phase: "missing" } | { phase: "failed"; error: unknown };
export type ChromeState = {
  /** What the core said last. */
  answer: Answer | undefined;
  isAsking: boolean;
  /** Why the download page did not open. */
  unopened: { error: unknown } | undefined;
};
export type ChromeStore = {
  read: () => ChromeState;
  subscribe: (changed: () => void) => () => void;
  /** Asks for the first time, and again whenever the core finds Chrome by itself. */
  open: () => void;
  ask: () => void;
  download: () => void;
};

/** Keeps what the app knows of Google Chrome in step with the core. It asks nothing before `open`. */
export function startChrome(): ChromeStore {
  const watchers = new Set<() => void>();
  let state: ChromeState = { answer: undefined, isAsking: false, unopened: undefined };
  let asked = 0;

  function change(next: Partial<ChromeState>): void {
    state = { ...state, ...next };
    for (const changed of watchers) {
      changed();
    }
  }

  async function answered(): Promise<Answer> {
    try {
      const { chrome } = await call("browser.status", {});
      if (chrome === null) return { phase: "missing" };
      const { version, needs } = chrome;
      return needs === null ? { phase: "ready", chrome } : { phase: "old", version, needs };
    } catch (error: unknown) {
      reportError(error);
      return { phase: "failed", error };
    }
  }

  /** Shows the core's answer, unless a later question was asked meanwhile. */
  async function ask(): Promise<void> {
    asked += 1;
    const turn = asked;
    change({ isAsking: true });
    const answer = await answered();
    if (turn === asked) change({ answer, isAsking: false });
  }

  async function openDownload(): Promise<void> {
    change({ unopened: undefined });
    try {
      await call("app.open_external", { url: download });
    } catch (error: unknown) {
      reportError(error);
      change({ unopened: { error } });
    }
  }

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open() {
      void on("browser.status_changed", () => void ask()).catch(reportError);
      void ask();
    },
    ask: () => void ask(),
    download: () => void openDownload(),
  };
}
