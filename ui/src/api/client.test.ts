import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { call, CoreError, MalformedAnswer, on } from "./client";
import { type AppInfo, type Settings, errorCodes, eventChannel } from "./types";

const info: AppInfo = {
  version: "0.1.0",
  data_dir: "/data-dir-under-test",
  os: "macos",
  arch: "aarch64",
  build: "debug",
};

type Sent = { cmd: string; payload: unknown };

function fakeCore(answer: (sent: Sent) => unknown): Sent[] {
  const sent: Sent[] = [];
  mockIPC(
    (cmd, payload) => {
      sent.push({ cmd, payload });
      return answer({ cmd, payload });
    },
    { shouldMockEvents: true },
  );
  return sent;
}

function refuses(refusal: unknown): () => never {
  return () => {
    throw refusal;
  };
}

async function failure(promise: Promise<unknown>): Promise<unknown> {
  return promise.then(
    (value) => {
      throw new Error(`the call resolved to ${JSON.stringify(value)}`);
    },
    (error: unknown) => error,
  );
}

beforeEach(() => {
  vi.stubGlobal("window", globalThis);
});

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("R1.2: call sends 1 dispatch command with the name and the input, and returns the core's output", async () => {
  const sent = fakeCore(() => info);
  const answer: AppInfo = await call("app.info", {});
  expect(answer).toEqual(info);
  expect(sent).toEqual([{ cmd: "dispatch", payload: { name: "app.info", input: {} } }]);
});

test.each(errorCodes)("R1.5: the core's %s arrives as a CoreError with that code and its detail", async (code) => {
  fakeCore(refuses({ code, detail: "what went wrong" }));
  const error = await failure(call("app.ready", {}));
  expect(error).toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ action: "app.ready", code, detail: "what went wrong" });
});

const codes = `one of ${errorCodes.map((code) => `"${code}"`).join(", ")}`;

test.each([
  ["the ACL's refusal, which is text", "Command dispatch not allowed by ACL", "", "an object"],
  ["a code the core does not have", { code: "no_such_code", detail: "x" }, "code", codes],
  ["a code with no detail", { code: "unknown_action" }, "detail", "a string"],
  ["a detail that is not text", { code: "unknown_action", detail: 5 }, "detail", "a string"],
  ["a field the core never sends", { code: "unknown_action", detail: "x", hint: "y" }, "hint", "no such field"],
  ["null", null, "", "an object"],
  ["nothing", undefined, "", "an object"],
])("R1.5: a refusal that is %s fails loud as a MalformedAnswer that names the field, never as a coded error", async (_kind, refusal, field, expected) => {
  fakeCore(refuses(refusal));
  const error = await failure(call("app.info", {}));
  expect(error).toBeInstanceOf(MalformedAnswer);
  expect(error).not.toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ from: "app.info", answer: refusal, field, expected });
});

const circular: Record<string, unknown> = { code: "unknown_action" };
circular["self"] = circular;

test.each([
  ["an Error", new TypeError("window.__TAURI_INTERNALS__ is undefined"), '{"name":"TypeError","message":"window.__TAURI_INTERNALS__ is undefined"}'],
  [
    "an Error with a cause",
    new Error("the IPC failed", { cause: new RangeError("the port closed") }),
    '{"name":"Error","message":"the IPC failed","cause":{"name":"RangeError","message":"the port closed"}}',
  ],
  ["an Error inside an object", { error: new SyntaxError("bad JSON") }, '{"error":{"name":"SyntaxError","message":"bad JSON"}}'],
  ["text", "Command dispatch not allowed by ACL", '"Command dispatch not allowed by ACL"'],
  ["nothing", undefined, "undefined"],
  ["an object that holds itself", circular, '{"code":"unknown_action","self":"[circular]"}'],
])("R1.5: a refusal that is %s reaches the MalformedAnswer's message whole", async (_kind, refusal, shown) => {
  fakeCore(refuses(refusal));
  const error = await failure(call("app.info", {}));
  expect(error).toBeInstanceOf(MalformedAnswer);
  expect(error).toMatchObject({ from: "app.info", answer: refusal });
  const message = error instanceof Error ? error.message : "";
  expect(message.slice(-shown.length - 2)).toBe(`: ${shown}`);
});

