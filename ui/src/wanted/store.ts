import { call, on } from "../api/client";
import type { Prefs, PrefsPatch, WantedPlace } from "../api/types";
import type { Translate } from "../i18n/i18n";

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
export type Kept = {
  phase: "kept";
  /** What the user picked, which the core may still be saving. */
  prefs: Prefs;
  unsaved: { error: unknown; retry: () => void } | undefined;
  /** Why the app could not ask for titles, or could not read how the call went. */
  unasked: { error: unknown } | undefined;
};
export type WantedState = Loading | Unopened | Kept;
export type WantedStore = {
  read: () => WantedState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  save: (patch: PrefsPatch) => void;
  /** Waits for the changes the user made, and tells if the core kept them. */
  saved: () => Promise<boolean>;
  /** Asks the user's AI model again for titles that fit their resume, which costs 1 call. */
  suggest: () => void;
};

export async function findTitles(text: string): Promise<string[]> {
  return (await call("titles.suggest", { text })).titles;
}

export function placeName(t: Translate, { kind, label }: WantedPlace): string {
  return kind === "remote" ? t("discover.workplace.remote") : label;
}

/** The places the core knows by this text, and remote work by its name in the app's language. */
export async function findPlaces(t: Translate, text: string): Promise<WantedPlace[]> {
  const { places } = await call("places.suggest", { text });
  const remote: WantedPlace = { geonames_id: null, label: "Remote", kind: "remote" };
  const isRemote = placeName(t, remote).toLowerCase().startsWith(text.trim().toLowerCase());
  return isRemote && places.every(({ kind }) => kind !== "remote") ? [remote, ...places] : places;
}

/** Keeps what the user looks for in step with the core. It asks nothing before the first `open`. `renewed` hears that the core kept a change. */
export function startWanted(renewed: () => void): WantedStore {
  const watchers = new Set<() => void>();
  let state: WantedState = { phase: "loading" };
  let turns: Promise<void> = Promise.resolve();
  let queued = 0;
  let kept: Prefs | undefined;
  let listening = false;

  function show(next: WantedState): void {
    state = next;
    for (const changed of watchers) {
      changed();
    }
  }

  function change(next: Partial<Kept>): void {
    if (state.phase === "kept") show({ ...state, ...next });
  }

  /** Does `ask` after the earlier ones. The screen shows the core's answer once no newer one waits. */
  function inTurn(ask: () => Promise<Prefs>, failed: (error: unknown) => void): Promise<void> {
    queued += 1;
    turns = turns.then(async () => {
      try {
        kept = await ask();
      } catch (error: unknown) {
        reportError(error);
        failed(error);
      }
      queued -= 1;
      if (kept === undefined || queued > 0) return;
      if (state.phase === "kept") change({ prefs: kept });
      else show({ phase: "kept", prefs: kept, unsaved: undefined, unasked: undefined });
    });
    return turns;
  }

  const unasked = (error: unknown): void => change({ unasked: { error } });

  async function listen(): Promise<void> {
    if (listening) return;
    listening = true;
    try {
      await on("operation.changed", ({ kind }) => {
        if (kind === "titles") void inTurn(() => call("prefs.get", {}), unasked);
      });
    } catch (error: unknown) {
      listening = false;
      throw error;
    }
  }

  function open(): void {
    if (state.phase === "unopened") show({ phase: "loading" });
    void inTurn(
      async () => {
        await listen();
        return call("prefs.get", {});
      },
      (error) => {
        if (state.phase !== "kept") show({ phase: "unopened", error });
      },
    );
  }

  function save(patch: PrefsPatch): void {
    if (state.phase !== "kept") return;
    change({ prefs: { ...state.prefs, ...patch } });
    void inTurn(
      async () => {
        const saved = await call("prefs.save", patch);
        change({ unsaved: undefined });
        renewed();
        return saved;
      },
      (error) => change({ unsaved: { error, retry: () => save(patch) } }),
    );
  }

  function suggest(): void {
    change({ unasked: undefined });
    void inTurn(() => call("titles.from_resume", {}), unasked);
  }

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open,
    save,
    async saved() {
      await turns;
      return state.phase === "kept" && state.unsaved === undefined;
    },
    suggest,
  };
}
