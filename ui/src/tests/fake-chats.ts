import type { Input } from "../api/client";
import type { Chat, ChatCard, ChatChange, ChatJob, ChatMessage, ChatStep, Event, PlanStep } from "../api/types";

let last = 0;

/** A message of the user's, unless `more` says otherwise. */
export function message(text: string, more: Partial<ChatMessage> = {}): ChatMessage {
  last += 1;
  return { id: `message-${last}`, turn_id: null, role: "user", text, step: null, plan: null, change: null, error_code: null, created_at: Date.now(), ...more };
}

/** 1 tool that Casey called in the turn `turn-1`, and what it said it does. */
export function step(tool: string, text: string, state: ChatStep["state"] = "done", more: Partial<ChatMessage> = {}): ChatMessage {
  return message(text, { role: "tool", turn_id: "turn-1", step: { tool, state, error_code: null }, ...more });
}

/** The plan of the turn `turn-1`. */
export function plan(...steps: Partial<PlanStep>[]): ChatMessage {
  return message("", { role: "casey", turn_id: "turn-1", plan: { steps: steps.map((one) => ({ text: "", tool: "documents.generate", work: null, sends: false, state: "todo", usd: null, ...one })) } });
}

/** What a tool changed, which the user can still put back. */
export function change(...fields: ChatChange["fields"]): Pick<ChatMessage, "change"> {
  return { change: { source: null, about: [], can_undo: true, fields } };
}

/** A read chat in which nothing runs. */
export function chat(id: string, card: Partial<ChatCard> = {}, messages: ChatMessage[] = []): Chat {
  return { card: { id, title: id, face: 0, mood: "happy", level: "autopilot", job: null, turn: null, is_unread: false, last_text: null, last_error: null, updated_at: Date.now(), ...card }, messages, waits_for: null };
}

/** The chats of a fake core, which knows the jobs in `jobs`. A message starts a turn that goes on until the test ends it. */
export function fakeChats() {
  let chats: Chat[] = [];
  let jobs: ChatJob[] = [];
  const page = 30;

  function find(id: string): Chat {
    const found = chats.find(({ card }) => card.id === id);
    if (found === undefined) throw new Error(`the fake core has no chat ${id}`);
    return found;
  }

  function update(id: string, card: Partial<ChatCard>, messages: ChatMessage[] = []): ChatCard {
    const found = find(id);
    const changed = { ...found, card: { ...found.card, ...card }, messages: [...found.messages, ...messages] };
    chats = chats.map((one) => (one === found ? changed : one));
    return changed.card;
  }

  /** The chat about the job, or an empty one. */
  function create(id: string | null): ChatCard {
    const about = id === null ? null : jobs.find((job) => job.id === id);
    if (about === undefined) throw new Error(`the fake core has no job ${id}`);
    const found = chats.find(({ card: { job }, messages }) => (about === null ? job === null && messages.length === 0 : job?.id === about.id));
    const opened = found ?? chat(`chat-${chats.length + 1}`, { title: "", mood: "calm", job: about });
    chats = [opened, ...chats.filter((one) => one !== opened)];
    return opened.card;
  }

  return {
    keep(...kept: Chat[]): void {
      chats = kept;
    },
    know(...known: ChatJob[]): void {
      jobs = known;
    },
    /** Ends the turn of a chat with what Casey says. */
    say(id: string, text: string, more: Partial<ChatMessage> = {}): { type: "chat.changed"; id: string } {
      update(id, { turn: null, is_unread: true, last_text: text }, [message(text, { role: "casey", ...more })]);
      return { type: "chat.changed", id };
    },
    /** Ends the turn of a chat as Stop does. The core then tells of the operation alone. */
    stop(id: string): Extract<Event, { type: "operation.changed" }> {
      const { turn } = find(id).card;
      if (turn === null) throw new Error(`nothing runs in the chat ${id}`);
      update(id, { turn: null, mood: "happy", last_text: null, last_error: "turn_stopped" }, [message("", { role: "casey", turn_id: turn.operation_id, error_code: "turn_stopped" })]);
      return { type: "operation.changed", id: turn.operation_id, kind: "chat", state: "cancelled", progress: null, progress_note: null, error_code: null };
    },
    run(name: string, input: unknown): unknown {
      switch (name) {
        case "chats.list": {
          const start = (input as Input<"chats.list">).offset ?? 0;
          return { chats: chats.slice(start, start + page).map(({ card }) => card), total: chats.length, unread: chats.filter(({ card }) => card.is_unread).length };
        }
        case "chats.new":
          return create((input as Input<"chats.new">).job_id ?? null);
        case "chats.rename": {
          const { id, title } = input as Input<"chats.rename">;
          return update(id, { title });
        }
        case "chats.delete": {
          const gone = find((input as Input<"chats.delete">).id);
          chats = chats.filter((one) => one !== gone);
          return {};
        }
        case "chats.get":
          return find((input as Input<"chats.get">).id);
        case "chats.read":
          return update((input as Input<"chats.read">).id, { is_unread: false });
        case "chats.set_level": {
          const { id, level } = input as Input<"chats.set_level">;
          return update(id, { level });
        }
        case "chats.undo": {
          const { id, message_id } = input as Input<"chats.undo">;
          const found = find(id);
          const messages = found.messages.map((one) => (one.id === message_id && one.change ? { ...one, change: { ...one.change, can_undo: false } } : one));
          chats = chats.map((one) => (one === found ? { ...found, messages } : one));
          return find(id);
        }
        case "chats.send": {
          const { id, text } = input as Input<"chats.send">;
          const { title, turn } = find(id).card;
          return update(id, { title: title === "" ? text : title, mood: "think", turn: turn ?? { operation_id: `turn-${id}`, state: "running" } }, [message(text)]);
        }
        case "nudges.next":
          return { nudge: null };
        default:
          return undefined;
      }
    },
  };
}
