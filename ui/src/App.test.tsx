/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, expect, test, vi } from "vitest";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "./tests/fakes";

const panicked = { code: "action_panicked", detail: "settings.get panicked: the core broke" };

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
  history.replaceState(null, "", "/");
});

test("the first launch opens on Discover in English, light on a light system, and Settings opens on General with System chosen", async () => {
  const { user } = await launch();
  expect(await screen.findByRole("heading", { name: "Discover", level: 1 })).toBeTruthy();
  expect(await screen.findByText("No jobs yet")).toBeTruthy();
  await openSettings(user);
  expect(await screen.findByRole("heading", { name: "Settings", level: 1 })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "General", level: 2 })).toBeTruthy();
  expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "The app's language" }).selectedOptions[0]?.text).toBe("English");
  expect(screen.getByRole<HTMLInputElement>("radio", { name: "System" }).checked).toBe(true);
  expect(document.documentElement).toMatchObject({ lang: "en", dir: "ltr", dataset: { theme: "light" } });
});

test("the sidebar holds the wordmark, Discover, Applications, Referrals, My resume, Activity, Usage and Settings, and no screen of a later step", async () => {
  await launch();
  const sidebar = within(await screen.findByRole("navigation", { name: "Screens" }));
  expect(sidebar.getByText("finds you jobs")).toBeTruthy();
  expect(sidebar.getAllByRole("button").map((button) => button.textContent)).toEqual(["Discover", "Applications", "Referrals", "My resume", "Activity", "Usage$0.00 in 7 days", "Settings"]);
  expect(sidebar.getByRole("button", { name: "Discover", current: "page" }).title).toBe("Discover");
  expect(sidebar.getByRole("button", { name: "Settings" }).title).toBe("Settings");
});

test("while the core has not answered, the window shows a busy screen with no words", async () => {
  const core = fakeCore();
  const { wait, open } = gate();
  core.holds.set("settings.get", wait);
  await launch(core);
  expect((await screen.findByRole("main")).getAttribute("aria-busy")).toBe("true");
  expect(document.body.textContent?.trim()).toBe("");
  open();
  expect(await screen.findByRole("heading", { name: "Discover" })).toBeTruthy();
  expect(screen.getByRole("main").getAttribute("aria-busy")).not.toBe("true");
});

test("on a dark system the window is dark before the core has answered", async () => {
  const core = fakeCore();
  core.holds.set("settings.get", gate().wait);
  await launch(core, fakeDisplay({ dark: true }));
  await screen.findByRole("main");
  expect(document.documentElement.dataset["theme"]).toBe("dark");
});

test("R1.16: the page has the kept language and theme before the core has answered", async () => {
  history.replaceState(null, "", "/?language=ar&theme=light");
  const core = fakeCore();
  core.holds.set("settings.get", gate().wait);
  await launch(core, fakeDisplay({ dark: true }));
  await screen.findByRole("main");
  expect(document.documentElement).toMatchObject({ lang: "ar", dir: "rtl", dataset: { theme: "light" } });
});

test("R1.17: the UI sends app.ready once, when its first screen stands, and not while it waits for the core", async () => {
  const core = fakeCore();
  const { wait, open } = gate();
  core.holds.set("app.info", wait);
  const { user } = await launch(core);
  await screen.findByRole("main");
  await vi.waitFor(() => expect(core.sent.map(({ name }) => name)).toContain("app.info"));
  expect(readies(core)).toEqual([]);
  open();
  await user.click(await screen.findByRole("button", { name: "Settings" }));
  expect(readies(core)).toEqual([{ name: "app.ready", input: {} }]);
});

test.each(["settings.get", "app.info"])("when %s fails at launch, the window says so and Try again opens the app", async (action) => {
  const core = fakeCore();
  core.refusals.set(action, panicked);
  const { user } = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "The app could not start" })).toBeTruthy();
  expect(alert.textContent).toContain("Something in the app broke.");
  expect(alert.textContent).toContain("action_panicked");
  expect(alert.textContent).not.toContain("the core broke");
  expect(core.reported).toEqual([expect.objectContaining({ action, code: "action_panicked" })]);
  expect(readies(core)).toHaveLength(1);

  core.refusals.clear();
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  expect(await screen.findByRole("heading", { name: "Discover" })).toBeTruthy();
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

