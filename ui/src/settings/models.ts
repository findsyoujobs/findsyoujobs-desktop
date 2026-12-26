import { call, CoreError, on } from "../api/client";
import type { Billing, Connect, ErrorCode, Kind, KnownProvider, Provider, Providers, Route, SetRoute, Subscription } from "../api/types";

type Plan = { phase: "known"; subscription: Subscription } | { phase: "failed"; error: unknown };
type List = { phase: "loading" } | { phase: "listed"; models: string[] } | { phase: "unlisted"; error: unknown };
type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
type Form = { provider: Provider; saving: boolean; error: unknown };
export type Kept = {
  phase: "kept";
  providers: KnownProvider[];
  pricesChecked: string;
  routes: Route[];
  /** The core keeps a resume that no model was asked to read. The next model that gets that work reads it. */
  resumeWaits: boolean;
  lists: Partial<Record<Provider, List | undefined>>;
  /** What the tool behind each plan said about its sign-in, once it answered. */
  plans: Partial<Record<Provider, Plan>>;
  /** The providers whose connection or test the user asked for, until the core has done it. */
  busy: readonly Provider[];
  /** The provider the user picked for all the work. */
  picked: Provider | undefined;
  /** The provider whose key and address the user types. */
  form: Form | undefined;
  /** Why the last change did not happen. */
  failed: { error: unknown } | undefined;
};
/** How a call ends once the sign-in of a plan changed. */
const signInErrors: readonly (ErrorCode | null)[] = ["auth_failed", "cli_missing", "cli_signed_out", "cli_pays_per_call", "cli_overridden", "cli_started_on_key"];
/** Where Ollama answers, shown as an example. */
export const exampleAddress = "http://localhost:11434/v1";

export type ModelsState = Loading | Unopened | Kept;
export type ModelsStore = {
  read: () => ModelsState;
  subscribe: (changed: () => void) => () => void;
  /** Loads the providers, the routes, and the models of each provider that lists them without its key. */
  open: () => void;
  /** Loads the providers and the routes, which say who pays for each kind of work. */
  load: () => void;
  list: (provider: Provider) => void;
  edit: (provider: Provider | undefined) => void;
  connect: (input: Connect) => void;
  disconnect: (provider: Provider) => void;
  test: (provider: Provider) => void;
  route: (route: SetRoute) => void;
  pick: (provider: Provider) => void;
  /** Connects the plan if it needs that, and gives the provider every kind of work. Tells if it went through. */
  use: (provider: Provider) => Promise<boolean>;
  check: (provider: Provider) => void;
  /** Asks who is signed in to each plan, now and each time the window gets the focus, until the call of what it returns. */
  watch: () => () => void;
};

/** Tells if a provider refused its key or sign-in, or billed a key in place of the plan. The user then gives a new key or signs in again. */
export function isRefused({ connection }: KnownProvider): boolean {
  return connection?.fault === "auth_failed" || connection?.fault === "cli_started_on_key";
}

/** Tells if calls can go through a connected provider, as far as its last result says. */
export function works({ connection }: KnownProvider): boolean {
  return connection?.fault === null;
}

/** Who the user pays for a call. A plan with a command runs that tool. */
export type Payer = Pick<KnownProvider, "billing" | "command">;
export type Reader = { model: string; payer: Payer };

/** The model that reads a resume and who pays for it, or null if none is connected. It is unknown until the providers open. */
export function readerOf(models: ModelsState): Reader | null | undefined {
  if (models.phase !== "kept") return undefined;
  const route = models.routes.find(({ kind }) => kind === "extract");
  const known = models.providers.find((each) => each.provider === route?.provider && works(each));
  return known && route?.model ? { model: route.model, payer: known } : null;
}

/** Who pays for a kind of work, or null if no model does it. It is unknown until the providers open. */
export function payerOf(models: ModelsState, kind: Kind): Payer | null | undefined {
  if (models.phase !== "kept") return undefined;
  const route = models.routes.find((each) => each.kind === kind);
  return models.providers.find(({ provider }) => provider === route?.provider) ?? null;
}

/** Tells if no provider does any work yet. The next one connected then gets every kind of it. */
export function isAllOff({ routes }: Kept): boolean {
  return routes.every(({ provider }) => provider === null);
}

export function subscriptionOf({ plans }: Kept, provider: Provider): Subscription | undefined {
  const plan = plans[provider];
  return plan?.phase === "known" ? plan.subscription : undefined;
}

/** The provider that all the work goes to once the user goes on: their own pick, the one that has work now, or the first plan the app found. */
export function pickOf(kept: Kept): KnownProvider | undefined {
  const { providers, routes, picked } = kept;
  const canWork = (known: KnownProvider): boolean => {
    const state = subscriptionOf(kept, known.provider)?.state;
    return state === undefined ? works(known) : state === "signed_in";
  };
  const usable = providers.filter(canWork);
  const named = [picked, ...routes.map((route) => route.provider)];
  return named.map((name) => usable.find(({ provider }) => provider === name)).find((known) => known !== undefined) ?? usable.find(({ command }) => command !== null);
}

