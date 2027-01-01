/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createElement } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type SettingsPatch } from "./api/types";
import { languages } from "./i18n/i18n";
import { type Ready, startShell } from "./shell";
import { type FakeCore, fakeCore, fakeDisplay, hold } from "./tests/fakes";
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

async function ready(core: FakeCore, moved: () => void = () => undefined) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  const store = startShell(moved);
  await vi.waitFor(() => expect(store.read().phase).toBe("ready"));
  return { shell: () => store.read() as Ready, subscribe: store.subscribe };
}

async function changeElsewhere(core: FakeCore, input: SettingsPatch): Promise<void> {
  await core.answer("dispatch", { name: "settings.update", input });
  await emit(eventChannel, { type: "settings.changed" });
}

test("a pick made while the words of a new language load stays picked", async () => {
  const core = fakeCore();
  const { shell, subscribe } = await ready(core);
  const { load } = languages.de;
  let answer = (): void => undefined;
  const wait = new Promise<void>((resolve) => (answer = resolve));
  const loads = vi.spyOn(languages.de, "load").mockImplementationOnce(load).mockImplementationOnce(() => wait.then(load));
  const german = shell().save({ language: "de" });
  await vi.waitFor(() => expect(loads).toHaveBeenCalledTimes(2));
  const dark = shell().save({ theme: "dark" });
  const picked: string[] = [];
  subscribe(() => picked.push(shell().picked.theme));
  answer();
  expect(await Promise.all([german, dark])).toEqual([true, true]);
  expect(new Set(picked)).toEqual(new Set(["dark"]));
});

test("SRI-176: only a country changed outside the page tells the search that it moved", async () => {
  const core = fakeCore();
  const moved = vi.fn();
  const { shell } = await ready(core, moved);
  await changeElsewhere(core, { theme: "dark" });
  await vi.waitFor(() => expect(shell().settings.theme).toBe("dark"));
  expect(moved).not.toHaveBeenCalled();
  await changeElsewhere(core, { country: "DE" });
  await vi.waitFor(() => expect(shell().picked.country).toBe("DE"));
  expect(moved).toHaveBeenCalledOnce();
});

test("SRI-176: a change from outside waits for the user's own save, and both hold", async () => {
  const core = fakeCore();
  const { shell } = await ready(core);
  await core.answer("dispatch", { name: "settings.update", input: { language: "de" } });
  const release = hold(core, "settings.update");
  const saved = shell().save({ theme: "dark" });
  await emit(eventChannel, { type: "settings.changed" });
  expect(core.sent.at(-1)?.name).toBe("settings.update");
  expect(shell().picked.theme).toBe("dark");
  release();
  expect(await saved).toBe(true);
  await vi.waitFor(() => expect(core.sent.at(-1)?.name).toBe("settings.get"));
  await vi.waitFor(() => expect(shell().picked).toMatchObject({ theme: "dark", language: "de" }));
  expect(document.documentElement).toMatchObject({ lang: "de" });
});

test("SRI-176: a change from outside that does not read is reported, and the next one shows", async () => {
  const core = fakeCore();
  const { shell } = await ready(core);
  core.refusals.set("settings.get", { code: "store_failed", detail: "the disk is gone" });
  await changeElsewhere(core, { theme: "dark" });
  await vi.waitFor(() => expect(core.reported).toEqual([expect.objectContaining({ action: "settings.get", code: "store_failed" })]));
  expect(shell().settings.theme).toBe("system");
  core.refusals.delete("settings.get");
  await changeElsewhere(core, { language: "fr" });
  await vi.waitFor(() => expect(shell().settings).toMatchObject({ theme: "dark", language: "fr" }));
});

test("a change that did not save goes unsaid once the core holds it, and stays said while it holds another", async () => {
  const core = fakeCore();
  const { shell } = await ready(core);
  core.refusals.set("settings.update", { code: "store_failed", detail: "the disk is full" });
  expect(await shell().save({ theme: "dark" })).toBe(false);
  expect(shell().unsaved?.change).toEqual({ theme: "dark" });
  core.refusals.delete("settings.update");
  await changeElsewhere(core, { theme: "light" });
  await vi.waitFor(() => expect(shell().settings.theme).toBe("light"));
  expect(shell().unsaved?.change).toEqual({ theme: "dark" });
  await changeElsewhere(core, { theme: "dark" });
  await vi.waitFor(() => expect(shell().settings.theme).toBe("dark"));
  expect(shell().unsaved).toBeUndefined();
});

test("2 settings that did not save together stay said until the core holds both", async () => {
  const core = fakeCore();
  const { shell } = await ready(core);
  core.refusals.set("settings.update", { code: "store_failed", detail: "the disk is full" });
  expect(await shell().save({ language: "de", country: "DE" })).toBe(false);
  core.refusals.delete("settings.update");
  await changeElsewhere(core, { country: "DE" });
  await vi.waitFor(() => expect(shell().settings.country).toBe("DE"));
  expect(shell().unsaved?.change).toEqual({ language: "de", country: "DE" });
  await changeElsewhere(core, { language: "de" });
  await vi.waitFor(() => expect(shell().settings.language).toBe("de"));
  expect(shell().unsaved).toBeUndefined();
});

test("a change from outside while the app starts shows once it has started", async () => {
  const core = fakeCore();
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  const release = hold(core, "countries.list");
  const store = startShell(() => undefined);
  await vi.waitFor(() => expect(core.sent.at(-1)?.name).toBe("countries.list"));
  await changeElsewhere(core, { theme: "dark" });
  release();
  await vi.waitFor(() => expect(store.read()).toMatchObject({ phase: "ready", settings: { theme: "dark" } }));
  expect(document.documentElement.dataset["theme"]).toBe("dark");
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
