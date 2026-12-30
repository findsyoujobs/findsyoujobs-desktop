import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  type Contract,
  type ErrorCode,
  type Event,
  type Fail,
  eventChannel,
  readErrorCode,
  readEvent,
  readFields,
  readOutput,
  readString,
} from "./types";

type Actions = Contract["actions"];

export type ActionName = keyof Actions;
export type Input<A extends ActionName> = Actions[A]["input"];
export type Output<A extends ActionName> = Actions[A]["output"];
export type EventType = Event["type"];
export type EventOf<T extends EventType> = Extract<Event, { type: T }>;

/** A failure the core reported. Screens show the translation of `error.<code>`. `detail` is for the log only. */
export class CoreError extends Error {
  readonly action: ActionName;
  readonly code: ErrorCode;
  readonly detail: string;

  constructor(action: ActionName, code: ErrorCode, detail: string) {
    super(`${action} failed with ${code}: ${detail}`);
    this.name = "CoreError";
    this.action = action;
    this.code = code;
    this.detail = detail;
  }
}

/** `answer` as JSON. An Error shows its name, message and cause, and a value inside itself shows as "[circular]". */
function shown(answer: unknown): string {
  const lineage = new WeakMap<object, ReadonlySet<object>>();
  const text = JSON.stringify(answer, function (this: object, _key: string, value: unknown): unknown {
    if (typeof value !== "object" || value === null) {
      return value;
    }
    const above = lineage.get(this);
    if (above?.has(value)) {
      return "[circular]";
    }
    const written = value instanceof Error ? { name: value.name, message: value.message, cause: value.cause } : value;
    lineage.set(written, new Set(above).add(value));
    return written;
  });
  return text ?? String(answer);
}

/** An answer from the core that breaks the contract in types.ts at `field`, where the contract wants `expected`. It is a bug, so it has no error code to show. */
export class MalformedAnswer extends Error {
  readonly from: string;
  readonly answer: unknown;
  readonly field: string;
  readonly expected: string;

  constructor(from: string, answer: unknown, field: string, expected: string) {
    const where = field === "" ? "the answer itself" : field;
    super(`${from} got an answer that breaks the contract in types.ts at ${where}, which wants ${expected}: ${shown(answer)}`);
    this.name = "MalformedAnswer";
    this.from = from;
    this.answer = answer;
    this.field = field;
    this.expected = expected;
  }
}

function malformed(from: string, answer: unknown): Fail {
  return (field, expected) => {
    throw new MalformedAnswer(from, answer, field, expected);
  };
}

function refusal(action: ActionName, answer: unknown): CoreError {
  const fail = malformed(action, answer);
  const fields = readFields(answer, "", fail, ["code", "detail"]);
  return new CoreError(action, readErrorCode(fields["code"], "code", fail), readString(fields["detail"], "detail", fail));
}

function isOfType<T extends EventType>(event: { type: string }, type: T): event is EventOf<T> {
  return event.type === type;
}

/** Runs the action `name` in the core through the 1 Tauri command, `dispatch`. */
export async function call<A extends ActionName>(name: A, input: Input<A>): Promise<Output<A>> {
  const answer = await invoke<unknown>("dispatch", { name, input }).catch((refused: unknown) => {
    throw refusal(name, refused);
  });
  return readOutput[name](answer, malformed(name, answer));
}

/** 1 picture of a live page. */
export type Frame = { page: number; jpeg: Blob };

/** Calls `handler` with each picture of the live page that `browser.show` named last. */
export async function frames(handler: (frame: Frame) => void): Promise<void> {
  const channel = new Channel<ArrayBuffer>((message) => {
    handler({ page: new DataView(message).getUint32(0), jpeg: new Blob([message.slice(4)], { type: "image/jpeg" }) });
  });
  await invoke("frames", { channel });
}

/** Calls `handler` with each core event of `type` until the returned function stops it. */
export async function on<T extends EventType>(type: T, handler: (event: EventOf<T>) => void): Promise<UnlistenFn> {
  return listen<unknown>(eventChannel, (message) => {
    const event = readEvent(message.payload, "", malformed(eventChannel, message.payload));
    if (isOfType(event, type)) {
      handler(event);
    }
  });
}
