import { call, on } from "../api/client";
import type { RunEnd, RunKind, Runs, SendAction, Sends, Settled } from "../api/types";

/** How many lines a page of a list has. */
export const pageSize = 10;

/** The choice of the filter "Kind" that lets a run through. */
export const groupOf = {
  scan: "discover",
  score: "discover",
  titles: "discover",
  tailor: "applications",
  apply: "applications",
  people_sign_in: "referrals",
  people_check: "referrals",
  people_find: "referrals",
  people_send: "referrals",
  people_read: "referrals",
  referral_pitch: "referrals",
  referral_reply: "referrals",
  mail_check: "mailbox",
  mail: "mailbox",
  chat: "casey",
  llm_test: "models",
} as const satisfies Readonly<Record<RunKind, string>>;

/** The choice of the filter "How it ended" that lets a run through. */
const endOf = {
  working: "working",
  done: "done",
  needs_you: "unfinished",
  not_confirmed: "unfinished",
  tested: "unfinished",
  stopped: "unfinished",
  interrupted: "unfinished",
  failed: "unfinished",
} as const satisfies Readonly<Record<RunEnd, string>>;

export type Group = (typeof groupOf)[RunKind];
export type End = (typeof endOf)[RunEnd];

/** What a choice of a filter lets through, or null for everything. */
function chosen<Name extends string, Choice>(choiceOf: Readonly<Record<Name, Choice>>, choice: Choice | null): Name[] | null {
  return choice && (Object.keys(choiceOf) as Name[]).filter((name) => choiceOf[name] === choice);
}

export type RunsFilter = { kind: Group | null; ended: End | null };
export type SendsFilter = { action: SendAction | null; settled: Settled | null };
export type ListState<Filter, Page> = {
  filter: Filter;
  isFiltered: boolean;
  /** How many lines come before the ones on the screen. */
  offset: number;
  /** The last page that the core gave, which stays while the next one loads. */
  page: Page | undefined;
  /** Why the core could not read the list the last time. */
  unread: { error: unknown } | undefined;
};
export type ListStore<Filter, Page> = {
  read: () => ListState<Filter, Page>;
  subscribe: (changed: () => void) => () => void;
  /** Reads the list again, as far as it is on the screen. */
  refresh: () => void;
  /** Shows the first page of what a filter lets through. */
  look: (filter: Partial<Filter>) => void;
  /** Lets everything through. */
  clear: () => void;
  older: () => void;
  newer: () => void;
};
export type ActivityStore = { runs: ListStore<RunsFilter, Runs>; sends: ListStore<SendsFilter, Sends> };

/** Keeps 1 list in step with the core while the screen shows it. */
function startList<Filter extends object, Page extends { total: number }>(everything: Filter, ask: (filter: Filter, offset: number) => Promise<Page>): ListStore<Filter, Page> {
  const watchers = new Set<() => void>();
  let state: ListState<Filter, Page> = { filter: everything, isFiltered: false, offset: 0, page: undefined, unread: undefined };
  let listening = false;
  let reloading = false;
  let stale = false;

  function show(change: Partial<ListState<Filter, Page>>): void {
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
      const page = await ask(filter, offset);
      if (filter !== state.filter || offset !== state.offset) return;
      if (offset > 0 && offset >= page.total) {
        show({ offset: Math.max(0, Math.ceil(page.total / pageSize) - 1) * pageSize });
        stale = true;
        return;
      }
      show({ page, unread: undefined });
    } catch (error: unknown) {
      reportError(error);
      show({ unread: { error } });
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

  function look(change: Partial<Filter>): void {
    const filter = { ...state.filter, ...change };
    show({ filter, isFiltered: Object.values(filter).some((choice) => choice !== null), offset: 0 });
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
    look,
    clear: () => look(everything),
    older: () => turn(state.offset + pageSize),
    newer: () => turn(Math.max(0, state.offset - pageSize)),
  };
}

/** What ran, and what went out. */
export function startActivity(): ActivityStore {
  return {
    runs: startList({ kind: null, ended: null } as RunsFilter, ({ kind, ended }, offset) => call("runs.list", { kinds: chosen<RunKind, Group>(groupOf, kind), ended: chosen<RunEnd, End>(endOf, ended), offset, limit: pageSize })),
    sends: startList({ action: null, settled: null } as SendsFilter, (filter, offset) => call("sends.list", { ...filter, offset, limit: pageSize })),
  };
}
