/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, expect, test, vi } from "vitest";
import type { Language } from "./api/types";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "./tests/fakes";

const panicked = { code: "action_panicked", detail: "settings.get panicked: the core broke" };

const languages: readonly [Language, "ltr" | "rtl", string, string][] = [
  ["en", "ltr", "Screens", "Settings"],
  ["de", "ltr", "Ansichten", "Einstellungen"],
  ["es", "ltr", "Pantallas", "Ajustes"],
  ["fr", "ltr", "Écrans", "Réglages"],
  ["hi", "ltr", "स्क्रीन", "सेटिंग"],
  ["it", "ltr", "Schermate", "Impostazioni"],
  ["ja", "ltr", "画面", "設定"],
  ["nl", "ltr", "Schermen", "Instellingen"],
  ["pl", "ltr", "Ekrany", "Ustawienia"],
  ["pt", "ltr", "Telas", "Configurações"],
  ["ru", "ltr", "Экраны", "Настройки"],
  ["zh", "ltr", "页面", "设置"],
  ["ar", "rtl", "الشاشات", "الإعدادات"],
];

async function launch(core: FakeCore = fakeCore(), display = fakeDisplay()) {
  mockIPC(core.answer);
  await openPage();
  return { core, display, user: userEvent.setup() };
}

function gate() {
  let open = (): void => undefined;
  const wait = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { wait, open };
}

function readies(core: FakeCore) {
  return core.sent.filter(({ name }) => name === "app.ready");
}

function shownTheme(): string | undefined {
  return document.documentElement.dataset["theme"];
}

async function violations(): Promise<string[]> {
  const { violations: found } = await axe.run(document, {
    runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] },
    rules: { "color-contrast": { enabled: false } },
  });
  return found.map(({ id, nodes }) => `${id}: ${nodes.map(({ html }) => html).join(" ")}`);
}

afterEach(() => {
  vi.doUnmock("./i18n/locales/ar.json");
  clearMocks();
  vi.unstubAllGlobals();
});

test("the first launch opens on the sidebar and an empty main area, in English, light on a light system", async () => {
  await launch();
  expect(await screen.findByRole("navigation", { name: "Screens" })).toBeTruthy();
  expect(screen.getByRole("main").childElementCount).toBe(0);
  expect(document.documentElement).toMatchObject({ lang: "en", dir: "ltr", dataset: { theme: "light" } });
});

test("the sidebar holds the wordmark and Settings, and no screen of a later step", async () => {
  await launch();
  const sidebar = within(await screen.findByRole("navigation", { name: "Screens" }));
  expect(sidebar.getByText("finds you jobs")).toBeTruthy();
  expect(sidebar.getAllByRole("button").map((button) => button.textContent)).toEqual(["Settings"]);
  expect(sidebar.getByRole("button", { name: "Settings", current: "page" }).title).toBe("Settings");
  expect(screen.queryByRole("searchbox")).toBeNull();
});

test("while the core has not answered, the window shows a busy screen with no words", async () => {
  const core = fakeCore();
  const { wait, open } = gate();
  core.holds.set("settings.get", wait);
  await launch(core);
  expect((await screen.findByRole("main")).getAttribute("aria-busy")).toBe("true");
  expect(document.body.textContent?.trim()).toBe("");
  open();
  expect(await screen.findByRole("navigation", { name: "Screens" })).toBeTruthy();
  expect(screen.getByRole("main").getAttribute("aria-busy")).toBeNull();
});

test("on a dark system the window is dark before the core has answered", async () => {
  const core = fakeCore();
  core.holds.set("settings.get", gate().wait);
  await launch(core, fakeDisplay({ dark: true }));
  await screen.findByRole("main");
  expect(shownTheme()).toBe("dark");
});

test("R1.17: the UI sends app.ready once, when its first screen stands, and not while it waits for the core", async () => {
  const core = fakeCore();
  const { wait, open } = gate();
  core.holds.set("settings.get", wait);
  await launch(core);
  await screen.findByRole("main");
  await vi.waitFor(() => expect(core.sent.map(({ name }) => name)).toEqual(["settings.get"]));
  expect(readies(core)).toEqual([]);
  open();
  await screen.findByRole("navigation", { name: "Screens" });
  expect(readies(core)).toEqual([{ name: "app.ready", input: {} }]);
});

