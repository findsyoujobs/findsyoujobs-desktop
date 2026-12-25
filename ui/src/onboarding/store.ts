import { call } from "../api/client";
import type { Step } from "../api/types";
import type { ModelsStore } from "../settings/models";
import type { WantedStore } from "../wanted/store";

export const steps = ["language", "model", "resume", "wanted"] as const satisfies readonly Step[];
export type OpenStep = (typeof steps)[number];

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
/** The user is at `step`, and the window shows `view`: a step, the map of the steps, or the last screen. */
export type Going = { phase: "going"; step: Step; view: OpenStep | "map" | "set"; saving: boolean; error: unknown };
type Finished = { phase: "finished" };
export type OnboardingState = Loading | Unopened | Going | Finished;
export type OnboardingStore = {
  read: () => OnboardingState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  look: (view: OpenStep | "map") => void;
  complete: (step: OpenStep) => void;
  finish: () => void;
};

/** Keeps the step the user is at in step with the core, and loads what each step shows. */
export function startOnboarding(models: ModelsStore, wanted: WantedStore): OnboardingStore {
  const watchers = new Set<() => void>();
  let state: OnboardingState = { phase: "loading" };

  function show(next: OnboardingState): void {
    state = next;
    for (const changed of watchers) {
      changed();
    }
  }

  function change(next: Partial<Going>): void {
    if (state.phase === "going") show({ ...state, ...next });
  }

  function load(view: Going["view"]): void {
    if (view === "model") models.open();
    if (view === "wanted") wanted.open();
  }

  async function open(): Promise<void> {
    show({ phase: "loading" });
    try {
      const { step } = await call("onboarding.state", {});
      if (step === "done") {
        show({ phase: "finished" });
        return;
      }
      show({ phase: "going", step, view: step, saving: false, error: undefined });
      load(step);
    } catch (error: unknown) {
      reportError(error);
      show({ phase: "unopened", error });
    }
  }

  async function complete(done: OpenStep): Promise<void> {
    change({ saving: true, error: undefined });
    try {
      if (done === "wanted" && !(await wanted.saved())) {
        change({ saving: false });
        return;
      }
      const { step } = await call("onboarding.complete", { step: done });
      change({ step, view: step === "done" ? "set" : "map", saving: false });
    } catch (error: unknown) {
      reportError(error);
      change({ saving: false, error });
    }
  }

  void open();

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open: () => void open(),
    look(view) {
      change({ view, error: undefined });
      load(view);
    },
    complete: (step) => void complete(step),
    finish: () => show({ phase: "finished" }),
  };
}
