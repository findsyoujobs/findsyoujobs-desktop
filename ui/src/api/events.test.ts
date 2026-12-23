import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { on } from "./client";
import { eventChannel } from "./types";

vi.mock("./types", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./types")>()),
  readEvent: (value: unknown) => value,
}));

beforeEach(() => {
  vi.stubGlobal("window", globalThis);
  mockIPC(() => null, { shouldMockEvents: true });
});

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("R1.6: a handler hears each event of its type and no other, until it stops", async () => {
  const heard: unknown[] = [];
  const stop = await on("test.happened" as never, (event) => {
    heard.push(event);
  });
  await emit(eventChannel, { type: "test.other", at: 1 });
  await emit(eventChannel, { type: "test.happened", at: 2 });
  await stop();
  await emit(eventChannel, { type: "test.happened", at: 3 });
  expect(heard).toEqual([{ type: "test.happened", at: 2 }]);
});
