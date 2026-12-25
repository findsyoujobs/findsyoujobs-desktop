import { call, type Input, on } from "../api/client";
import type { MailFolder, MailSignals, MailStatus } from "../api/types";

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
export type Folders = Loading | { phase: "listed"; folders: MailFolder[] } | { phase: "unlisted"; error: unknown };
export type Kept = {
  phase: "kept";
  status: MailStatus;
  kept: MailSignals;
  /** The form that connects a mailbox, while the user connects the same one again or a try runs or failed. */
  form: { saving: boolean; error: unknown } | undefined;
  /** The folders of the mailbox, once the user wants the app to read only 1. */
  folders: Folders | undefined;
  /** Why the last change did not happen. */
  failed: { error: unknown } | undefined;
};
/** The mail server of Gmail, shown as an example. */
export const exampleHost = "imap.gmail.com";

export type MailboxState = Loading | Unopened | Kept;
export type MailboxStore = {
  read: () => MailboxState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  enable: () => void;
  disable: () => void;
  connect: (input: Input<"mail.connect">) => void;
  reconnect: (open: boolean) => void;
  disconnect: () => void;
  checkNow: () => void;
  listFolders: () => void;
  set: (input: Input<"mail.settings.set">) => void;
  attach: (input: Input<"mail.attach">) => void;
  openLink: (url: string) => void;
};

/**
 * Keeps the mailbox settings and the mails the app kept in step with the core. It asks nothing before the
 * first `open`. `changed` says that a change here can show on an application too.
 */
export function startMailbox(changed: () => void): MailboxStore {
  const watchers = new Set<() => void>();
  let state: MailboxState = { phase: "loading" };
  let listening = false;
  let asked = 0;

  function show(next: MailboxState): void {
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

  /** Shows the mailbox after `ask`, unless a later question was asked meanwhile. */
  async function refresh(ask: () => Promise<MailStatus>): Promise<void> {
    asked += 1;
    const turn = asked;
    const status = await ask();
    const kept = await call("mail.signals", {});
    if (turn !== asked) return;
    if (state.phase === "kept") change({ status, kept });
    else show({ phase: "kept", status, kept, form: undefined, folders: undefined, failed: undefined });
  }

  const reread = (): Promise<void> => refresh(() => call("mail.status", {}));

  async function listen(): Promise<void> {
    if (listening) return;
    listening = true;
    try {
      await on("operation.changed", ({ kind }) => {
        if (kind === "mail_check" || kind === "mail") void reread().catch(refused);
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
      await reread();
    } catch (error: unknown) {
      reportError(error);
      show({ phase: "unopened", error });
      return;
    }
    await listPicked();
  }

  /** Loads the folders when the app reads only 1 of them, so that the user can pick another. */
  async function listPicked(): Promise<void> {
    if (state.phase !== "kept" || !state.status.is_on) return;
    const { mailbox } = state.status;
    if (typeof mailbox?.reads?.folder === "string" && mailbox.error_code !== "mail_refused") await listFolders();
  }

  async function listFolders(): Promise<void> {
    change({ folders: { phase: "loading" } });
    try {
      const { folders } = await call("mail.folders", {});
      change({ folders: { phase: "listed", folders } });
    } catch (error: unknown) {
      reportError(error);
      change({ folders: { phase: "unlisted", error } });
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

  async function connect(input: Input<"mail.connect">): Promise<void> {
    change({ form: { saving: true, error: undefined }, failed: undefined });
    try {
      await refresh(() => call("mail.connect", input));
    } catch (error: unknown) {
      reportError(error);
      change({ form: { saving: false, error } });
      return;
    }
    change({ form: undefined, folders: undefined });
    await listPicked();
  }

  async function disconnect(): Promise<void> {
    await refresh(() => call("mail.disconnect", {}));
    change({ form: undefined, folders: undefined });
    changed();
  }

  async function set(input: Input<"mail.settings.set">): Promise<void> {
    if (input.reads?.folder === null) change({ folders: undefined });
    await refresh(() => call("mail.settings.set", input));
  }

  async function attach(input: Input<"mail.attach">): Promise<void> {
    await call("mail.attach", input);
    await reread();
    changed();
  }

  async function openLink(url: string): Promise<void> {
    await call("app.open_external", { url });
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
    enable: () => void attempt(() => refresh(() => call("mail.enable", {}))),
    disable: () => void attempt(() => refresh(() => call("mail.disable", {}))),
    connect: (input) => void connect(input),
    reconnect: (isOpen) => change({ form: isOpen ? { saving: false, error: undefined } : undefined }),
    disconnect: () => void attempt(disconnect),
    checkNow: () => void attempt(() => refresh(() => call("mail.check_now", {}))),
    listFolders: () => void listFolders(),
    set: (input) => void attempt(() => set(input)),
    attach: (input) => void attempt(() => attach(input)),
    openLink: (url) => void attempt(() => openLink(url)),
  };
}
