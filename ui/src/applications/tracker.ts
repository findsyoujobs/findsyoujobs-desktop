import { call, type Input, on } from "../api/client";
import type { Application, ApplicationCard, Applications, ApplicationStage } from "../api/types";
import { startTailored, type TailoredStore } from "./resumes";
import { type SendingStore, startSending } from "./forms";

/** The stages, in the order the board shows them. */
export const stages: readonly ApplicationStage[] = ["queued", "seeking_referral", "applied", "interviewing", "offer", "rejected"];

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
/** `autopilot` is what autopilot did last, or null while it is off. */
type Listed = { phase: "listed"; cards: readonly ApplicationCard[]; autopilot: Applications["autopilot"] };
type Found = { phase: "found"; application: Application };
/** An action on the open application that failed, and what runs it again. */
export type Unsaved = { what: "stage" | "posting" | "form" | "link"; error: unknown; retry: () => void };
/** The application the user opened. `moving` is the stage it goes to while the core has not answered. */
export type Opened = { id: string; detail: Loading | Unopened | Found; moving?: ApplicationStage; unsaved?: Unsaved };
type Away = "remove" | "archive" | "restore";
/** The card the user last took off the board or tried to bring back. `error` says why it did not work. */
export type Moved = { card: ApplicationCard; act: Away; error?: unknown };
/** Notes the app has not saved. `error` says why their last save failed. */
export type Draft = { text: string; error: unknown };
/** The form that logs an application. `error` says why its last save failed. */
export type Logging = { saving: boolean; error: unknown };

export type ApplicationsState = {
  list: Loading | Unopened | Listed;
  hideRejected: boolean;
  showArchived: boolean;
  moved?: Moved | undefined;
  /** The row that did not settle, and why. */
  unsettled?: { id: string; error: unknown } | undefined;
  drafts: ReadonlyMap<string, Draft>;
  opened?: Opened;
  logging?: Logging;
};
export type ApplicationsStore = {
  read: () => ApplicationsState;
  subscribe: (changed: () => void) => () => void;
  load: () => void;
  hideRejected: (hide: boolean) => void;
  showArchived: (show: boolean) => void;
  /** Takes a card off the board, or brings it back. */
  put: (act: Away, card: ApplicationCard) => void;
  /** Marks the row of an application as settled, or takes the mark back. */
  settle: (id: string, is_settled: boolean) => void;
  /** Takes away the line that says what `put` did. */
  forget: () => void;
  open: (id: string) => void;
  close: () => void;
  move: (id: string, stage: ApplicationStage) => void;
  write: (id: string, notes: string) => void;
  /** Opens the posting of an application, its form, or a link an employer sent for it, in the user's browser. A form is the user's from then on. */
  openLink: (id: string, url: string, what: "posting" | "form" | "link") => void;
  /** Asks the core again, after a change made elsewhere. */
  refresh: () => void;
  startLogging: () => void;
  stopLogging: () => void;
  log: (input: Input<"applications.add_manual">) => void;
  /** The resume of 1 application, in front of the board. */
  tailored: TailoredStore;
  /** The employer's form of the application the user opened. */
  sending: SendingStore;
};

/** How many applications no employer has rejected and the user did not put away. */
export function inProgress(cards: readonly ApplicationCard[]): number {
  return cards.filter(({ stage, is_archived }) => stage !== "rejected" && !is_archived).length;
}

