import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { sendReady } from "./ready";

beforeEach(() => {
  vi.stubGlobal("window", globalThis);
});

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("the app frame is 1 main landmark with no text", () => {
  const html = renderToStaticMarkup(<App />);
  expect(html).toMatch(/^<main\b[^>]*><\/main>$/);
});

test("R1.17: the main landmark sends app.ready when React attaches it", () => {
  expect(App().props).toMatchObject({ ref: sendReady });
});

test("R1.17: rendering the app frame sends nothing until React attaches it to a page", () => {
  const sent: string[] = [];
  mockIPC((cmd) => {
    sent.push(cmd);
  });
  renderToStaticMarkup(<App />);
  expect(sent).toEqual([]);
});