test("R1.5: a call with no Tauri at all names the TypeError it got", async () => {
  const error = await failure(call("app.info", {}));
  expect(error).toBeInstanceOf(MalformedAnswer);
  expect(error).toHaveProperty("message", expect.stringMatching(/: \{"name":"TypeError","message":"[^"]+"\}$/));
});

test.each([
  ["null", null],
  ["nothing", undefined],
  ["text", "0.1.0"],
  ["a number", 5],
  ["a list", [info]],
])("R1.2: an output that is %s and not an object fails loud as a MalformedAnswer", async (_kind, output) => {
  fakeCore(() => output);
  const error = await failure(call("app.info", {}));
  expect(error).toBeInstanceOf(MalformedAnswer);
  expect(error).toMatchObject({ from: "app.info", answer: output, field: "", expected: "an object" });
});

test.each([
  ["only a version, as the review sent", { version: "0.1.0" }, "arch", "a string"],
  ["every field of the wrong type, as the review sent", { version: 1, data_dir: null, os: [], arch: {}, build: "nightly" }, "arch", "a string"],
  ["an os that is not text", { ...info, os: 5 }, "os", "a string"],
  ["no os", { version: info.version, data_dir: info.data_dir, arch: info.arch, build: info.build }, "os", "a string"],
  ["a data folder that is null", { ...info, data_dir: null }, "data_dir", "a string"],
  ["a version that is a number", { ...info, version: 1 }, "version", "a string"],
  ["a build the contract lacks", { ...info, build: "nightly" }, "build", 'one of "release", "debug"'],
  ["a field the contract lacks", { ...info, hint: "y" }, "hint", "no such field"],
])("R1.6: app.info answering with %s fails loud as a MalformedAnswer that names the action and the field", async (_kind, output, field, expected) => {
  fakeCore(() => output);
  const error = await failure(call("app.info", {}));
  expect(error).toBeInstanceOf(MalformedAnswer);
  expect(error).toMatchObject({ from: "app.info", answer: output, field, expected });
  expect(error).toHaveProperty("message", expect.stringContaining(`app.info got an answer that breaks the contract in types.ts at ${field}`));
});

test.each([
  ["a field the contract lacks", { mounted_at: 1_766_448_000_123 }, "mounted_at", "no such field"],
  ["null", null, "", "an object"],
  ["a list", [], "", "an object"],
])("R1.6: app.ready answering with %s fails loud as a MalformedAnswer", async (_kind, output, field, expected) => {
  fakeCore(() => output);
  const error = await failure(call("app.ready", {}));
  expect(error).toBeInstanceOf(MalformedAnswer);
  expect(error).toMatchObject({ from: "app.ready", field, expected });
});

test("R2.12: settings.update sends only the fields it names, null included, and returns the whole row", async () => {
  const row: Settings = { country: null, language: "ar", theme: "dark", operations_retention_days: null, log_retention_days: 30, scoring_cap: null, spend_limit_month_usd: 25, spend_limit_day_usd: null, extra_usage_allowed: false, autopilot_apply: true, stops_before_submit: false, human_in_the_loop: false };
  const sent = fakeCore(() => row);
  const answer: Settings = await call("settings.update", { operations_retention_days: null });
  expect(answer).toEqual(row);
  expect(await call("settings.get", {})).toEqual(row);
  expect(sent).toEqual([
    { cmd: "dispatch", payload: { name: "settings.update", input: { operations_retention_days: null } } },
    { cmd: "dispatch", payload: { name: "settings.get", input: {} } },
  ]);
});

test("R2.12: a window the setting does not offer fails tsc and arrives as the core's invalid_input", async () => {
  const detail = "log_retention_days must be one of [7,30,90,null], not 365";
  fakeCore(refuses({ code: "invalid_input", detail }));
  // @ts-expect-error -- step logs keep for 7, 30 or 90 days, or for good
  const error = await failure(call("settings.update", { log_retention_days: 365 }));
  expect(error).toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ action: "settings.update", code: "invalid_input", detail });
});

