import { call, on } from "../api/client";
import type { Hold, Provider, UsageBy, UsageSummary } from "../api/types";

type Usage = { phase: "loading" } | { phase: "unread"; error: unknown } | { phase: "shown"; by: UsageBy; summary: UsageSummary };
export type UsageState = {
  /** The span of a column that the user picked. The summary follows it. */
  by: UsageBy;
  usage: Usage;
  /** What stops the app's model calls now. */
  holds: readonly Hold[];
  /** Why the app could not try a provider again. */
  failed: { provider: Provider; error: unknown } | undefined;
};
export type UsageStore = {
  read: () => UsageState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  refresh: () => void;
  group: (by: UsageBy) => void;
  /** Lets 1 waiting call try the provider now. */
  retry: (provider: Provider) => void;
};

/** Keeps the spend and the holds in step with the core. It asks again each time work moves or the window gets the focus. */
export function startUsage(): UsageStore {
  const watchers = new Set<() => void>();
  let state: UsageState = { by: "day", usage: { phase: "loading" }, holds: [], failed: undefined };
  let listening = false;
  let reloading = false;
  let stale = false;

  function show(change: Partial<UsageState>): void {
    state = { ...state, ...change };
    for (const changed of watchers) {
      changed();
    }
  }

  async function loadOnce(): Promise<void> {
    const { by } = state;
    try {
      if (!listening) {
        await on("operation.changed", ({ state: now, progress }) => {
          if (now !== "running" || progress === null) void reload();
        });
        listening = true;
      }
      const [summary, { holds }] = await Promise.all([call("usage.summary", { by }), call("llm.holds.list", {})]);
      show({ usage: { phase: "shown", by, summary }, holds });
    } catch (error: unknown) {
      reportError(error);
      show({ usage: { phase: "unread", error } });
    }
  }

  async function reload(): Promise<void> {
    stale = true;
    if (reloading) return;
    reloading = true;
    while (stale) {
      stale = false;
      await loadOnce();
    }
    reloading = false;
  }

  async function retry(provider: Provider): Promise<void> {
    show({ failed: undefined });
    try {
      const { holds } = await call("llm.holds.retry", { provider });
      show({ holds });
    } catch (error: unknown) {
      reportError(error);
      show({ failed: { provider, error } });
    }
  }

  window.addEventListener("focus", () => void reload());
  void reload();

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open() {
      show({ usage: { phase: "loading" } });
      void reload();
    },
    refresh: () => void reload(),
    group(by) {
      show({ by });
      void reload();
    },
    retry: (provider) => void retry(provider),
  };
}
