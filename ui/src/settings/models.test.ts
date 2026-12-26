/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent } from "@testing-library/dom";
import { afterEach, expect, test, vi } from "vitest";
import { fakeCore } from "../tests/fakes";
import { startModels, subscriptionOf } from "./models";

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("a focus asks again about each plan, also one that is signed in or whose answer is on its way, and only while the list shows", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", { state: "signed_in" });
  mockIPC(core.answer, { shouldMockEvents: true });
  const models = startModels(() => undefined);
  const asked = () => core.sent.filter(({ name }) => name === "llm.subscriptions.check").map(({ input }) => input);
  const found = () => {
    const state = models.read();
    return state.phase === "kept" ? subscriptionOf(state, "claude")?.state : undefined;
  };
  const claude = { provider: "claude" };
  models.open();
  await vi.waitFor(() => expect(models.read().phase).toBe("kept"));
  expect(asked()).toEqual([]);

  const stop = models.watch();
  await vi.waitFor(() => expect(found()).toBe("signed_in"));
  expect(asked()).toEqual([claude]);
  core.models.plans.set("claude", { state: "signed_out" });
  fireEvent.focus(window);
  await vi.waitFor(() => expect(found()).toBe("signed_out"));
  expect(asked()).toEqual([claude, claude]);

  let answer = (): void => undefined;
  core.holds.set("llm.subscriptions.check", new Promise((done) => (answer = done)));
  fireEvent.focus(window);
  core.models.plans.set("claude", { state: "signed_in" });
  fireEvent.focus(window);
  fireEvent.focus(window);
  expect(asked()).toHaveLength(3);
  answer();
  await vi.waitFor(() => expect(asked()).toHaveLength(4));
  await vi.waitFor(() => expect(found()).toBe("signed_in"));

  stop();
  fireEvent.focus(window);
  expect(asked()).toHaveLength(4);
});