test("when settings.get fails at launch, the window says so and Try again opens the app", async () => {
  const core = fakeCore();
  core.refusals.set("settings.get", panicked);
  const { user } = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "The app could not start" })).toBeTruthy();
  expect(alert.textContent).toContain("Something in the app broke.");
  expect(alert.textContent).toContain("action_panicked");
  expect(alert.textContent).not.toContain("the core broke");
  expect(core.reported).toEqual([expect.objectContaining({ action: "settings.get", code: "action_panicked" })]);
  expect(readies(core)).toHaveLength(1);

  core.refusals.clear();
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  expect(await screen.findByRole("navigation", { name: "Screens" })).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
  expect(readies(core)).toHaveLength(1);
});

test("a failure names its code from the left, in a line of its own under its sentence", async () => {
  const core = fakeCore();
  core.refusals.set("settings.get", panicked);
  await launch(core);
  const code = within(await screen.findByRole("alert")).getByText("action_panicked");
  expect(code.dir).toBe("ltr");
  expect(code.closest("p")?.textContent).toBe("action_panicked");
});

test("a launch whose language has no words left says so in English, with no code", async () => {
  vi.doMock("./i18n/locales/ar.json", () => {
    throw new Error("the file is gone");
  });
  const core = fakeCore({ settings: { language: "ar" } });
  await launch(core);
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "The app could not start" })).toBeTruthy();
  expect(alert.textContent).toContain("The app got an answer it did not expect.");
  expect(alert.querySelectorAll("p")).toHaveLength(1);
  expect(document.documentElement).toMatchObject({ lang: "en", dir: "ltr" });
  expect(core.reported).toHaveLength(1);
});

test("a core that names a language the app lacks stops the launch, and nothing falls back to English in its place", async () => {
  const core = fakeCore({ settings: { language: "ko" as "en" } });
  await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The app got an answer it did not expect.");
  expect(core.reported).toEqual([expect.objectContaining({ name: "MalformedAnswer", field: "language" })]);
});

test.each(languages)("a launch with %s kept opens %s, with the sidebar in its words", async (code, dir, screens, settings) => {
  await launch(fakeCore({ settings: { language: code } }));
  const sidebar = await screen.findByRole("navigation", { name: screens });
  expect(within(sidebar).getByRole("button", { name: settings }).textContent).toBe(settings);
  expect(document.documentElement).toMatchObject({ lang: code, dir });
});

test("a launch with Dark kept is dark on a light system, and stays dark when the system changes", async () => {
  const { display } = await launch(fakeCore({ settings: { theme: "dark" } }));
  await screen.findByRole("navigation", { name: "Screens" });
  expect(shownTheme()).toBe("dark");
  display.change({ dark: true });
  display.change({ dark: false });
  expect(shownTheme()).toBe("dark");
});

test("a launch with Light kept is light on a dark system", async () => {
  await launch(fakeCore({ settings: { theme: "light" } }), fakeDisplay({ dark: true }));
  await screen.findByRole("navigation", { name: "Screens" });
  expect(shownTheme()).toBe("light");
});

test("with System kept, the window follows the system's theme while the app runs", async () => {
  const { display } = await launch();
  await screen.findByRole("navigation", { name: "Screens" });
  expect(shownTheme()).toBe("light");
  display.change({ dark: true });
  expect(shownTheme()).toBe("dark");
  display.change({ dark: false });
  expect(shownTheme()).toBe("light");
});

test("in a window under 1180 px the sidebar drops its words, and Settings keeps its name and tooltip", async () => {
  const { display } = await launch(fakeCore(), fakeDisplay({ width: 1179 }));
  const settings = await screen.findByRole("button", { name: "Settings", current: "page" });
  expect(settings.textContent).toBe("");
  expect(settings.getAttribute("aria-label")).toBe("Settings");
  expect(settings.title).toBe("Settings");
  expect(screen.queryByText("finds you jobs")).toBeNull();

  display.change({ width: 1180 });
  expect(await screen.findByText("finds you jobs")).toBeTruthy();
  expect(settings.textContent).toBe("Settings");

  display.change({ width: 1024 });
  await vi.waitFor(() => expect(settings.textContent).toBe(""));
});

test("Tab reaches every control in reading order, and nothing else", async () => {
  const { user } = await launch();
  await screen.findByRole("navigation", { name: "Screens" });
  const focused = [];
  for (;;) {
    await user.tab();
    if (document.activeElement === document.body) {
      break;
    }
    focused.push(document.activeElement);
  }
  expect(focused).toEqual([screen.getByRole("button", { name: "Settings" })]);
});

