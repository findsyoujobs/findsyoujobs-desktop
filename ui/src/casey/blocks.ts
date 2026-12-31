import type { ChatMessage } from "../api/types";

/** What the user asked, and all that Casey did and said until they wrote again. */
export type Block = { asked: ChatMessage | undefined; done: ChatMessage[] };

export function blocksOf(messages: readonly ChatMessage[]): Block[] {
  const blocks: Block[] = [];
  for (const message of messages) {
    if (message.role === "user") blocks.push({ asked: message, done: [] });
    else if (blocks.length === 0) blocks.push({ asked: undefined, done: [message] });
    else blocks.at(-1)?.done.push(message);
  }
  return blocks;
}

/** Whether the user stopped the turn that wrote the message. */
export function wasStopped(messages: readonly ChatMessage[], { turn_id }: ChatMessage): boolean {
  return messages.some((message) => message.turn_id === turn_id && message.error_code === "turn_stopped");
}

/** When the user asked for what the turn does now. */
export function askedAt(messages: readonly ChatMessage[], turn: string): number | undefined {
  const first = messages.findIndex(({ turn_id }) => turn_id === turn);
  const before = first === -1 ? messages : messages.slice(0, first);
  return before.filter(({ role }) => role === "user").at(-1)?.created_at;
}
