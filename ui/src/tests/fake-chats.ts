import type { Input } from "../api/client";
import type { Chat, ChatCard, ChatMessage, Event } from "../api/types";

let last = 0;

/** A message of the user's, unless `more` says otherwise. */
export function message(text: string, more: Partial<ChatMessage> = {}): ChatMessage {
  last += 1;
  return { id: `message-${last}`, turn_id: null, role: "user", text, step: null, plan: null, change: null, error_code: null, created_at: Date.now(), ...more };
}

/** A read chat in which nothing runs. */
export function chat(id: string, card: Partial<ChatCard> = {}, messages: ChatMessage[] = []): Chat {
  return { card: { id, title: id, face: 0, mood: "happy", level: "autopilot", job: null, turn: null, is_unread: false, last_text: null, last_error: null, updated_at: Date.now(), ...card }, messages, waits_for: null };
}

/** The chats of a fake core. A message starts a turn that goes on until the test ends it. */
export function fakeChats() {
  let chats: Chat[] = [];

  function find(id: string): Chat {
    const found = chats.find(({ card }) => card.id === id);
    if (found === undefined) throw new Error(`the fake core has no chat ${id}`);
    return found;
  }

  function change(id: string, card: Partial<ChatCard>, messages: ChatMessage[] = []): ChatCard {
    const found = find(id);
    const changed = { ...found, card: { ...found.card, ...card }, messages: [...found.messages, ...messages] };
    chats = chats.map((one) => (one === found ? changed : one));
    return changed.card;
  }

  function create(): ChatCard {
    const empty = chats.find(({ messages }) => messages.length === 0) ?? chat(`chat-${chats.length + 1}`, { title: "", mood: "calm" });
    chats = [empty, ...chats.filter((one) => one !== empty)];
    return empty.card;
  }

  return {
    keep(...kept: Chat[]): void {
      chats = kept;
    },
    /** Ends the turn of a chat with what Casey says. */
    say(id: string, text: string, more: Partial<ChatMessage> = {}): { type: "chat.changed"; id: string } {
      change(id, { turn: null, is_unread: true, last_text: text }, [message(text, { role: "casey", ...more })]);
      return { type: "chat.changed", id };
    },
    /** Ends the turn of a chat with no word in it, as Stop does. The core then tells of the operation alone. */
    stop(id: string): Extract<Event, { type: "operation.changed" }> {
      const { turn } = find(id).card;
      if (turn === null) throw new Error(`nothing runs in the chat ${id}`);
      change(id, { turn: null, mood: "happy" });
      return { type: "operation.changed", id: turn.operation_id, kind: "chat", state: "cancelled", progress: null, progress_note: null, error_code: null };
    },
    run(name: string, input: unknown): unknown {
      switch (name) {
        case "chats.list":
          return { chats: chats.map(({ card }) => card), total: chats.length, unread: chats.filter(({ card }) => card.is_unread).length };
        case "chats.new":
          return create();
        case "chats.get":
          return find((input as Input<"chats.get">).id);
        case "chats.read":
          return change((input as Input<"chats.read">).id, { is_unread: false });
        case "chats.send": {
          const { id, text } = input as Input<"chats.send">;
          const { title, turn } = find(id).card;
          return change(id, { title: title === "" ? text : title, mood: "think", turn: turn ?? { operation_id: `turn-${id}`, state: "running" } }, [message(text)]);
        }
        default:
          return undefined;
      }
    },
  };
}