test("a launch that fails after the core named Arabic says so in Arabic, from the right", async () => {
  const core = fakeCore({ settings: { language: "ar", theme: "dark" } });
  core.refusals.set("app.info", panicked);
  await launch(core);
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "تعذّر تشغيل التطبيق" })).toBeTruthy();
  expect(document.documentElement).toMatchObject({ lang: "ar", dir: "rtl", dataset: { theme: "dark" } });
});

test("a launch whose language has no words left says so in English, with no code", async () => {
  vi.doMock("./i18n/locales/ar.json", () => {
    throw new Error("the file is gone");
  });
  history.replaceState(null, "", "/?language=ar&theme=dark");
  const core = fakeCore({ settings: { language: "ar", theme: "dark" } });
  await launch(core);
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "The app could not start" })).toBeTruthy();
  expect(alert.textContent).toContain("The app got an answer it did not expect.");
  expect(alert.querySelectorAll("p")).toHaveLength(1);
  expect(document.documentElement).toMatchObject({ lang: "en", dir: "ltr", dataset: { theme: "dark" } });
  expect(core.reported).toHaveLength(1);
});

test("a core that names a language the app lacks stops the launch, and nothing falls back to English in its place", async () => {
  const core = fakeCore({ settings: { language: "ko" as "en" } });
  await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The app got an answer it did not expect.");
  expect(core.reported).toEqual([expect.objectContaining({ name: "MalformedAnswer", field: "language" })]);
});

test("in a window under 1180 px the sidebar drops its words, and Settings keeps its name and tooltip", async () => {
  const { display, user } = await launch(fakeCore(), fakeDisplay({ width: 1179 }));
  await openSettings(user);
  const settings = await screen.findByRole("button", { name: "Settings", current: "page" });
  expect(settings.textContent).toBe("");
  expect(settings.getAttribute("aria-label")).toBe("Settings");
  expect(settings.title).toBe("Settings");
  expect(screen.queryByText("finds you jobs")).toBeNull();
  expect(screen.getByRole("heading", { name: "General" })).toBeTruthy();

  display.change({ width: 1180 });
  expect(await screen.findByText("finds you jobs")).toBeTruthy();
  expect(settings.textContent).toBe("Settings");

  display.change({ width: 1024 });
  await vi.waitFor(() => expect(settings.textContent).toBe(""));
});

test("Tab reaches every control in reading order, and nothing else", async () => {
  const { user } = await launch();
  await openSettings(user);
  screen.getByRole("button", { name: "Settings" }).blur();
  const navigation = within(screen.getByRole("navigation", { name: "Screens" }));
  const sections = within(screen.getByRole("navigation", { name: "Settings sections" }));
  const focused = [];
  for (;;) {
    await user.tab();
    if (document.activeElement === document.body) {
      break;
    }
    focused.push(document.activeElement);
  }
  expect(focused).toEqual([
    screen.getByRole("button", { name: "Discover" }),
    screen.getByRole("button", { name: "Applications" }),
    navigation.getByRole("button", { name: "Referrals" }),
    screen.getByRole("button", { name: "My resume" }),
    screen.getByRole("button", { name: "Activity" }),
    screen.getByRole("button", { name: "Usage: $0.00 in 7 days" }),
    screen.getByRole("button", { name: "Settings" }),
    screen.getByRole("button", { name: "General" }),
    screen.getByRole("button", { name: "AI models" }),
    screen.getByRole("button", { name: "Job search" }),
    screen.getByRole("button", { name: "Applying" }),
    screen.getByRole("button", { name: "Applicant details" }),
    sections.getByRole("button", { name: "Referrals" }),
    screen.getByRole("button", { name: "Mailbox" }),
    screen.getByRole("button", { name: "About" }),
    screen.getByRole("combobox", { name: "The app's language" }),
    screen.getByRole("combobox", { name: "Your country" }),
    screen.getByRole("radio", { name: "System" }),
    screen.getByRole("button", { name: "Open Casey" }),
  ]);
});

