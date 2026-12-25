import { call, on } from "../api/client";
import type { Connect, KnownProvider, Provider, Providers, Route, SetRoute } from "../api/types";

type List = { phase: "loading" } | { phase: "listed"; models: string[] } | { phase: "unlisted"; error: unknown };
type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
type Form = { provider: Provider; saving: boolean; error: unknown };
export type Kept = {
  phase: "kept";
  providers: KnownProvider[];
  pricesChecked: string;
  routes: Route[];
  lists: Partial<Record<Provider, List | undefined>>;
  /** The provider whose key and address the user types. */
  form: Form | undefined;
  /** Why the last change did not happen. */
  failed: { error: unknown } | undefined;
};
/** Where Ollama answers, shown as an example. */
export const exampleAddress = "http://localhost:11434/v1";

export type ModelsState = Loading | Unopened | Kept;
export type ModelsStore = {
  read: () => ModelsState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  list: (provider: Provider) => void;
  edit: (provider: Provider | undefined) => void;
  connect: (input: Connect) => void;
  disconnect: (provider: Provider) => void;
  test: (provider: Provider) => void;
  route: (route: SetRoute) => void;
};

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
    const { routes } = await call("llm.routes.get", {});
    if (turn !== asked) return;
    const kept = { providers, pricesChecked: prices_checked, routes };
    show(state.phase === "kept" ? { ...state, ...kept } : { phase: "kept", ...kept, lists: {}, form: undefined, failed: undefined });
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
      await on("operation.changed", ({ id, kind, state: now }) => {
        if (kind === "llm_test" && now !== "queued" && now !== "running") void showTest(id).catch(refused);
      });
    } catch (error: unknown) {
      listening = false;
      throw error;
    }
  }

  async function open(): Promise<void> {
    if (state.phase === "unopened") show({ phase: "loading" });
    try {
      await listen();
      await relist();
    } catch (error: unknown) {
      reportError(error);
      show({ phase: "unopened", error });
      return;
    }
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

  async function connect(input: Connect): Promise<void> {
    const { provider } = input;
    changeForm(provider, { provider, saving: true, error: undefined });
    try {
      await refresh(() => call("llm.providers.connect", input));
    } catch (error: unknown) {
      reportError(error);
      changeForm(provider, { provider, saving: false, error });
      return;
    }
    changeForm(provider, undefined);
    changed();
    if (state.phase !== "kept") return;
    change({ lists: { ...state.lists, [provider]: undefined } });
    if (state.providers.some((known) => known.provider === provider && listsWithoutKey(known))) await list(provider);
  }

  async function test(provider: Provider): Promise<void> {
    const { id } = await call("llm.providers.test", { provider });
    await showTest(id);
  }

  async function route(next: SetRoute): Promise<void> {
    if (state.phase !== "kept") return;
    const before = state.routes;
    const { kind, provider = null, model = null } = next;
    change({ routes: before.map((old) => (old.kind === kind ? { kind, provider, model } : old)) });
    asked += 1;
    const turn = asked;
    try {
      const { routes } = await call("llm.routes.set", next);
      if (turn === asked) change({ routes });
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
    list: (provider) => void list(provider),
    edit: (provider) => change({ form: provider && { provider, saving: false, error: undefined } }),
    connect: (input) => void connect(input),
    disconnect: (provider) => void attempt(() => disconnect(provider)),
    test: (provider) => void attempt(() => test(provider)),
    route: (next) => void attempt(() => route(next)),
  };
}
