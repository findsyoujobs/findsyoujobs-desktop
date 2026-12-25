/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent } from "@testing-library/dom";
import { afterEach, expect, test, vi } from "vitest";
import type { Provider } from "../api/types";
import { fakeCore } from "../tests/fakes";
import { startModels, subscriptionOf } from "./models";

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("a focus asks again only about the plans that are not signed in, and only while the list shows", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", { state: "signed_in" });
  mockIPC(core.answer, { shouldMockEvents: true });
  const models = startModels(() => undefined);
  const asked = () => core.sent.filter(({ name }) => name === "llm.subscriptions.check").map(({ input }) => input);
  const found = () => {
    const state = models.read();
    return state.phase === "kept" ? Object.keys(state.plans).map((provider) => subscriptionOf(state, provider as Provider)?.state) : [];
  };
  models.open();
  await vi.waitFor(() => expect(models.read().phase).toBe("kept"));
  expect(asked()).toEqual([]);

  const stop = models.watch();
  await vi.waitFor(() => expect(found()).toEqual(["signed_in", "missing", "missing", "missing"]));
  const all = ["claude", "codex", "agy", "grok"].map((provider) => ({ provider }));
  expect(asked()).toEqual(all);
  core.models.plans.set("grok", { state: "signed_in" });
  fireEvent.focus(window);
  await vi.waitFor(() => expect(found()).toEqual(["signed_in", "missing", "missing", "signed_in"]));
  expect(asked()).toEqual([...all, ...all.slice(1)]);

  stop();
  fireEvent.focus(window);
  expect(asked()).toHaveLength(7);
});
