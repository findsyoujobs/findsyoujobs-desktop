/** @vitest-environment happy-dom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { type FakeCore, fakeCore } from "./tests/fakes";

vi.mock("./index.css", () => ({}));

let core: FakeCore;

beforeEach(() => {
  core = fakeCore();
  mockIPC(core.answer);
  vi.resetModules();
});

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("main renders the app into the element with the id root and sends app.ready once", async () => {
  document.body.innerHTML = '<div id="root"></div>';
  await import("./main");
  await vi.waitFor(() => expect(document.querySelector("#root h1")?.textContent).toBe("Discover"));
  const names = ["settings.get", "resume.get", "applications.list", "referrals.list", "chats.list", "jobs.list", "operations.list", "sources.list", "scoring.status", "usage.summary", "llm.holds.list", "llm.providers.list", "llm.routes.get", "onboarding.state", "countries.list", "app.info", "app.ready", "browser.pages", "scan.steps", "nudges.next", "nudges.next"];
  expect(core.sent.map(({ name }) => name).sort()).toEqual(names.sort());
});

test("with no element with the id root, main fails and names the page", async () => {
  document.body.innerHTML = '<div id="app"></div>';
  await expect(import("./main")).rejects.toThrow("ui/index.html has no element with the id root");
  expect(document.getElementById("app")?.innerHTML).toBe("");
  expect(core.sent).toEqual([]);
});