test("a keyboard alone opens About and comes back to General", async () => {
  const { user } = await launch();
  await screen.findByRole("heading", { name: "Discover" });
  await user.tab();
  await user.tab();
  await user.tab();
  await user.tab();
  await user.tab();
  await user.tab();
  await user.tab();
  await user.keyboard("{Enter}");
  await screen.findByRole("heading", { name: "General" });
  await user.tab();
  await user.tab();
  await user.tab();
  await user.tab();
  await user.tab();
  await user.tab();
  await user.tab();
  await user.tab();
  await user.keyboard("{Enter}");
  expect(await screen.findByRole("heading", { name: "About", level: 2 })).toBeTruthy();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "About", current: "page" }));
  await user.tab({ shift: true });
  await user.tab({ shift: true });
  await user.tab({ shift: true });
  await user.tab({ shift: true });
  await user.tab({ shift: true });
  await user.tab({ shift: true });
  await user.tab({ shift: true });
  await user.keyboard(" ");
  expect(await screen.findByRole("heading", { name: "General", level: 2 })).toBeTruthy();
});

test("the Settings button in the sidebar brings General back from About", async () => {
  const { user } = await launch();
  await openSettings(user);
  await user.click(await screen.findByRole("button", { name: "About" }));
  await screen.findByRole("heading", { name: "About" });
  await user.click(screen.getByRole("button", { name: "Settings" }));
  expect(await screen.findByRole("heading", { name: "General" })).toBeTruthy();
});

test("a screen reader finds 2 named navigations and 1 main, with the open screen and section marked", async () => {
  const { user } = await launch();
  await openSettings(user);
  const sections = await screen.findByRole("navigation", { name: "Settings sections" });
  expect(screen.getAllByRole("navigation")).toHaveLength(2);
  expect(within(screen.getByRole("main")).getByRole("region", { name: "General" })).toBeTruthy();
  expect(within(sections).getByRole("button", { name: "General", current: "page" })).toBeTruthy();
  expect(within(sections).getByRole("button", { name: "About" }).getAttribute("aria-current")).toBeNull();
  expect(within(screen.getByRole("list", { name: "Start here" })).getByRole("button", { name: "General" })).toBeTruthy();
  expect(within(screen.getByRole("list", { name: "This Mac" })).getByRole("button", { name: "About" })).toBeTruthy();
  expect(screen.getByRole("radiogroup", { name: "How it looks" })).toBeTruthy();
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on any screen state in %s", async (language) => {
  const core = fakeCore({ settings: { language } });
  const { wait, open } = gate();
  core.holds.set("settings.get", wait);
  const { user } = await launch(core);
  await screen.findByRole("main");
  expect(await violations()).toEqual([]);

  open();
  await screen.findAllByRole("button");
  expect(await violations()).toEqual([]);

  await openSettings(user);
  const [, , , , , , , general, models, about] = screen.getAllByRole("button");
  expect(await violations()).toEqual([]);

  await user.click(models as HTMLElement);
  const setUp = await vi.waitFor(() => {
    const button = [...document.querySelectorAll<HTMLElement>("section section li button")].at(-1);
    if (!button) throw new Error("no provider shows yet");
    return button;
  });
  expect(await violations()).toEqual([]);
  await user.click(setUp);
  expect(screen.getByRole("form")).toBeTruthy();
  expect(await violations()).toEqual([]);

  await user.click(about as HTMLElement);
  await vi.waitFor(() => expect(about?.getAttribute("aria-current")).toBe("page"));
  expect(await violations()).toEqual([]);

  core.refusals.set("settings.update", panicked);
  await user.click(general as HTMLElement);
  await user.click((await screen.findAllByRole("radio"))[2] as HTMLElement);
  await screen.findByRole("alert");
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
  ["no language", { language: undefined as unknown as "en" }, "language"],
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
  await screen.findByRole("navigation", { name: "الشاشات" });
  display.change({ dark: true });
  expect(document.documentElement.dataset["theme"]).toBe("dark");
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
