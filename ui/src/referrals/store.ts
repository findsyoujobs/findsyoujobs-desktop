import { call, type Input, on } from "../api/client";
import type { PeopleSettings, Referrals } from "../api/types";

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
type Listed = { phase: "listed"; list: Referrals };
export type Act = "read" | "check" | "connect" | "disconnect" | "resume" | "set" | "find" | "stop" | "never" | "apply" | "start" | "link";
export type ReferralsState = {
  people: Loading | Unopened | Listed;
  /** The last act that the core refused. */
  failed?: { act: Act; error: unknown } | undefined;
};
export type ReferralsStore = {
  read: () => ReferralsState;
  subscribe: (changed: () => void) => () => void;
  refresh: () => void;
  /** Reads now who accepted and who replied. */
  readReplies: () => void;
  check: () => void;
  connect: () => void;
  /** Ends the sign-in that shows its page now. */
  cancelSignIn: (operation: string) => void;
  disconnect: () => void;
  /** Goes on after the candidate did the site's check. */
  resume: () => void;
  set: (settings: PeopleSettings) => void;
  find: (application: string) => void;
  stop: (ask: string) => void;
  neverAsk: (contact: string) => void;
  /** Sends an application now, without more waiting. */
  apply: (application: string) => void;
  /** Starts an application that waits for a referral. Tells if the core took it. */
  start: (job: string) => Promise<boolean>;
  openLink: (url: string) => void;
};

const kinds = /^(people|referral)_/;

/** Keeps the people, the asks and the account in step with the core. `moved` hears that an application moved. */
export function startReferrals(moved: () => void): ReferralsStore {
  const watchers = new Set<() => void>();
  let state: ReferralsState = { people: { phase: "loading" } };
  let asked = 0;

  function show(next: Partial<ReferralsState>): void {
    state = { ...state, ...next };
    for (const watcher of watchers) {
      watcher();
    }
  }

  async function load(): Promise<void> {
    asked += 1;
    const turn = asked;
    try {
      const list = await call("referrals.list", {});
      if (turn === asked) show({ people: { phase: "listed", list } });
    } catch (error: unknown) {
      reportError(error);
      if (turn === asked && state.people.phase !== "listed") show({ people: { phase: "unopened", error } });
    }
  }

  async function act(name: Act, work: () => Promise<unknown>): Promise<boolean> {
    show({ failed: undefined });
    try {
      await work();
    } catch (error: unknown) {
      reportError(error);
      show({ failed: { act: name, error } });
      return false;
    }
    await load();
    return true;
  }

  async function onApplication(name: Act, work: () => Promise<unknown>): Promise<boolean> {
    const isDone = await act(name, work);
    if (isDone) moved();
    return isDone;
  }

  function run<Name extends Parameters<typeof call>[0]>(name: Act, action: Name, input: Input<Name>): void {
    void act(name, () => call(action, input));
  }

  void load();
  on("people.changed", () => {
    void load();
    moved();
  }).catch(reportError);
  on("operation.changed", ({ kind, progress }) => {
    if (kinds.test(kind) && progress === null) void load();
  }).catch(reportError);

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    refresh: () => void load(),
    readReplies: () => run("read", "contacts.sync", {}),
    check: () => run("check", "people.check", {}),
    connect: () => run("connect", "people.connect", {}),
    cancelSignIn: (id) => run("connect", "operations.cancel", { id }),
    disconnect: () => run("disconnect", "people.disconnect", {}),
    resume: () => run("resume", "people.resume", {}),
    set: (settings) => run("set", "people.set", settings),
    find: (id) => run("find", "referrals.discover", { id }),
    stop: (id) => run("stop", "asks.stop", { id }),
    neverAsk: (id) => run("never", "contacts.never_ask", { id }),
    apply: (id) => void onApplication("apply", () => call("apply.start", { id })),
    start: (job) => onApplication("start", () => call("referrals.start", { id: job })),
    openLink: (url) => run("link", "app.open_external", { url }),
  };
}
