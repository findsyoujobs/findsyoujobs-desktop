import { call } from "../api/client";
import type { Provider, Onboarding as Reached, Step } from "../api/types";
import type { ApplicantStore } from "../applicant/store";
import type { DiscoverStore } from "../discover/store";
import type { ResumeStore } from "../resume/resume";
import type { MailboxStore } from "../settings/mail";
import type { ModelsStore } from "../settings/models";
import type { WantedStore } from "../wanted/store";
import type { ChromeStore } from "./chrome";

export const steps = ["language", "model", "resume", "wanted", "chrome", "mailbox", "people", "autopilot"] as const satisfies readonly Step[];
export type OpenStep = (typeof steps)[number];

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
/** The user is at `step`, and the card has `view` open: that step, or an earlier one the user changes. `site` is where the app asks for referrals, if this build knows one. `applies` is the answer that the last step shows, which no setting holds before the user ends that step. */
export type Going = { phase: "going"; step: OpenStep; view: OpenStep; site: string | null; applies: boolean; saving: boolean; error: unknown };
type Finished = { phase: "finished" };
export type OnboardingState = Loading | Unopened | Going | Finished;
export type OnboardingStore = {
  read: () => OnboardingState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  /** Opens `view` in the card, once the core has kept the resume the user leaves. */
  look: (view: OpenStep) => void;
  /** Picks whether the app applies to jobs by itself. */
  answer: (applies: boolean) => void;
  /** Ends `step`. In the step of the AI model, `provider` gets all the work first. */
  complete: (step: OpenStep, provider?: Provider) => void;
};

/** The steps of the setup. A build that knows no site for referrals has no step for one. */
export function stepsOf({ site }: Going): readonly OpenStep[] {
  return site === null ? steps.filter((step) => step !== "people") : steps;
}

/** The number of `step` on the card, which counts from 1. */
export function numberOf(step: OpenStep, going: Going): number {
  return stepsOf(going).indexOf(step) + 1;
}

/** Tells if the user is past `step` when they are at `at`. */
export function isPast(step: OpenStep, at: OpenStep): boolean {
  return steps.indexOf(step) < steps.indexOf(at);
}

/** Keeps the step the user is at in step with the core, and loads what the card shows. A Chrome the app found leaves nothing to do at its step, so the way from the job search leads past it. After the last one it loads who pays for each kind of work, which the app's screens say before a paid call. The last step starts the first scan, so Discover then opens on it. */
export function startOnboarding(models: ModelsStore, resume: ResumeStore, wanted: WantedStore, chrome: ChromeStore, mailbox: MailboxStore, applicant: ApplicantStore, discover: DiscoverStore): OnboardingStore {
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

  /** Loads `view` into the card, and closes the form of a provider. The rows of the AI model and of the job search name what the user picked, so both load for them too. The step of the mailbox names the address on the resume, which is among what the app knows of the applicant, and its row names the mailbox. */
  function load(view: OpenStep): void {
    if (state.phase !== "going") return;
    change({ view, saving: false, error: undefined });
    models.edit(undefined);
    if (view === "model" || (isPast("model", state.step) && models.read().phase === "loading")) models.open();
    if (view === "wanted" || (isPast("wanted", state.step) && wanted.read().phase === "loading")) wanted.open();
    if (view === "mailbox" || (isPast("mailbox", state.step) && mailbox.read().phase === "loading")) mailbox.open();
    if (view === "mailbox") applicant.open();
  }

  /** Opens the step the core says the user is at, or the app after the last one. */
  function goTo({ step, site }: Reached): void {
    if (step === "done") {
      models.load();
      show({ phase: "finished" });
      return;
    }
    const applies = state.phase !== "going" || state.applies;
    show({ phase: "going", step, view: step, site, applies, saving: false, error: undefined });
    load(step);
  }

  async function look(view: OpenStep): Promise<void> {
    if (state.phase !== "going") return;
    change({ saving: true, error: undefined });
    if (state.view !== "resume" || (await resume.keep())) load(view);
    else change({ saving: false });
  }

  async function open(): Promise<void> {
    show({ phase: "loading" });
    try {
      const reached = await call("onboarding.state", {});
      if (reached.step !== "done") chrome.open();
      goTo(reached);
    } catch (error: unknown) {
      reportError(error);
      show({ phase: "unopened", error });
    }
  }

  /** Saves what `step` still holds, and tells if the core kept it. */
  async function keep(step: OpenStep, provider: Provider | undefined): Promise<boolean> {
    if (provider !== undefined) return models.use(provider);
    if (step === "resume") return resume.keep();
    return step !== "wanted" || wanted.saved();
  }

  async function complete(step: OpenStep, provider: Provider | undefined): Promise<void> {
    change({ saving: true, error: undefined });
    try {
      if (!(await keep(step, provider))) {
        change({ saving: false });
        return;
      }
      let next = await call("onboarding.complete", { step });
      if (step === "wanted" && next.step === "chrome" && chrome.read().answer?.phase === "ready") {
        next = await call("onboarding.complete", { step: "chrome" });
      }
      if (next.step === "done") discover.open();
      goTo(next);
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
    look: (view) => void look(view),
    answer: (applies) => change({ applies }),
    complete: (step, provider) => void complete(step, provider),
  };
}