const picks = { country: "IN", language: "en", theme: "system", scoring_cap: 4, spend_limit_month_usd: 25, spend_limit_day_usd: 3, extra_usage_allowed: false, autopilot_apply: true, stops_before_submit: false, human_in_the_loop: false };

test.each([
  ["a window nobody offers", { ...picks, operations_retention_days: 31, log_retention_days: 30 }, "operations_retention_days", "one of 30, 90, 365, null"],
  ["a window as text", { ...picks, operations_retention_days: 90, log_retention_days: "30" }, "log_retention_days", "one of 7, 30, 90, null"],
  ["no window", { ...picks, operations_retention_days: 90 }, "log_retention_days", "one of 7, 30, 90, null"],
  ["a field the contract lacks", { ...picks, operations_retention_days: 90, log_retention_days: 30, mood: "calm" }, "mood", "no such field"],
  ["a theme nobody offers", { ...picks, theme: "sepia", operations_retention_days: 90, log_retention_days: 30 }, "theme", 'one of "light", "system", "dark"'],
  ["a language nobody offers", { ...picks, language: "ko", operations_retention_days: 90, log_retention_days: 30 }, "language", 'one of "en", "de", "es", "fr", "hi", "it", "ja", "nl", "pl", "pt", "ru", "zh", "ar"'],
])("R2.12: settings.get and settings.update answering with %s fail loud as a MalformedAnswer that names the field", async (_kind, output, field, expected) => {
  fakeCore(() => output);
  for (const name of ["settings.get", "settings.update"] as const) {
    const error = await failure(call(name, {}));
    expect(error).toBeInstanceOf(MalformedAnswer);
    expect(error).toMatchObject({ from: name, answer: output, field, expected });
  }
});

test("R1.6: a name the core has no action for fails tsc, and the core's unknown_action arrives as a CoreError", async () => {
  fakeCore(refuses({ code: "unknown_action", detail: "app.nothing" }));
  // @ts-expect-error -- app.nothing is no action in types.ts
  const error = await failure(call("app.nothing", {}));
  expect(error).toMatchObject({ code: "unknown_action", detail: "app.nothing" });
});

test.each([
  [
    "a field app.info does not take",
    // @ts-expect-error -- app.info takes no fields
    () => call("app.info", { verbose: true }),
    { name: "app.info", input: { verbose: true } },
    "unknown field `verbose`, there are no fields",
  ],
  [
    "text as its input",
    // @ts-expect-error -- app.info's input is an object, not text
    () => call("app.info", "verbose"),
    { name: "app.info", input: "verbose" },
    "the input must be a JSON object, not a string",
  ],
  [
    "no input",
    // @ts-expect-error -- every call names its input, even an empty one
    () => call("app.info"),
    { name: "app.info" },
    "missing field `input`",
  ],
])("R1.6: a call with %s fails tsc, crosses as written and fails as a CoreError with the core's detail", async (_kind, wrong, payload, detail) => {
  const sent = fakeCore(refuses({ code: "invalid_input", detail }));
  const error = await failure(wrong());
  expect(sent).toEqual([{ cmd: "dispatch", payload }]);
  expect(error).toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ action: "app.info", code: "invalid_input", detail });
});

test("R1.6: an output is typed per action, so reading a field the action does not return fails tsc", async () => {
  fakeCore(() => info);
  const answer = await call("app.info", {});
  const os: string = answer.os;
  // @ts-expect-error -- app.info returns no detail
  expect(answer.detail).toBeUndefined();
  expect(os).toBe("macos");
});

