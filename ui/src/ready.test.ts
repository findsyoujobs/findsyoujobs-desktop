import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

type Sent = { cmd: string; payload: unknown };

const root = { tagName: "MAIN" } as HTMLElement;
const nextRoot = { tagName: "MAIN" } as HTMLElement;
const readyCall: Sent = { cmd: "dispatch", payload: { name: "app.ready", input: {} } };
let sent: Sent[] = [];

async function freshUi() {
  const { sendReady } = await import("./ready");
  const { CoreError } = await import("./api/client");
  return { sendReady, CoreError };
}

beforeEach(() => {
  sent = [];
  vi.resetModules();
  vi.stubGlobal("window", globalThis);
  mockIPC((cmd, payload) => {
    sent.push({ cmd, payload });
    return {};
  });
});

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("R1.17: loading the UI sends nothing, and a detach before any attach sends nothing", async () => {
  const { sendReady } = await freshUi();
  expect(sent).toEqual([]);
  sendReady(null);
  expect(sent).toEqual([]);
});

test("R1.17: the first attach of the root element sends app.ready once, with no wait for a paint, so a hidden window sends it too", async () => {
  const { sendReady } = await freshUi();
  sendReady(root);
  expect(sent).toEqual([readyCall]);
});

test("R1.17: strict mode's double mount, which attaches, detaches with null and attaches again, sends app.ready once", async () => {
  const { sendReady } = await freshUi();
  for (const attached of [root, null, root]) {
    sendReady(attached);
  }
  expect(sent).toEqual([readyCall]);
});

test("R1.17: an unmount and a new root element send nothing more", async () => {
  const { sendReady } = await freshUi();
  for (const attached of [root, null, nextRoot, null, root]) {
    sendReady(attached);
  }
  expect(sent).toEqual([readyCall]);
});

test("R1.17: a refused app.ready reaches reportError, which shows it in the console as an uncaught error", async () => {
  mockIPC(() => {
    throw { code: "action_panicked", detail: "app.ready panicked: the core broke" };
  });
  const reported = new Promise<unknown>((resolve) => {
    vi.stubGlobal("reportError", resolve);
  });
  const { sendReady, CoreError } = await freshUi();
  sendReady(root);
  const error = await reported;
  expect(error).toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ action: "app.ready", code: "action_panicked", detail: "app.ready panicked: the core broke" });
});
