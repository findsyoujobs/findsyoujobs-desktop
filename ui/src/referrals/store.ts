import { call, type Input, on } from "../api/client";
import type { ErrorCode, OperationState, PeopleSettings, Referrals } from "../api/types";

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
type Listed = { phase: "listed"; list: Referrals };
export type Act = "read" | "check" | "connect" | "disconnect" | "resume" | "set" | "find" | "stop" | "never" | "apply" | "start" | "link";
/** A sign-in on the site's own page, and how it ended: with the candidate signed in, or with an error. */
export type SignIn = { operation: string; ended?: "signed_in" | ErrorCode };
export type ReferralsState = {
  people: Loading | Unopened | Listed;
  /** The last act that the core refused. */
  failed?: { act: Act; error: unknown } | undefined;
  /** The sign-in whose sheet stands open. */
  signIn?: SignIn | undefined;
};
export type ReferralsStore = {
  read: () => ReferralsState;
  subscribe: (changed: () => void) => () => void;
  refresh: () => void;
  /** Reads now who accepted and who replied. */
  readReplies: () => void;
  check: () => void;
  connect: () => void;
  /** Ends the sign-in that shows its page now, or closes the sheet of one that ended. */
  leaveSignIn: () => void;
  disconnect: () => void;
  /** Goes on after the candidate did the site's check. */
  resume: () => void;
  set: (settings: PeopleSettings) => void;
  find: (application: string) => void;
  /** Says which company on the site the employer of an application is, or that it is none of them. Tells if the core kept it. */
  resolve: (application: string, handle: string | null) => Promise<boolean>;
  stop: (ask: string) => void;
  neverAsk: (contact: string) => void;
  /** Sends an application now, without more waiting. */
  apply: (application: string) => void;
  /** Starts an application that waits for a referral. Tells if the core took it. */
  start: (job: string) => Promise<boolean>;
  openLink: (url: string) => void;
};

const kinds = /^(people|referral)_/;

/** Keeps the people, the asks and the account in step with the core. `moved` hears that an application moved, and `signing` that a sign-in opens its page. */
export function startReferrals(moved: () => void, signing: () => void): ReferralsStore {
  const watchers = new Set<() => void>();
  let state: ReferralsState = { people: { phase: "loading" } };
  let asked = 0;
  let over: Required<SignIn> | undefined;

  function show(next: Partial<ReferralsState>): void {
    state = { ...state, ...next };
    for (const watcher of watchers) {
      watcher();
    }
  }

  function signIn(operation: string | null): void {
    if (operation === null || operation === state.signIn?.operation) return;
    show({ signIn: operation === over?.operation ? over : { operation } });
    signing();
  }

  function signInEnds(operation: string, stands: OperationState, code: ErrorCode | null): void {
    if (stands === "cancelled") {
      if (operation === state.signIn?.operation) show({ signIn: undefined });
      return;
    }
    const ended = stands === "succeeded" ? "signed_in" : code;
    if (ended === null) return;
    over = { operation, ended };
    if (operation === state.signIn?.operation) show({ signIn: over });
  }

  async function load(): Promise<void> {
    asked += 1;
    const turn = asked;
    try {
      const list = await call("referrals.list", {});
      if (turn !== asked) return;
      show({ people: { phase: "listed", list } });
      signIn(list.account.signing_in);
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
  on("operation.changed", ({ id, kind, state: stands, progress, error_code }) => {
    if (kind === "people_sign_in") signInEnds(id, stands, error_code);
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
    connect: () => void act("connect", async () => signIn((await call("people.connect", {})).signing_in)),
    leaveSignIn() {
      const { signIn: sheet } = state;
      if (sheet?.ended === undefined && sheet !== undefined) run("connect", "operations.cancel", { id: sheet.operation });
      else show({ signIn: undefined });
    },
    disconnect: () => run("disconnect", "people.disconnect", {}),
    resume: () => run("resume", "people.resume", {}),
    set: (settings) => run("set", "people.set", settings),
    find: (id) => run("find", "referrals.discover", { id }),
    resolve: (id, handle) => act("set", () => call("referrals.resolve_company", { id, handle })),
    stop: (id) => run("stop", "asks.stop", { id }),
    neverAsk: (id) => run("never", "contacts.never_ask", { id }),
    apply: (id) => void onApplication("apply", () => call("apply.start", { id })),
    start: (job) => onApplication("start", () => call("referrals.start", { id: job })),
    openLink: (url) => run("link", "app.open_external", { url }),
  };
}