test("R1.2: an event the core does not declare fails loud as a MalformedAnswer, and no handler hears it", async () => {
  fakeCore(() => null);
  const heard = vi.fn();
  const stop = await on("operation.changed", heard);
  for (const [payload, field, expected] of [
    [{ type: "test.happened" }, "type", 'one of "operation.changed", "browser.status_changed", "applications.changed", "browser.pages_changed", "chat.changed", "people.changed", "settings.changed"'],
    [{ kind: "test.happened" }, "type", 'one of "operation.changed", "browser.status_changed", "applications.changed", "browser.pages_changed", "chat.changed", "people.changed", "settings.changed"'],
    ["test.happened", "", "an object"],
    [null, "", "an object"],
  ]) {
    const error = await failure(emit(eventChannel, payload));
    expect(error).toBeInstanceOf(MalformedAnswer);
    expect(error).toMatchObject({ from: eventChannel, answer: payload, field, expected });
  }
  expect(heard).not.toHaveBeenCalled();
  await stop();
});

test("R1.5: a CoreError's name and message say which action failed, with what code and detail", async () => {
  fakeCore(refuses({ code: "invalid_input", detail: "what went wrong" }));
  const error = await failure(call("app.info", {}));
  expect(error).toMatchObject({ name: "CoreError", message: "app.info failed with invalid_input: what went wrong" });
});

test.each([
  ["the answer as a whole", null, "the answer itself, which wants an object: null"],
  ["1 field", { ...info, version: null }, `version, which wants a string: ${JSON.stringify({ ...info, version: null })}`],
])("R1.5: a MalformedAnswer's message says where %s breaks the contract", async (_where, output, rest) => {
  fakeCore(() => output);
  const error = await failure(call("app.info", {}));
  expect(error).toMatchObject({
    name: "MalformedAnswer",
    message: `app.info got an answer that breaks the contract in types.ts at ${rest}`,
  });
});

test("R1.5: an object that sits in 2 places, and not inside itself, is written in both", async () => {
  const twice = { at: 1 };
  fakeCore(refuses({ first: { inner: twice }, second: twice, list: [twice, twice] }));
  const error = await failure(call("app.info", {}));
  expect(error).toHaveProperty(
    "message",
    expect.stringContaining('{"first":{"inner":{"at":1}},"second":{"at":1},"list":[{"at":1},{"at":1}]}'),
  );
});

test("R2.16: operation.changed reaches its handler whole, until the handler stops", async () => {
  fakeCore(() => null);
  const heard = vi.fn();
  const stop = await on("operation.changed", heard);
  const event = { type: "operation.changed", id: "op-1", kind: "data_export", state: "running", progress: 0.5, progress_note: "2 of 4 tables", error_code: null };
  await emit(eventChannel, event);
  expect(heard).toHaveBeenCalledExactlyOnceWith(event);
  await stop();
  await emit(eventChannel, event);
  expect(heard).toHaveBeenCalledOnce();
});

test("R2.16: each action on operations answers whole, and a broken answer is a MalformedAnswer that names the field", async () => {
  const operation = {
    id: "op-1", kind: "data_export", state: "queued", requested_by: "user", job_id: null, application_id: null, contact_id: null,
    progress: null, progress_note: null, error_code: null, created_at: 1, started_at: null, finished_at: null, retried_as: null,
  };
  fakeCore(() => operation);
  for (const action of ["operations.get", "operations.cancel", "operations.retry"] as const) {
    expect(await call(action, { id: "op-1" })).toEqual(operation);
  }
  expect(await failure(call("operations.list", {}))).toMatchObject({ from: "operations.list", field: "id", expected: "no such field" });
  const page = { total: 1, operations: [operation] };
  fakeCore(() => page);
  expect(await call("operations.list", { states: ["queued"] })).toEqual(page);
  for (const action of ["operations.get", "operations.cancel", "operations.retry"] as const) {
    expect(await failure(call(action, { id: "op-1" }))).toMatchObject({ from: action, field: "total", expected: "no such field" });
  }
});

test("R1.2: a handler hears only the events of its own type", async () => {
  fakeCore(() => null);
  const heard = vi.fn();
  const stop = await on("browser.pages_changed", heard);
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "scan", state: "queued", progress: null, progress_note: null, error_code: null });
  expect(heard).not.toHaveBeenCalled();
  await emit(eventChannel, { type: "browser.pages_changed" });
  expect(heard).toHaveBeenCalledTimes(1);
  await stop();
});
