import { call, on } from "../api/client";
import type { SendAction, Sends, Settled } from "../api/types";

/** How many lines a page of the list has. */
export const pageSize = 10;

export type Filter = { action: SendAction | null; settled: Settled | null };
export type ActivityState = {
  filter: Filter;
  /** How many lines come before the ones on the screen. */
  offset: number;
  /** The last page that the core gave. It stays while the next one loads, and goes if that one can't be read. */
  page: Sends | undefined;
  /** Why the core could not read the list the last time. */
  unread: { error: unknown } | undefined;
};
export type ActivityStore = {
  read: () => ActivityState;
  subscribe: (changed: () => void) => () => void;
  /** Reads the list again, as far as it is on the screen. */
  refresh: () => void;
  /** Shows the first page of what a filter lets through. */
  look: (filter: Partial<Filter>) => void;
  older: () => void;
  newer: () => void;
};

/** Keeps the list of what went out in step with the core while the screen shows it. */
export function startActivity(): ActivityStore {
  const watchers = new Set<() => void>();
  let state: ActivityState = { filter: { action: null, settled: null }, offset: 0, page: undefined, unread: undefined };
  let listening = false;
  let shown: Pick<ActivityState, "filter" | "offset"> | undefined;
  let reloading = false;
  let stale = false;

  function show(change: Partial<ActivityState>): void {
    state = { ...state, ...change };
    for (const changed of watchers) {
      changed();
    }
  }

  async function loadOnce(): Promise<void> {
    const { filter, offset } = state;
    try {
      if (!listening) {
        await Promise.all([
          on("people.changed", refresh),
          on("operation.changed", ({ progress }) => {
            if (progress === null) refresh();
          }),
        ]);
        listening = true;
      }
      const page = await call("sends.list", { ...filter, offset, limit: pageSize });
      if (filter !== state.filter || offset !== state.offset) return;
      if (page.sends.length === 0 && offset > 0) {
        show({ offset: Math.max(0, Math.ceil(page.total / pageSize) - 1) * pageSize });
        stale = true;
        return;
      }
      shown = { filter, offset };
      show({ page, unread: undefined });
    } catch (error: unknown) {
      reportError(error);
      const isShown = shown?.filter === filter && shown.offset === offset;
      show({ page: isShown ? state.page : undefined, unread: { error } });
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

  function refresh(): void {
    if (watchers.size > 0) void reload();
  }

  function turn(offset: number): void {
    show({ offset });
    void reload();
  }

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      if (watchers.size === 1) void reload();
      return () => watchers.delete(changed);
    },
    refresh,
    look(change) {
      show({ filter: { ...state.filter, ...change }, offset: 0 });
      void reload();
    },
    older: () => turn(state.offset + pageSize),
    newer: () => turn(Math.max(0, state.offset - pageSize)),
  };
}
