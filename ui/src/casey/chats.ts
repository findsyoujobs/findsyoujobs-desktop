import { call, on } from "../api/client";
import type { Chat, ChatCard, Sees } from "../api/types";

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
type Listed = { phase: "listed"; chats: readonly ChatCard[]; unread: number };
type Found = { phase: "found"; chat: Chat };
export type Opened = { id: string; detail: Loading | Unopened | Found };

/** `drafts` are the messages the user typed and has not sent, by chat. `failed` is the last thing they asked for here, when it did not work. */
export type ChatsState = {
  list: Loading | Unopened | Listed;
  isOpen: boolean;
  opened: Opened | undefined;
  drafts: ReadonlyMap<string, string>;
  failed: { error: unknown } | undefined;
};
export type ChatsStore = {
  read: () => ChatsState;
  subscribe: (changed: () => void) => () => void;
  /** Opens the window on the chat it last showed, or on the newest one. */
  open: () => void;
  close: () => void;
  /** Opens a new chat. An empty one is as good. */
  start: () => void;
  select: (id: string) => void;
  write: (id: string, text: string) => void;
  /** Sends what the user typed. `sees` is what the screen behind the window shows. */
  send: (id: string, sees: Sees) => void;
  stop: (operation: string) => void;
};

/** Keeps the chats in step with the core, which says each time that 1 changed or that a turn waits or ends, and marks the chat on the screen as read. */
export function startChats(): ChatsStore {
  const watchers = new Set<() => void>();
  let state: ChatsState = { list: { phase: "loading" }, isOpen: false, opened: undefined, drafts: new Map(), failed: undefined };
  let turn = Promise.resolve();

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
      const { chats, unread } = await call("chats.list", {});
      show({ list: { phase: "listed", chats, unread } });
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

  function select(id: string): void {
    show({ opened: { id, detail: { phase: "loading" } }, failed: undefined });
    inTurn(loadOpened);
  }

  async function start(): Promise<void> {
    await act(async () => select((await call("chats.new", {})).id));
  }

  /** Opens the newest chat, or the first one. */
  async function openNewest(): Promise<void> {
    if (state.list.phase === "unopened") await load();
    const newest = state.list.phase === "listed" ? state.list.chats[0] : undefined;
    if (newest === undefined) await start();
    else select(newest.id);
  }

  inTurn(load);
  on("operation.changed", ({ kind }) => {
    if (kind !== "chat") return;
    inTurn(load);
    inTurn(loadOpened);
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
  };
}
