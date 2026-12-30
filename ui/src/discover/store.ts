import { call, on } from "../api/client";
import type { FollowedBoard, FollowedSource, Job, JobList, JobQuery, JobSort, JobTab, LastScan, Operation, Scoring, Sources, Workplace } from "../api/types";

const page = 100;

/** What the user looks at: a tab, a search, the filters, the order, and whether the older jobs show. */
export type View = {
  tab: JobTab;
  search: string;
  days: number | null;
  without: readonly Workplace[];
  onlyWithPay: boolean;
  hideUnclear: boolean;
  minScore: number | null;
  sort: JobSort;
  reversed: boolean;
  older: boolean;
};
export type Filters = Pick<View, "days" | "without" | "onlyWithPay" | "hideUnclear" | "minScore">;
export const noFilters: Filters = { days: null, without: [], onlyWithPay: false, hideUnclear: false, minScore: null };

/** The scan that waits or runs, the newest that ended by itself, and the newest that did its work. */
export type Scans = { going: Operation | undefined; ended: Operation | undefined; good: Operation | undefined };
/** `view` is the one that the list is of. The user can already ask for another. */
export type Shown = { phase: "shown"; view: View; list: JobList; scans: Scans; sources: FollowedSource[]; lastScan: LastScan | null; scoring: Scoring } & Pick<Sources, "scan_every" | "next_scan_at">;
type Jobs = { phase: "loading" } | { phase: "unopened"; error: unknown } | Shown;
export type Detail = { id: string } & ({ phase: "loading" } | { phase: "unopened"; error: unknown } | { phase: "shown"; job: Job });
export type Act = "open" | "read" | "trash" | "restore" | "different" | "scan" | "apply" | "score" | "stop" | "rescore";
export type Failed = { act: Act; error: unknown };

/** `started` is the job whose application the user starts or started here, so its pane stays. */
export type DiscoverState = { jobs: Jobs; view: View; detail: Detail | undefined; failed: Failed | undefined; started: string | undefined; hushed: boolean };
export type DiscoverStore = {
  read: () => DiscoverState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  /** Closes Casey's line about the first scan. */
  hush: () => void;
  refresh: () => void;
  look: (change: Partial<View>) => void;
  more: () => void;
  select: (id: string) => void;
  apply: (id: string) => void;
  trash: (id: string) => void;
  /** Takes a job out of the trash, or brings 1 that was left out into the list. */
  restore: (id: string) => void;
  /** Gets the text that a scan left on the job's board. */
  readText: (id: string) => void;
  different: (id: string, other: string) => void;
  openPosting: (url: string) => void;
  scan: () => void;
  /** Follows a company by its name or a link, and scans when the user did not follow it yet. */
  follow: (company: string) => Promise<FollowedBoard>;
  unfollow: (url: string) => Promise<void>;
  /** Puts a title in the place of another in the job search, and scans. */
  swapTitle: (title: string, other: string) => void;
  score: () => void;
  stopScoring: () => void;
  rescore: (id: string) => void;
};

