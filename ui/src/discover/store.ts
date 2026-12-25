import { call, on } from "../api/client";
import type { FollowedSource, Job, JobList, JobQuery, JobTab, Operation, Workplace } from "../api/types";

const page = 100;

/** What the user looks at: a tab, a search, the filters and the order. */
export type View = {
  tab: JobTab;
  search: string;
  days: number | null;
  without: readonly Workplace[];
  onlyWithPay: boolean;
  oldestFirst: boolean;
};
export type Filters = Pick<View, "days" | "without" | "onlyWithPay">;
export const noFilters: Filters = { days: null, without: [], onlyWithPay: false };

/** The scan that waits or runs, the newest that ended by itself, and the newest that did its work. */
export type Scans = { going: Operation | undefined; ended: Operation | undefined; good: Operation | undefined };
export type Shown = { phase: "shown"; list: JobList; scans: Scans; sources: FollowedSource[] };
type Jobs = { phase: "loading" } | { phase: "unopened"; error: unknown } | Shown;
export type Detail = { id: string } & ({ phase: "loading" } | { phase: "unopened"; error: unknown } | { phase: "shown"; job: Job });
export type Act = "open" | "trash" | "restore" | "different" | "scan" | "unfollow";
export type Failed = { act: Act; error: unknown };

export type DiscoverState = { jobs: Jobs; view: View; older: boolean; detail: Detail | undefined; failed: Failed | undefined };
export type DiscoverStore = {
  read: () => DiscoverState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  refresh: () => void;
  look: (change: Partial<View>) => void;
  more: () => void;
  fold: () => void;
  select: (id: string) => void;
  trash: (id: string) => void;
  restore: (id: string) => void;
  different: (id: string, other: string) => void;
  openPosting: (url: string) => void;
  scan: () => void;
  follow: (url: string) => Promise<void>;
  unfollow: (url: string) => void;
};

function query({ tab, search, days, without, onlyWithPay, oldestFirst }: View, limit: number): JobQuery {
  return {
    tab,
    search,
    posted_within_days: days,
    without_workplaces: [...without],
    only_with_pay: onlyWithPay,
    oldest_first: oldestFirst,
    limit,
  };
}

function scansOf(operations: readonly Operation[]): Scans {
  return {
    going: operations.find(({ state }) => state === "running") ?? operations.find(({ state }) => state === "queued"),
    ended: operations.find(({ state }) => state === "succeeded" || state === "failed" || state === "interrupted"),
    good: operations.find(({ state }) => state === "succeeded"),
  };
}

/** Asks the core for the jobs the scans found, and asks again each time a scan moves or the window gets the focus. */
export function startDiscover(): DiscoverStore {
  const watchers = new Set<() => void>();
  let state: DiscoverState = {
    jobs: { phase: "loading" },
    view: { ...noFilters, days: 30, tab: "all", search: "", oldestFirst: false },
    older: false,
    detail: undefined,
    failed: undefined,
  };
  let rows = page;
  let listening = false;
  let reloading = false;
  let stale = false;

  function show(change: Partial<DiscoverState>): void {
    state = { ...state, ...change };
    for (const changed of watchers) {
      changed();
    }
  }

  async function loadOnce(): Promise<void> {
    const { view } = state;
    try {
      if (!listening) {
        await on("operation.changed", ({ kind }) => {
          if (kind === "scan") void reload();
        });
        listening = true;
      }
      const [list, { operations }, { sources }] = await Promise.all([
        call("jobs.list", query(view, rows)),
        call("operations.list", { kind: "scan", limit: 20 }),
        call("sources.list", {}),
      ]);
      if (view !== state.view) return;
      show({ jobs: { phase: "shown", list, scans: scansOf(operations), sources } });
      const id = state.detail?.id ?? list.jobs.find((job) => !job.is_older)?.id;
      if (id !== undefined) await detail(id);
    } catch (error: unknown) {
      reportError(error);
      show({ jobs: { phase: "unopened", error } });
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

  async function detail(id: string): Promise<void> {
    if (state.detail?.id !== id) show({ detail: { phase: "loading", id }, failed: undefined });
    try {
      const job = await call("jobs.get", { id });
      if (state.detail?.id === id) show({ detail: { phase: "shown", id, job } });
    } catch (error: unknown) {
      reportError(error);
      if (state.detail?.id === id) show({ detail: { phase: "unopened", id, error } });
    }
  }

  async function act(name: Act, work: () => Promise<unknown>): Promise<void> {
    show({ failed: undefined });
    try {
      await work();
      await reload();
    } catch (error: unknown) {
      reportError(error);
      show({ failed: { act: name, error } });
    }
  }

  const scan = (): Promise<void> => act("scan", () => call("scan.run", {}));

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
      show({ jobs: { phase: "loading" } });
      void reload();
    },
    refresh: () => void reload(),
    look(change) {
      rows = page;
      show({ view: { ...state.view, ...change } });
      void reload();
    },
    more() {
      const { jobs, view } = state;
      if (jobs.phase !== "shown" || jobs.list.jobs.length < rows || jobs.list.counts[view.tab] <= rows) return;
      rows += page;
      void reload();
    },
    fold: () => show({ older: !state.older }),
    select: (id) => void detail(id),
    trash: (id) => void act("trash", () => call("jobs.trash", { id })),
    restore: (id) => void act("restore", () => call("jobs.restore", { id })),
    different: (id, other) => void act("different", () => call("jobs.dismiss_duplicate", { id, other_id: other })),
    openPosting: (url) => void act("open", () => call("app.open_external", { url })),
    scan: () => void scan(),
    async follow(url) {
      await call("sources.follow", { url });
      await scan();
    },
    unfollow: (url) => void act("unfollow", () => call("sources.unfollow", { url })),
  };
}
