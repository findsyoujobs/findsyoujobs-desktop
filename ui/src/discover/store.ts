import { call, on } from "../api/client";
import type { CallPrice, FollowedBoard, FollowedSource, Job, JobList, JobQuery, JobRow, JobSort, JobTab, LastScan, Operation, Referrer, Scoring, Sources, Workplace } from "../api/types";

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
export type Shown = { phase: "shown"; view: View; list: JobList; scans: Scans; sources: FollowedSource[]; lastScan: LastScan | null; scoring: Scoring } & Pick<Sources, "scan_every" | "next_scan_at" | "job_boards" | "company_systems" | "missing">;
type Jobs = { phase: "loading" } | { phase: "unopened"; error: unknown } | Shown;
export type Detail = { id: string } & ({ phase: "loading" } | { phase: "unopened"; error: unknown } | { phase: "shown"; job: Job });
export type Act = "open" | "read" | "trash" | "restore" | "different" | "scan" | "apply" | "send" | "score" | "stop" | "rescore";
export type Failed = { act: Act; error: unknown };

/** A job board that the user turned on or off. */
export type BoardTurn = readonly [source: string, isEnabled: boolean];

/** `started` is the job whose application the user starts or started here, so its pane stays. While the list `isHeld`, the rows that the user sees keep their places, because scores arrive. `turns` are the job boards that the user turned and `jobs` does not show yet, in the order of the clicks. */
export type DiscoverState = { jobs: Jobs; view: View; detail: Detail | undefined; failed: Failed | undefined; started: string | undefined; hushed: boolean; isHeld: boolean; turns: readonly BoardTurn[] };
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
  /** Makes an application of a job. When it `sends`, the app fills and sends the form too, once the resume is written. */
  apply: (id: string, sends: boolean) => void;
  trash: (id: string) => void;
  /** Takes a job out of the trash, or brings 1 that was left out into the list. */
  restore: (id: string) => void;
  /** Gets the text that a scan left on the job's board. */
  readText: (id: string) => void;
  different: (id: string, other: string) => void;
  /** Keeps who refers the user for a job, or nobody. It fails when the core refuses them. */
  setReferrer: (id: string, referrer: Referrer | null) => Promise<void>;
  openPosting: (url: string) => void;
  scan: () => void;
  /** Follows a company by its name or a link, and scans when the user did not follow it yet. */
  follow: (company: string) => Promise<FollowedBoard>;
  unfollow: (url: string) => Promise<void>;
  /** Turns a job board of many companies on or off, once the core has the turns before it. */
  turnBoard: (source: string, isEnabled: boolean) => Promise<void>;
  /** Puts a title in the place of another in the job search, and scans. */
  swapTitle: (title: string, other: string) => void;
  score: () => void;
  /** Puts the rows that kept their places in order again. */
  sortAgain: () => void;
  stopScoring: () => void;
  rescore: (id: string, price: CallPrice) => void;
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

/** Tells if the older jobs wait in a fold. A tab with only older jobs shows them. */
export function folds({ older, counts }: JobList, { tab }: View): boolean {
  return older > 0 && older < counts[tab];
}

/** The jobs of the list that have a row, without those in the closed fold. */
export function inSight(list: JobList, view: View): JobRow[] {
  return view.older || !folds(list, view) ? list.jobs : list.jobs.filter((job) => !job.is_older);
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
    isHeld: false,
    turns: [],
  };
  let rows = page;
  let listening = false;
  let reloading: Promise<void> | undefined;
  let turning: Promise<unknown> = Promise.resolve();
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

  /** The list to ask for. Held rows come first, in the order that the user sees. */
  function wantedList(): JobQuery {
    const { jobs, view, isHeld } = state;
    const asked = query(view, rows);
    return isHeld && jobs.phase === "shown" ? { ...asked, shown: inSight(jobs.list, view).map(({ id }) => id) } : asked;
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
        call("jobs.list", wantedList()),
        call("operations.list", { kind: "scan", limit: 20 }),
        call("sources.list", {}),
        call("scoring.status", {}),
      ]);
      if (view !== state.view) return;
      show({ jobs: { phase: "shown", view, list, scans: scansOf(operations), ...boards, lastScan: last_scan, scoring }, isHeld: state.isHeld || scoring.run !== null });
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

  async function loadUntilFresh(): Promise<void> {
    while (stale) {
      stale = false;
      await loadOnce();
    }
    reloading = undefined;
  }

  /** Ends once the screen has what the core says now. */
  function reload(): Promise<void> {
    stale = true;
    reloading ??= loadUntilFresh();
    return reloading;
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

  async function apply(id: string): Promise<string> {
    try {
      const { card } = await call("jobs.apply", { id });
      tracked();
      return card.id;
    } catch (error: unknown) {
      show({ started: undefined });
      throw error;
    }
  }

  async function score(jobs: string[], price: CallPrice): Promise<void> {
    const { run } = await call("scoring.run", { jobs, price });
    if (run !== null) show({ isHeld: true });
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
      show({ jobs: { phase: "loading" }, view: { ...state.view }, isHeld: false });
      void reload();
    },
    hush: () => show({ hushed: true }),
    refresh() {
      arrives = true;
      show({ started: undefined, isHeld: false });
      void reload();
    },
    look(change) {
      arrives = true;
      rows = page;
      show({ view: { ...state.view, ...change }, isHeld: false });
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
    apply(id, sends) {
      show({ started: id });
      void act("apply", async () => {
        const application = await apply(id);
        if (sends) await act("send", () => call("apply.start", { id: application }));
      });
    },
    trash: (id) => void act("trash", () => call("jobs.trash", { id })),
    restore: (id) => void act("restore", () => call("jobs.restore", { id })),
    readText(id) {
      show({ failed: undefined });
      void readText(id);
    },
    different: (id, other) => void act("different", () => call("jobs.dismiss_duplicate", { id, other_id: other })),
    async setReferrer(id, referrer) {
      await call("jobs.set_referrer", { id, referrer });
      await reload();
    },
    openPosting: (url) => void act("open", () => call("app.open_external", { url })),
    scan: () => void scan(),
    async follow(company) {
      const board = await call("sources.follow", { company });
      if (!board.was_followed) await scan();
      return board;
    },
    async turnBoard(source, isEnabled) {
      const turn: BoardTurn = [source, isEnabled];
      show({ turns: [...state.turns, turn] });
      const before = turning;
      const work = async (): Promise<void> => {
        await before;
        try {
          await call("sources.set_enabled", { source, is_enabled: isEnabled });
          await reload();
        } finally {
          show({ turns: state.turns.filter((each) => each !== turn) });
        }
      };
      const done = work();
      turning = Promise.allSettled([done]);
      await done;
    },
    async unfollow(url) {
      await call("sources.unfollow", { url });
      await reload();
    },
    swapTitle: (title, other) => void act("scan", () => swapTitle(title, other)),
    score() {
      const { jobs } = state;
      if (jobs.phase !== "shown" || jobs.list.price === null) return;
      const { to_score, price } = jobs.list;
      void act("score", () => score(to_score, price));
    },
    sortAgain() {
      show({ isHeld: false });
      void reload();
    },
    stopScoring: () => void act("stop", () => call("scoring.stop", {})),
    rescore: (id, price) => void act("rescore", () => call("scoring.rescore", { id, price })),
  };
}