/** Tells if the core lists the provider's models without its key. The rest wait for a test, because only a test and a model call may read the keychain. */
export function listsWithoutKey({ connection, default_base_url }: KnownProvider): boolean {
  return connection !== null && (!connection.has_key || connection.base_url === default_base_url);
}

/**
 * Keeps the AI providers and the model of each kind of work in step with the core. It asks nothing before
 * the first `open`. A change can end what a provider waits for, and `changed` says that one went through.
 */
export function startModels(changed: () => void): ModelsStore {
  const watchers = new Set<() => void>();
  let state: ModelsState = { phase: "loading" };
  const checking = new Set<Provider>();
  const stale = new Set<Provider>();
  let listening = false;
  let asked = 0;

  function show(next: ModelsState): void {
    state = next;
    for (const watcher of watchers) {
      watcher();
    }
  }

  function change(next: Partial<Kept>): void {
    if (state.phase === "kept") show({ ...state, ...next });
  }

  function refused(error: unknown): void {
    reportError(error);
    change({ failed: { error } });
  }

  /** Changes the form of `provider`, unless the user opened another one meanwhile. */
  function changeForm(provider: Provider, form: Form | undefined): void {
    if (state.phase === "kept" && state.form?.provider === provider) change({ form });
  }

  /** Shows the providers and the routes after `ask`, unless a later question was asked meanwhile. */
  async function refresh(ask: () => Promise<Providers>): Promise<void> {
    asked += 1;
    const turn = asked;
    const { providers, prices_checked } = await ask();
    const { routes, resume_waits } = await call("llm.routes.get", {});
    if (turn !== asked) return;
    const kept = { providers, pricesChecked: prices_checked, routes, resumeWaits: resume_waits };
    show(state.phase === "kept" ? { ...state, ...kept } : { phase: "kept", ...kept, lists: {}, plans: {}, busy: [], picked: undefined, form: undefined, failed: undefined });
  }

  const relist = (): Promise<void> => refresh(() => call("llm.providers.list", {}));

  /** Shows how a test stands. One that worked has just read the key, so the models that need it load now. */
  async function showTest(id: string): Promise<void> {
    await relist();
    if (state.phase !== "kept") return;
    const { lists } = state;
    const tested = state.providers.find(({ connection }) => connection?.last_test?.operation_id === id);
    if (tested?.connection?.last_test?.state === "succeeded" && lists[tested.provider] === undefined) await list(tested.provider);
  }

  async function listen(): Promise<void> {
    if (listening) return;
    listening = true;
    try {
      await on("operation.changed", ({ id, kind, state: now, error_code }) => {
        if (now === "queued" || now === "running") return;
        const lostSignIn = signInErrors.includes(error_code);
        const worksAgain = now === "succeeded" && state.phase === "kept" && state.providers.some(({ connection }) => connection !== null && connection.fault !== null);
        if (kind === "llm_test") void showTest(id).catch(refused);
        else if (lostSignIn || worksAgain) void relist().catch(refused);
        if (lostSignIn) look();
      });
    } catch (error: unknown) {
      listening = false;
      throw error;
    }
  }

  async function load(): Promise<void> {
    if (state.phase === "unopened") show({ phase: "loading" });
    try {
      await listen();
      await relist();
    } catch (error: unknown) {
      reportError(error);
      show({ phase: "unopened", error });
    }
  }

  async function open(): Promise<void> {
    await load();
    if (state.phase !== "kept") return;
    await Promise.all(state.providers.filter(listsWithoutKey).map(({ provider }) => list(provider)));
  }

  async function list(provider: Provider): Promise<void> {
    const put = (next: List): void => {
      if (state.phase === "kept") change({ lists: { ...state.lists, [provider]: next } });
    };
    put({ phase: "loading" });
    try {
      const { models } = await call("llm.models.list", { provider });
      put({ phase: "listed", models });
    } catch (error: unknown) {
      reportError(error);
      put({ phase: "unlisted", error });
    }
  }

  async function attempt(work: () => Promise<void>): Promise<void> {
    change({ failed: undefined });
    try {
      await work();
    } catch (error: unknown) {
      refused(error);
    }
  }

  /** Keeps `provider` busy until `work` ends, so its row answers a press at once and takes no second one. */
  async function busily(provider: Provider, work: () => Promise<void>): Promise<void> {
    if (state.phase === "kept") change({ busy: [...state.busy, provider] });
    try {
      await work();
    } finally {
      if (state.phase === "kept") change({ busy: state.busy.filter((each) => each !== provider) });
    }
  }

  /** Says why the core did not connect `provider`: in its form, or above the list if it has none open. A plan is asked again who is signed in, so its row stops saying "Ready". */
  async function notConnected(provider: Provider, error: unknown): Promise<void> {
    if (state.phase === "kept" && state.form?.provider === provider) {
      reportError(error);
      change({ form: { provider, saving: false, error } });
      return;
    }
    refused(error);
    const isPlan = state.phase === "kept" && state.providers.some((known) => known.provider === provider && known.command !== null);
    if (isPlan) await check(provider);
  }

  async function connect(input: Connect): Promise<void> {
    const { provider } = input;
    change({ failed: undefined });
    changeForm(provider, { provider, saving: true, error: undefined });
    try {
      await busily(provider, () => refresh(() => call("llm.providers.connect", input)));
    } catch (error: unknown) {
      await notConnected(provider, error);
      return;
    }
    changeForm(provider, undefined);
    changed();
    if (state.phase !== "kept") return;
    change({ picked: provider, lists: { ...state.lists, [provider]: undefined } });
    const known = state.providers.find((each) => each.provider === provider);
    const listing = known && listsWithoutKey(known) ? list(provider) : undefined;
    if (known?.command === null) await attempt(() => test(provider));
    await listing;
  }

  async function use(provider: Provider): Promise<boolean> {
    change({ failed: undefined });
    try {
      const known = state.phase === "kept" ? state.providers.find((each) => each.provider === provider) : undefined;
      if (known?.command && !works(known)) await refresh(() => call("llm.providers.connect", { provider }));
      if (state.phase === "kept" && state.routes.some((route) => route.provider !== provider || route.model === null)) {
        const model = provider === "local" ? (known?.connection?.last_test?.answer?.model ?? null) : null;
        const { routes, resume_waits } = await call("llm.routes.set_all", { provider, model });
        change({ routes, resumeWaits: resume_waits });
      }
    } catch (error: unknown) {
      await notConnected(provider, error);
      return false;
    }
    changed();
    return true;
  }

  /** Takes the message of a change away that failed because nobody was signed in to the plan. */
  function forgetSignIn(): void {
    if (state.phase !== "kept") return;
    const error = state.failed?.error;
    if (error instanceof CoreError && signInErrors.includes(error.code)) change({ failed: undefined });
  }

  /** Asks who is signed in to a plan. An answer that was on its way before this call can be old, so the tool is then asked again. */
  async function check(provider: Provider): Promise<void> {
    const put = (plan: Plan): void => {
      if (state.phase === "kept") change({ plans: { ...state.plans, [provider]: plan } });
      if (plan.phase === "known" && plan.subscription.state === "signed_in") forgetSignIn();
    };
    stale.add(provider);
    if (checking.has(provider)) return;
    checking.add(provider);
    while (stale.delete(provider)) {
      try {
        put({ phase: "known", subscription: await call("llm.subscriptions.check", { provider }) });
      } catch (error: unknown) {
        reportError(error);
        put({ phase: "failed", error });
      }
    }
    checking.delete(provider);
  }

  function look(): void {
    if (state.phase !== "kept") return;
    for (const { provider, command } of state.providers) {
      if (command !== null) void check(provider);
    }
  }

  async function test(provider: Provider): Promise<void> {
    await busily(provider, async () => {
      const { id } = await call("llm.providers.test", { provider });
      await showTest(id);
    });
  }

  async function route(next: SetRoute): Promise<void> {
    if (state.phase !== "kept") return;
    const before = state.routes;
    const { kind, provider = null, model = null } = next;
    change({ routes: before.map((old) => (old.kind === kind ? { kind, provider, model } : old)) });
    asked += 1;
    const turn = asked;
    try {
      const { routes, resume_waits } = await call("llm.routes.set", next);
      if (turn === asked) change({ routes, resumeWaits: resume_waits });
      changed();
    } catch (error: unknown) {
      if (turn === asked) change({ routes: before });
      throw error;
    }
  }

  async function disconnect(provider: Provider): Promise<void> {
    await refresh(() => call("llm.providers.disconnect", { provider }));
    changed();
  }

  return {
    read: () => state,
    subscribe(watcher) {
      watchers.add(watcher);
      return () => {
        watchers.delete(watcher);
      };
    },
    open: () => void open(),
    load: () => void load(),
    list: (provider) => void list(provider),
    edit: (provider) => change({ form: provider && { provider, saving: false, error: undefined } }),
    pick: (provider) => change({ picked: provider }),
    use,
    check(provider) {
      change({ failed: undefined });
      void check(provider);
    },
    watch() {
      look();
      window.addEventListener("focus", look);
      return () => window.removeEventListener("focus", look);
    },
    connect: (input) => void connect(input),
    disconnect: (provider) => void attempt(() => disconnect(provider)),
    test: (provider) => void attempt(() => test(provider)),
    route: (next) => void attempt(() => route(next)),
  };
}