test("a screen reader finds 1 named navigation and 1 main, with the open screen marked", async () => {
  await launch();
  const sidebar = await screen.findByRole("navigation", { name: "Screens" });
  expect(screen.getAllByRole("navigation")).toEqual([sidebar]);
  expect(screen.getAllByRole("main")).toHaveLength(1);
  expect(within(sidebar).getByRole("button", { name: "Settings", current: "page" })).toBeTruthy();
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on any screen state in %s", async (language) => {
  const core = fakeCore({ settings: { language } });
  const { wait, open } = gate();
  core.holds.set("settings.get", wait);
  await launch(core);
  await screen.findByRole("main");
  expect(await violations()).toEqual([]);

  open();
  await screen.findByRole("navigation");
  expect(await violations()).toEqual([]);
});

test("R1.18: axe finds no WCAG 2.2 AA violation when the launch fails", async () => {
  const core = fakeCore();
  core.refusals.set("settings.get", panicked);
  await launch(core);
  await screen.findByRole("alert");
  expect(await violations()).toEqual([]);
});

const unexpected = ["The app got an answer it did not expect."];

function lines(alert: HTMLElement): (string | null)[] {
  return [...alert.querySelectorAll("p")].map((line) => line.textContent);
}

function asked(core: FakeCore) {
  return core.sent.filter(({ name }) => name === "settings.get");
}

test.each([
  ["no language", { language: undefined as unknown as Language }, "language"],
  ["a theme the app does not know", { theme: "auto" as "dark" }, "theme"],
])("a core that answers settings.get with %s stops the launch, with no code on screen", async (_what, settings, field) => {
  const core = fakeCore({ settings });
  await launch(core);
  expect(lines(await screen.findByRole("alert"))).toEqual(unexpected);
  expect(core.reported).toEqual([expect.objectContaining({ name: "MalformedAnswer", field })]);
});

test("a refusal with a code the app does not know shows no code and none of its detail", async () => {
  const core = fakeCore();
  core.refusals.set("settings.get", { code: "disk_full", detail: "the disk at data is full" });
  await launch(core);
  const alert = await screen.findByRole("alert");
  expect(lines(alert)).toEqual(unexpected);
  expect(alert.textContent).not.toContain("disk");
  expect(core.reported).toEqual([expect.objectContaining({ name: "MalformedAnswer", field: "code" })]);
});

test("R1.16: the window keeps no theme and no language in the browser's storage", async () => {
  const { display } = await launch(fakeCore({ settings: { language: "ar", theme: "system" } }));
  await screen.findByRole("navigation");
  display.change({ dark: true });
  expect(shownTheme()).toBe("dark");
  expect([localStorage.length, sessionStorage.length, document.cookie]).toEqual([0, 0, ""]);
});

test.each([
  [1179, ""],
  [1180, "Settings"],
  [1181, "Settings"],
])("a window %d px wide opens with the Settings button reading %j", async (width, words) => {
  await launch(fakeCore(), fakeDisplay({ width }));
  expect((await screen.findByRole("button", { name: "Settings" })).textContent).toBe(words);
});

test.each([1179, 1180])("at %d px the busy screen keeps the columns the sidebar takes, so nothing jumps when the core answers", async (width) => {
  const core = fakeCore();
  const { wait, open } = gate();
  core.holds.set("settings.get", wait);
  await launch(core, fakeDisplay({ width }));
  const busy = (await screen.findByRole("main")).parentElement?.className;
  open();
  const sidebar = await screen.findByRole("navigation", { name: "Screens" });
  expect(sidebar.parentElement?.className).toBe(busy);
  expect(busy).toContain(width < 1180 ? "68px" : "216px");
});

test("Try again pressed twice asks the core once more, and the busy screen takes the button away", async () => {
  const core = fakeCore();
  core.refusals.set("settings.get", panicked);
  const { user } = await launch(core);
  const again = within(await screen.findByRole("alert")).getByRole("button", { name: "Try again" });
  const { wait, open } = gate();
  core.holds.set("settings.get", wait);
  core.refusals.clear();
  await user.dblClick(again);
  expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  expect(screen.getByRole("main").getAttribute("aria-busy")).toBe("true");
  await vi.waitFor(() => expect(asked(core)).toHaveLength(2));
  open();
  expect(await screen.findByRole("navigation", { name: "Screens" })).toBeTruthy();
  expect(asked(core)).toHaveLength(2);
});