/** Asks the core for the applications, again each time a resume moves, Casey did something, or the app read new mail or a reply to a referral ask, and sends it 1 change at a time, so that the last answer holds every change before it. `putAway` hears that a job came back to Discover or left it. */
export function startApplications(putAway: () => void): ApplicationsStore {
  const watchers = new Set<() => void>();
  let state: ApplicationsState = { list: { phase: "loading" }, hideRejected: false, showArchived: false, drafts: new Map() };
  let turn = Promise.resolve();
  const tailored = startTailored(reload);
  const sending = startSending(reload);

  function show(next: Partial<ApplicationsState>): void {
    state = { ...state, ...next };
    for (const changed of watchers) {
      changed();
    }
  }

  function inTurn(work: () => Promise<void>): void {
    turn = turn.then(work);
  }

  function showOpened(id: string, next: Partial<Opened>): void {
    if (state.opened?.id === id) show({ opened: { ...state.opened, ...next } });
  }

  function putFirst(card: ApplicationCard): void {
    if (state.list.phase !== "listed") return;
    show({ list: { ...state.list, cards: [card, ...state.list.cards.filter(({ id }) => id !== card.id)] } });
  }

  function setDraft(id: string, draft: Draft | undefined): void {
    const drafts = new Map(state.drafts);
    if (draft === undefined) drafts.delete(id);
    else drafts.set(id, draft);
    show({ drafts });
  }

  async function load(): Promise<void> {
    try {
      const { applications, autopilot } = await call("applications.list", {});
      show({ list: { phase: "listed", cards: applications, autopilot } });
    } catch (error: unknown) {
      reportError(error);
      show({ list: { phase: "unopened", error } });
    }
  }

  async function open(id: string): Promise<void> {
    try {
      const application = await call("applications.get", { id });
      showOpened(id, { detail: { phase: "found", application } });
      if (application.card.origin === "discovered") sending.open(id);
      if (application.card.has_new_mail && state.opened?.id === id) await see(id);
    } catch (error: unknown) {
      reportError(error);
      showOpened(id, { detail: { phase: "unopened", error } });
    }
  }

  /** Takes the mail mark off a card, because the user has its mails in front of them. */
  async function see(id: string): Promise<void> {
    try {
      await call("mail.seen", { id });
    } catch (error: unknown) {
      reportError(error);
      return;
    }
    await load();
  }

  async function move(id: string, stage: ApplicationStage): Promise<void> {
    try {
      const application = await call("applications.move", { id, stage });
      putFirst(application.card);
      showOpened(id, { detail: { phase: "found", application }, moving: undefined });
    } catch (error: unknown) {
      reportError(error);
      showOpened(id, { moving: undefined, unsaved: { what: "stage", error, retry: () => startMove(id, stage) } });
    }
  }

  async function put(act: Away, card: ApplicationCard): Promise<void> {
    const { id } = card;
    try {
      if (act === "remove") await call("applications.remove", { id });
      else await call(act === "archive" ? "applications.archive" : "applications.restore", { id });
      show({ moved: act === "restore" ? undefined : { card, act } });
      if (act === "restore" && state.opened?.id === id) await open(id);
      await load();
      putAway();
    } catch (error: unknown) {
      reportError(error);
      show({ moved: { card, act, error } });
    }
  }

  async function settle(id: string, is_settled: boolean): Promise<void> {
    try {
      const application = await call("applications.set_settled", { id, is_settled });
      show({ unsettled: undefined });
      showOpened(id, { detail: { phase: "found", application } });
      await load();
    } catch (error: unknown) {
      reportError(error);
      show({ unsettled: { id, error } });
    }
  }

  function startMove(id: string, stage: ApplicationStage): void {
    showOpened(id, { moving: stage, unsaved: undefined });
    inTurn(() => move(id, stage));
  }

  async function saveDraft(id: string): Promise<void> {
    const text = state.drafts.get(id)?.text;
    if (text === undefined) return;
    try {
      const application = await call("applications.update", { id, notes: text });
      showOpened(id, { detail: { phase: "found", application } });
      if (state.drafts.get(id)?.text === text) setDraft(id, undefined);
    } catch (error: unknown) {
      reportError(error);
      setDraft(id, { text: state.drafts.get(id)?.text ?? text, error });
    }
  }

  async function openLink(id: string, url: string, what: "posting" | "form" | "link"): Promise<void> {
    try {
      if (what === "form") {
        await call("apply.take_over", { id });
        sending.open(id);
      }
      await call("app.open_external", { url });
      showOpened(id, { unsaved: undefined });
    } catch (error: unknown) {
      reportError(error);
      showOpened(id, { unsaved: { what, error, retry: () => void openLink(id, url, what) } });
    }
  }

  async function log(input: Input<"applications.add_manual">): Promise<void> {
    try {
      const { card } = await call("applications.add_manual", input);
      putFirst(card);
      show({ logging: undefined, hideRejected: state.hideRejected && card.stage !== "rejected" });
    } catch (error: unknown) {
      reportError(error);
      show({ logging: { saving: false, error } });
    }
  }

  function startLoad(): void {
    show({ list: { phase: "loading" } });
    inTurn(load);
  }

  function reload(): void {
    inTurn(load);
    const id = state.opened?.id;
    if (id !== undefined) inTurn(() => open(id));
  }

  startLoad();
  on("operation.changed", ({ id, kind, state: now, progress, progress_note }) => {
    if ((kind === "mail_check" || kind === "mail" || kind === "referral_reply") && now !== "queued" && now !== "running") reload();
    if (kind === "apply" && progress !== null) sending.moved(id, progress_note);
    if ((kind !== "tailor" && kind !== "apply") || progress !== null) return;
    reload();
    if (kind === "tailor") tailored.refresh();
  }).catch(reportError);
  on("chat.changed", reload).catch(reportError);
  on("applications.changed", reload).catch(reportError);

  return {
    tailored,
    sending,
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    load: startLoad,
    hideRejected: (hideRejected) => show({ hideRejected }),
    showArchived: (showArchived) => show({ showArchived }),
    put(act, card) {
      show({ moved: undefined, ...(act !== "restore" && { opened: undefined }) });
      inTurn(() => put(act, card));
    },
    settle: (id, is_settled) => inTurn(() => settle(id, is_settled)),
    forget: () => show({ moved: undefined }),
    open(id) {
      show({ opened: { id, detail: { phase: "loading" } } });
      inTurn(() => open(id));
    },
    close: () => show({ opened: undefined }),
    move: startMove,
    write(id, text) {
      setDraft(id, { text, error: undefined });
      inTurn(() => saveDraft(id));
    },
    openLink: (id, url, what) => void openLink(id, url, what),
    refresh: reload,
    startLogging: () => show({ logging: { saving: false, error: undefined } }),
    stopLogging: () => show({ logging: undefined }),
    log(input) {
      show({ logging: { saving: true, error: undefined } });
      inTurn(() => log(input));
    },
  };
}
