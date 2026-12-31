/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createElement } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { afterEach, expect, test, vi } from "vitest";
import { startShell } from "./shell";
import { fakeCore, fakeDisplay } from "./tests/fakes";
import { useWide } from "./useWide";

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("a watcher that has stopped watching hears no later change", async () => {
  mockIPC(fakeCore().answer);
  fakeDisplay();
  const store = startShell(() => undefined);
  const stayed = vi.fn();
  const left = vi.fn();
  store.subscribe(stayed);
  store.subscribe(left)();
  await vi.waitFor(() => expect(store.read().phase).toBe("ready"));
  expect(stayed).toHaveBeenCalled();
  expect(left).not.toHaveBeenCalled();
});

test("a screen that leaves stops listening for the window's width", () => {
  const query = Object.assign(new EventTarget(), { matches: true });
  const added = vi.spyOn(query, "addEventListener");
  const removed = vi.spyOn(query, "removeEventListener");
  vi.stubGlobal("matchMedia", () => query);
  function Screen() {
    useWide();
    return null;
  }
  const root = createRoot(document.createElement("div"));
  flushSync(() => root.render(createElement(Screen)));
  flushSync(() => {});
  root.unmount();
  expect(added.mock.calls.length).toBeGreaterThan(0);
  expect(removed.mock.calls).toEqual(added.mock.calls);
});
