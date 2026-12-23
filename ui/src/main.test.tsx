/** @vitest-environment happy-dom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

vi.mock("./index.css", () => ({}));

const reactActEnvironment = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };

let sent: { cmd: string; payload: unknown }[] = [];

beforeEach(() => {
  sent = [];
  mockIPC((cmd, payload) => {
    sent.push({ cmd, payload });
    return {};
  });
  reactActEnvironment.IS_REACT_ACT_ENVIRONMENT = true;
  vi.resetModules();
});

afterEach(() => {
  clearMocks();
});

test("main renders the app frame into the element with the id root and sends app.ready once", async () => {
  document.body.innerHTML = '<div id="root"></div>';
  await act(async () => {
    await import("./main");
  });
  expect(document.getElementById("root")?.innerHTML).toMatch(/^<main\b/);
  expect(sent).toEqual([{ cmd: "dispatch", payload: { name: "app.ready", input: {} } }]);
});

test("with no element with the id root, main fails and names the page", async () => {
  document.body.innerHTML = '<div id="app"></div>';
  await expect(import("./main")).rejects.toThrow("ui/index.html has no element with the id root");
  expect(document.getElementById("app")?.innerHTML).toBe("");
  expect(sent).toEqual([]);
});