function query({ tab, search, days, without, onlyWithPay, hideUnclear, minScore, sort, reversed, older }: View, limit: number): JobQuery {
  return {
    tab,
    search,
    posted_within_days: days,
    without_workplaces: [...without],
    only_with_pay: onlyWithPay,
    hide_unclear_places: hideUnclear,
    min_score: minScore,
    sort,
    reversed,
    shows_older: older,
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

/** The scan that ended with nothing to show for it, when no other one waits or runs. */
export function brokenScan({ scans: { going, ended }, lastScan }: Shown): Scans["ended"] {
  if (going !== undefined || (ended?.state === "succeeded" && lastScan?.read_none !== true)) return undefined;
  return ended;
}

/** Tells if a job of this tab is under "Left out" now, because its page or a new job search says that it misses a part. */
export function leaves({ misses }: Job, tab: JobTab): boolean {
  return misses !== null && (tab === "all" || tab === "new");
}

/** Asks the core for the jobs the scans found, and asks again each time a scan or a score moves or the window gets the focus. `tracked` hears that a job became an application. */
export function startDiscover(tracked: () => void): DiscoverStore {
  const watchers = new Set<() => void>();
  let state: DiscoverState = {
    jobs: { phase: "loading" },
    view: { ...noFilters, tab: "all", search: "", sort: "best_match", reversed: false, older: false },
    detail: undefined,
    failed: undefined,
    started: undefined,
    hushed: false,
  };
  let rows = page;
  let listening = false;
  let reloading = false;
  let stale = false;
  let shown: View | undefined;
  /** Whether the user just came to this list, so an open job that is not in it leaves the pane. */
  let arrives = false;
  const reading = new Set<string>();

  function show(change: Partial<DiscoverState>): void {
    state = { ...state, ...change };
    for (const changed of watchers) {
      changed();
    }
  }

  async function loadOnce(): Promise<void> {
    const { view } = state;
    const hasArrived = arrives;
    arrives = false;
    try {
      if (!listening) {
        await on("operation.changed", ({ kind }) => {
          if (kind === "scan" || kind === "score") void reload();
        });
        listening = true;
      }
      const [list, { operations }, { last_scan, ...boards }, scoring] = await Promise.all([
        call("jobs.list", query(view, rows)),
        call("operations.list", { kind: "scan", limit: 20 }),
        call("sources.list", {}),
        call("scoring.status", {}),
      ]);
      if (view !== state.view) return;
      show({ jobs: { phase: "shown", view, list, scans: scansOf(operations), ...boards, lastScan: last_scan, scoring } });
      if (list.jobs.length === 0 && shown !== view) show({ detail: undefined });
      shown = view;
      const first = (list.jobs.find((job) => !job.is_older) ?? list.jobs[0])?.id;
      const id = state.detail?.id ?? first;
      if (id !== undefined) await detail(id);
      if (hasArrived && state.detail?.phase === "shown" && state.detail.id !== state.started && (state.detail.job.is_tracked || leaves(state.detail.job, view.tab))) {
        show({ detail: undefined });
        if (first !== undefined) await detail(first);
      }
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
      if (state.detail?.id !== id) return;
      show({ detail: { phase: "shown", id, job } });
      if (job.is_unread && state.failed?.act !== "read") void readText(id);
    } catch (error: unknown) {
      reportError(error);
      if (state.detail?.id === id) show({ detail: { phase: "unopened", id, error } });
    }
  }

  async function readText(id: string): Promise<void> {
    if (reading.has(id)) return;
    reading.add(id);
    try {
      await call("jobs.read", { id });
    } catch (error: unknown) {
      reportError(error);
      if (state.detail?.id === id) show({ failed: { act: "read", error } });
    }
    void reload();
    reading.delete(id);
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

  async function apply(id: string): Promise<void> {
    try {
      await call("jobs.apply", { id });
    } catch (error: unknown) {
      show({ started: undefined });
      throw error;
    }
    tracked();
  }

  async function swapTitle(title: string, other: string): Promise<void> {
    const { titles } = await call("prefs.get", {});
    await call("prefs.save", { titles: titles.map((each) => (each === title ? other : each)) });
    await call("scan.run", {});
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
      show({ jobs: { phase: "loading" }, view: { ...state.view } });
      void reload();
    },
    hush: () => show({ hushed: true }),
    refresh() {
      arrives = true;
      show({ started: undefined });
      void reload();
    },
    look(change) {
      arrives = true;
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
    select(id) {
      show({ started: undefined });
      void detail(id);
    },
    apply(id) {
      show({ started: id });
      void act("apply", () => apply(id));
    },
    trash: (id) => void act("trash", () => call("jobs.trash", { id })),
    restore: (id) => void act("restore", () => call("jobs.restore", { id })),
    readText(id) {
      show({ failed: undefined });
      void readText(id);
    },
    different: (id, other) => void act("different", () => call("jobs.dismiss_duplicate", { id, other_id: other })),
    openPosting: (url) => void act("open", () => call("app.open_external", { url })),
    scan: () => void scan(),
    async follow(company) {
      const board = await call("sources.follow", { company });
      if (!board.was_followed) await scan();
      return board;
    },
    async unfollow(url) {
      await call("sources.unfollow", { url });
      await reload();
    },
    swapTitle: (title, other) => void act("scan", () => swapTitle(title, other)),
    score() {
      const { jobs, view } = state;
      if (jobs.phase === "shown") void act("score", () => call("scoring.run", { jobs: query(view, rows), most: jobs.list.to_score }));
    },
    stopScoring: () => void act("stop", () => call("scoring.stop", {})),
    rescore: (id) => void act("rescore", () => call("scoring.rescore", { id })),
  };
}
