import { call, on } from "../api/client";
import type { Chat, ChatCard, Level, Nudge, Sees } from "../api/types";

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
type Listed = { phase: "listed"; chats: readonly ChatCard[]; total: number; unread: number };
type Found = { phase: "found"; chat: Chat };
export type Opened = { id: string; detail: Loading | Unopened | Found };

/** `drafts` are the messages the user typed and has not sent, by chat. `failed` is the last thing they asked for here, when it did not work. */
export type ChatsState = {
  list: Loading | Unopened | Listed;
  isOpen: boolean;
  opened: Opened | undefined;
  drafts: ReadonlyMap<string, string>;
  failed: { error: unknown } | undefined;
  nudge: Nudge | undefined;
};
export type ChatsStore = {
  read: () => ChatsState;
  subscribe: (changed: () => void) => () => void;
  /** Opens the window on the chat it last showed, or on the newest one. */
  open: () => void;
  close: () => void;
  /** Opens a new chat. An empty one is as good. */
  start: () => void;
  /** Opens the window on the chat about a job, or on a new one. */
  about: (job?: string) => void;
  /** Sends a message to the chat about a job, or to a new one, and opens the window on it. It answers whether the message went. */
  ask: (job: string | undefined, text: string, sees: Sees) => Promise<boolean>;
  /** Asks once more for the chat that did not open: the one about the job, or a new one. */
  again: () => void;
  /** Asks for the next page of older chats. */
  more: () => void;
  rename: (id: string, title: string) => void;
  /** Deletes a chat for good. The newest one takes its place on the screen. */
  remove: (id: string) => void;
  select: (id: string) => void;
  write: (id: string, text: string) => void;
  /** Sends what the user typed. `sees` is what the screen behind the window shows. */
  send: (id: string, sees: Sees) => void;
  stop: (operation: string) => void;
  setLevel: (id: string, level: Level) => void;
  /** Puts back what 1 step of Casey's changed. */
  undo: (id: string, message: string) => void;
  /** Takes the bubble as it comes on the screen, and null as it leaves. Only a bubble on the screen shows a nudge. */
  appear: (bubble: Element | null) => void;
  hideNudge: () => void;
};

const page = 30;

/** Keeps the chats in step with the core, which says each time that 1 changed or that a turn waits or ends, and marks the chat on the screen as read. */
export function startChats(): ChatsStore {
  const watchers = new Set<() => void>();
  let state: ChatsState = { list: { phase: "loading" }, isOpen: false, opened: undefined, drafts: new Map(), failed: undefined, nudge: undefined };
  let turn = Promise.resolve();
  let pages = 1;
  let wanted: string | undefined;
  let isOut = false;

  function show(next: Partial<ChatsState>): void {
    state = { ...state, ...next };
    for (const changed of watchers) {
      changed();
    }
  }

  function inTurn(work: () => Promise<void>): void {
    turn = turn.then(work);
  }

  function setDraft(id: string, text: string): void {
    show({ drafts: new Map(state.drafts).set(id, text) });
  }

  async function load(): Promise<void> {
    try {
      const [first, ...rest] = await Promise.all([call("chats.list", {}), ...Array.from({ length: pages - 1 }, (_, at) => call("chats.list", { offset: (at + 1) * page }))]);
      show({ list: { ...first, phase: "listed", chats: [first, ...rest].flatMap(({ chats }) => chats) } });
    } catch (error: unknown) {
      reportError(error);
      show({ list: { phase: "unopened", error } });
    }
  }

  async function loadOpened(): Promise<void> {
    const id = state.opened?.id;
    if (id === undefined) return;
    try {
      const chat = await call("chats.get", { id });
      if (state.opened?.id === id) show({ opened: { id, detail: { phase: "found", chat } } });
      if (state.isOpen && chat.card.is_unread) await call("chats.read", { id });
    } catch (error: unknown) {
      reportError(error);
      if (state.opened?.id === id) show({ opened: { id, detail: { phase: "unopened", error } } });
    }
  }

  async function act(work: () => Promise<unknown>): Promise<void> {
    try {
      await work();
      show({ failed: undefined });
    } catch (error: unknown) {
      reportError(error);
      show({ failed: { error } });
    }
  }

  async function remove(id: string): Promise<void> {
    await act(async () => {
      await call("chats.delete", { id });
      await load();
      await openNewest();
    });
  }

  function select(id: string): void {
    show({ opened: { id, detail: { phase: "loading" } }, failed: undefined });
    inTurn(loadOpened);
  }

  async function start(job?: string): Promise<void> {
    wanted = job;
    await act(async () => select((await call("chats.new", job === undefined ? {} : { job_id: job })).id));
  }

  /** Opens the newest chat, or the first one. */
  async function openNewest(): Promise<void> {
    if (state.list.phase === "unopened") await load();
    const newest = state.list.phase === "listed" ? state.list.chats[0] : undefined;
    if (newest === undefined) await start();
    else select(newest.id);
  }

  async function lookForNudge(): Promise<void> {
    if (!isOut) return;
    try {
      const { nudge } = await call("nudges.next", {});
      if (nudge !== null) show({ nudge });
    } catch (error: unknown) {
      reportError(error);
    }
  }

  inTurn(load);
  on("operation.changed", ({ kind, state: now }) => {
    const detail = state.opened?.detail;
    const waits = detail?.phase === "found" && detail.chat.messages.some(({ step }) => step?.state === "waiting");
    if (kind === "chat") inTurn(load);
    if (kind === "chat" || waits) inTurn(loadOpened);
    if (now === "succeeded" && (kind === "scan" || kind === "mail_check")) inTurn(lookForNudge);
  }).catch(reportError);
  on("chat.changed", ({ id }) => {
    inTurn(load);
    if (state.opened?.id === id) inTurn(loadOpened);
  }).catch(reportError);

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open() {
      show({ isOpen: true });
      inTurn(state.opened === undefined ? openNewest : loadOpened);
    },
    close: () => show({ isOpen: false }),
    start() {
      show({ opened: undefined, failed: undefined });
      inTurn(start);
    },
    about(job) {
      show({ isOpen: true, opened: undefined, failed: undefined });
      inTurn(() => start(job));
    },
    async ask(job, text, sees) {
      show({ isOpen: true, opened: undefined, failed: undefined });
      inTurn(async () => {
        await start(job);
        const id = state.opened?.id;
        if (id !== undefined) await act(() => call("chats.send", { id, text, sees }));
      });
      await turn;
      return state.failed === undefined;
    },
    again: () => inTurn(() => start(wanted)),
    more() {
      pages += 1;
      inTurn(load);
    },
    rename: (id, title) => inTurn(() => act(() => call("chats.rename", { id, title }))),
    remove: (id) => inTurn(() => remove(id)),
    select,
    write: setDraft,
    send(id, sees) {
      const text = state.drafts.get(id) ?? "";
      inTurn(() =>
        act(async () => {
          await call("chats.send", { id, text, sees });
          if (state.drafts.get(id) === text) setDraft(id, "");
        }),
      );
    },
    stop: (operation) => inTurn(() => act(() => call("operations.cancel", { id: operation }))),
    setLevel: (id, level) => inTurn(() => act(() => call("chats.set_level", { id, level }))),
    undo: (id, message) => inTurn(() => act(() => call("chats.undo", { id, message_id: message }))),
    appear(bubble) {
      isOut = bubble !== null;
      if (isOut) inTurn(lookForNudge);
    },
    hideNudge: () => show({ nudge: undefined }),
  };
}
