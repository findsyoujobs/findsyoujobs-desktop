/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type AppInfo, type Applications, type Event, eventChannel, type Language, type SettingsPatch, type Theme } from "../api/types";
import type de from "../i18n/locales/de.json";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";

const refusal = { code: "action_panicked", detail: "settings.update panicked: the core broke" };

const languages: readonly [Language, string, "ltr" | "rtl", string, string, string][] = [
  ["en", "English", "ltr", "Settings", "General", "Dark"],
  ["de", "Deutsch", "ltr", "Einstellungen", "Allgemein", "Dunkel"],
  ["es", "Español", "ltr", "Ajustes", "General", "Oscuro"],
  ["fr", "Français", "ltr", "Réglages", "Général", "Sombre"],
  ["hi", "हिन्दी", "ltr", "सेटिंग", "सामान्य", "डार्क"],
  ["it", "Italiano", "ltr", "Impostazioni", "Generali", "Scuro"],
  ["ja", "日本語", "ltr", "設定", "一般", "ダーク"],
  ["nl", "Nederlands", "ltr", "Instellingen", "Algemeen", "Donker"],
  ["pl", "Polski", "ltr", "Ustawienia", "Ogólne", "Ciemny"],
  ["pt", "Português", "ltr", "Configurações", "Geral", "Escuro"],
  ["ru", "Русский", "ltr", "Настройки", "Основные", "Тёмная"],
  ["zh", "中文", "ltr", "设置", "通用", "深色"],
  ["ar", "العربية", "rtl", "الإعدادات", "عام", "داكن"],
];

async function launch(core: FakeCore = fakeCore(), display = fakeDisplay()) {
  mockIPC(core.answer, { shouldMockEvents: true });
  await openPage();
  const user = userEvent.setup();
  await openSettings(user);
  return { core, display, user };
}

function picker(): HTMLSelectElement {
  return screen.getAllByRole<HTMLSelectElement>("combobox")[0] as HTMLSelectElement;
}

function chosenTheme(): string | undefined {
  return screen.getAllByRole<HTMLInputElement>("radio").find((radio) => radio.checked)?.value;
}

function shownTheme(): string | undefined {
  return document.documentElement.dataset["theme"];
}

function holdNextSave(core: FakeCore): () => void {
  let release = (): void => undefined;
  core.holds.set(
    "settings.update",
    new Promise((resolve) => {
      release = resolve;
    }),
  );
  return () => release();
}

afterEach(() => {
  vi.doUnmock("../i18n/locales/de.json");
  clearMocks();
  vi.unstubAllGlobals();
});

test("the language list shows the 13 languages in order, each in its own name and marked as that language", async () => {
  await launch();
  expect([...picker().options].map((option) => [option.lang, option.text])).toEqual(languages.map(([code, name]) => [code, name]));
});

test.each(languages)("picking %s turns the whole window to %s, %s, and the core keeps it", async (code, name, dir, settings, general, dark) => {
  const { core, user } = await launch(fakeCore({ settings: { language: code === "en" ? "ar" : "en" } }));
  const list = picker();
  await user.selectOptions(list, name);
  expect(await screen.findByRole("heading", { name: settings, level: 1 })).toBeTruthy();
  expect(screen.getByRole("heading", { name: general, level: 2 })).toBeTruthy();
  expect(screen.getByRole("radio", { name: dark })).toBeTruthy();
  expect(document.documentElement).toMatchObject({ lang: code, dir });
  expect(core.settings()).toMatchObject({ language: code, theme: "system" });
  expect(picker()).toBe(list);
  expect(document.activeElement).toBe(list);
});

test.each(languages)("a launch with %s kept opens in %s, %s", async (code, name, dir, settings) => {
  await launch(fakeCore({ settings: { language: code } }));
  expect(screen.getByRole("heading", { name: settings, level: 1 })).toBeTruthy();
  expect(picker().selectedOptions[0]?.text).toBe(name);
  expect(document.documentElement).toMatchObject({ lang: code, dir });
});

test("R1.19: the theme picker reads Light, System, Dark, and no text names a key", async () => {
  await launch();
  const themes = within(screen.getByRole("radiogroup", { name: "How it looks" })).getAllByRole("radio");
  expect(themes.map((radio) => (radio as HTMLInputElement).labels?.[0]?.textContent)).toEqual(["Light", "System", "Dark"]);
  expect(document.body.textContent).not.toMatch(/⌘|⌥|Ctrl|Shift|Enter|Esc|Reset/i);
});

test.each<[string, Theme, boolean, string]>([
  ["Light", "light", true, "light"],
  ["Dark", "dark", false, "dark"],
])("picking %s keeps %s in the core and shows it over the system's own theme", async (label, theme, dark, shown) => {
  const { core, display, user } = await launch(fakeCore(), fakeDisplay({ dark }));
  await user.click(screen.getByRole("radio", { name: label }));
  await vi.waitFor(() => expect(shownTheme()).toBe(shown));
  expect(chosenTheme()).toBe(theme);
  expect(core.updates()).toEqual([{ theme }]);

  display.change({ dark: !dark });
  display.change({ dark });
  expect(shownTheme()).toBe(shown);
});

test("with System chosen, the window follows the system's theme while the app runs", async () => {
  const { display, user } = await launch(fakeCore({ settings: { theme: "light" } }));
  display.change({ dark: true });
  expect(shownTheme()).toBe("light");
  await user.click(screen.getByRole("radio", { name: "System" }));
  await vi.waitFor(() => expect(shownTheme()).toBe("dark"));
  display.change({ dark: false });
  expect(shownTheme()).toBe("light");
  display.change({ dark: true });
  expect(shownTheme()).toBe("dark");
});

test("SRI-176: a theme and a language that Casey changes show in the whole window at once, and Undo shows the old ones", async () => {
  const { core } = await launch();
  const change = async (input: SettingsPatch): Promise<void> => {
    await core.answer("dispatch", { name: "settings.update", input });
    await emit(eventChannel, { type: "settings.changed" });
  };
  await change({ theme: "dark" });
  await vi.waitFor(() => expect(shownTheme()).toBe("dark"));
  expect(chosenTheme()).toBe("dark");
  await change({ language: "ar" });
  expect(await screen.findByRole("heading", { name: "الإعدادات", level: 1 })).toBeTruthy();
  expect(document.documentElement).toMatchObject({ lang: "ar", dir: "rtl" });
  await change({ language: "en" });
  expect(await screen.findByRole("heading", { name: "Settings", level: 1 })).toBeTruthy();
  expect(document.documentElement).toMatchObject({ lang: "en", dir: "ltr" });
  await change({ theme: "system" });
  await vi.waitFor(() => expect(shownTheme()).toBe("light"));
  expect(chosenTheme()).toBe("system");
});

test("a launch with Dark kept is dark on a light system", async () => {
  await launch(fakeCore({ settings: { theme: "dark" } }));
  expect(shownTheme()).toBe("dark");
  expect(chosenTheme()).toBe("dark");
});

test("the arrow keys move the theme", async () => {
  const { core, user } = await launch();
  screen.getByRole("radio", { name: "System" }).focus();
  await user.keyboard("{ArrowRight}");
  await vi.waitFor(() => expect(shownTheme()).toBe("dark"));
  expect(document.activeElement).toBe(screen.getByRole("radio", { name: "Dark" }));
  expect(core.settings().theme).toBe("dark");
  await user.keyboard("{ArrowRight}");
  await vi.waitFor(() => expect(core.settings().theme).toBe("light"));
  expect(document.activeElement).toBe(screen.getByRole("radio", { name: "Light" }));
  await user.keyboard("{ArrowRight}{ArrowRight}{ArrowLeft}");
  await vi.waitFor(() => expect(core.updates()).toHaveLength(5));
  await vi.waitFor(() => expect(chosenTheme()).toBe("system"));
  expect(document.activeElement).toBe(screen.getByRole("radio", { name: "System" }));
});

test("a pick shows in its control at once, and the window follows when the core has kept it", async () => {
  const { core, user } = await launch();
  const themeSaves = holdNextSave(core);
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  expect(chosenTheme()).toBe("dark");
  expect(shownTheme()).toBe("light");
  await vi.waitFor(() => expect(core.updates()).toHaveLength(1));

  const languageSaves = holdNextSave(core);
  await user.selectOptions(picker(), "Deutsch");
  expect(picker().value).toBe("de");
  themeSaves();
  await vi.waitFor(() => expect(shownTheme()).toBe("dark"));
  expect(picker().value).toBe("de");
  expect(document.documentElement.lang).toBe("en");

  languageSaves();
  await screen.findByRole("heading", { name: "Einstellungen" });
  expect(picker().value).toBe("de");
  expect(chosenTheme()).toBe("dark");
});

test("a theme and a language picked at once are both kept", async () => {
  const { core, user } = await launch();
  const saves = holdNextSave(core);
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await user.selectOptions(picker(), "Deutsch");
  saves();
  await screen.findByRole("heading", { name: "Einstellungen" });
  expect(core.settings()).toMatchObject({ language: "de", theme: "dark" });
  expect(shownTheme()).toBe("dark");
  expect(chosenTheme()).toBe("dark");
});

test("when the core refuses a theme, the window keeps the old one, says so, and Save again saves it", async () => {
  const { core, user } = await launch();
  core.refusals.set("settings.update", refusal);
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "Dark did not save" })).toBeTruthy();
  expect(alert.textContent).toContain("The app still uses System.");
  expect(alert.textContent).toContain("Something in the app broke.");
  expect(alert.textContent).toContain("action_panicked");
  expect(alert.textContent).not.toContain("the core broke");
  expect(core.reported).toEqual([expect.objectContaining({ action: "settings.update", code: "action_panicked" })]);
  expect(chosenTheme()).toBe("system");
  expect(shownTheme()).toBe("light");

  await user.click(within(alert).getByRole("button", { name: "Save again" }));
  await vi.waitFor(() => expect(core.updates()).toHaveLength(2));
  expect(screen.getByRole("alert")).toBeTruthy();

  core.refusals.clear();
  await user.click(screen.getByRole("button", { name: "Save again" }));
  await vi.waitFor(() => expect(shownTheme()).toBe("dark"));
  expect(screen.queryByRole("alert")).toBeNull();
  expect(core.settings().theme).toBe("dark");
});

test("when the core refuses a language, the window stays in the old one and names both languages", async () => {
  const { core, user } = await launch();
  core.refusals.set("settings.update", refusal);
  await user.selectOptions(picker(), "العربية");
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "العربية did not save" })).toBeTruthy();
  expect(alert.textContent).toContain("The app still uses English.");
  expect(picker().value).toBe("en");
  expect(document.documentElement).toMatchObject({ lang: "en", dir: "ltr" });
});

test("in Arabic an error code reads from the left, and its line starts at the right like the rest", async () => {
  const { core, user } = await launch(fakeCore({ settings: { language: "ar" } }));
  core.refusals.set("settings.update", refusal);
  await user.click(screen.getByRole("radio", { name: "داكن" }));
  const code = within(await screen.findByRole("alert")).getByText("action_panicked");
  expect(code.dir).toBe("ltr");
  expect(code.closest("p")?.dir).toBe("");
});

test("the window shows what the core kept, not what was asked for", async () => {
  const core = fakeCore();
  core.answers.set("settings.update", { ...core.settings(), language: "de", theme: "light" });
  const { user } = await launch(core, fakeDisplay({ dark: true }));
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await vi.waitFor(() => expect(chosenTheme()).toBe("light"));
  expect(shownTheme()).toBe("light");
  expect(picker().value).toBe("de");
  expect(document.documentElement.lang).toBe("de");
  expect(screen.getByRole("heading", { name: "Einstellungen" })).toBeTruthy();
});

test("a failed save shows on About too, and the next change that saves clears it", async () => {
  const { core, user } = await launch();
  core.refusals.set("settings.update", refusal);
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await screen.findByRole("alert");
  await user.click(screen.getByRole("button", { name: "About" }));
  await screen.findByRole("heading", { name: "About" });
  expect(screen.getByRole("alert")).toBeTruthy();

  core.refusals.clear();
  await user.click(screen.getByRole("button", { name: "General" }));
  await user.click(await screen.findByRole("radio", { name: "Light" }));
  await vi.waitFor(() => expect(core.settings().theme).toBe("light"));
  await vi.waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("the saved pill goes away while the failure banner shows, and comes back with the next save that works", async () => {
  const { core, user } = await launch();
  expect(screen.getByText("Saved as you change it")).toBeTruthy();
  core.refusals.set("settings.update", refusal);
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await screen.findByRole("alert");
  expect(screen.queryByText("Saved as you change it")).toBeNull();
  await user.click(screen.getByRole("button", { name: "About" }));
  await screen.findByRole("heading", { name: "About" });
  expect(screen.queryByText("Saved as you change it")).toBeNull();

  core.refusals.clear();
  await user.click(screen.getByRole("button", { name: "Save again" }));
  await vi.waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  expect(screen.queryByText("Saved as you change it"), "About has nothing to change").toBeNull();
  await user.click(screen.getByRole("button", { name: "General" }));
  expect(await screen.findByText("Saved as you change it")).toBeTruthy();
});

test("a pick sends only the setting it changes, so a retention set elsewhere meanwhile stays", async () => {
  const { core, user } = await launch();
  await core.answer("dispatch", { name: "settings.update", input: { log_retention_days: 7 } });
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await vi.waitFor(() => expect(shownTheme()).toBe("dark"));
  expect(core.settings()).toEqual({ country: "US", language: "en", theme: "dark", operations_retention_days: 90, log_retention_days: 7, scoring_cap: 4, spend_limit_month_usd: 25, spend_limit_day_usd: 3, extra_usage_allowed: false, autopilot_apply: true, autopilot_min_score: 75, stops_before_submit: false });
});

test("a language whose words do not load is not saved, and the window says so in the old language", async () => {
  const { core, user } = await launch();
  vi.doMock("../i18n/locales/de.json", () => {
    throw new Error("the file is gone");
  });
  await user.selectOptions(picker(), "Deutsch");
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "Deutsch did not save" })).toBeTruthy();
  expect(alert.textContent).toContain("The app got an answer it did not expect.");
  expect(core.updates()).toEqual([]);
  expect(core.reported).toHaveLength(1);
  expect(document.documentElement.lang).toBe("en");
});

test("a missing key shows as the key, never as the English words", async () => {
  const { user } = await launch();
  vi.doMock("../i18n/locales/de.json", async (importOriginal) => {
    const { default: words } = await importOriginal<{ default: typeof de }>();
    const { general: _missing, ...settings } = words.settings;
    return { default: { ...words, settings } };
  });
  await user.selectOptions(picker(), "Deutsch");
  await screen.findByRole("heading", { name: "Einstellungen" });
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("settings.general");
});

test("labels 4 times as long as German's stay whole, on screen and in each control's name", async () => {
  const { user } = await launch();
  function long(text: string): string {
    return Array.from({ length: 4 }, () => text).join(" ");
  }
  vi.doMock("../i18n/locales/de.json", async (importOriginal) => {
    const { default: words } = await importOriginal<{ default: typeof de }>();
    return JSON.parse(JSON.stringify({ default: words }), (_key, value: unknown) => (typeof value === "string" ? long(value) : value));
  });
  await user.selectOptions(picker(), "Deutsch");
  await screen.findByRole("heading", { name: long("Einstellungen") });
  expect(screen.getByRole("button", { name: long("Einstellungen") }).textContent).toBe(long("Einstellungen"));
  expect(screen.getByRole("button", { name: long("Allgemein") }).textContent).toBe(long("Allgemein"));
  expect(screen.getByRole("button", { name: long("Über die App") }).textContent).toBe(long("Über die App"));
  expect(screen.getByRole("combobox", { name: long("Sprache der App") })).toBe(picker());
  expect(screen.getByRole<HTMLInputElement>("radio", { name: long("Dunkel") }).labels?.[0]?.textContent).toBe(long("Dunkel"));
});

function lines(alert: HTMLElement): (string | null)[] {
  return [...alert.querySelectorAll("p")].map((line) => line.textContent);
}

test("Dark then Light picked before the first save returns are saved in that order, and the window ends on Light", async () => {
  const { core, user } = await launch(fakeCore(), fakeDisplay({ dark: true }));
  const saves = holdNextSave(core);
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await user.click(screen.getByRole("radio", { name: "Light" }));
  expect(chosenTheme()).toBe("light");
  saves();
  await vi.waitFor(() => expect(shownTheme()).toBe("light"));
  expect(core.updates()).toEqual([{ theme: "dark" }, { theme: "light" }]);
  expect([chosenTheme(), core.settings().theme]).toEqual(["light", "light"]);
});

test("System picked while a Dark save is out ends on System, and the window then follows the system", async () => {
  const { core, display, user } = await launch(fakeCore({ settings: { theme: "light" } }));
  const saves = holdNextSave(core);
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await user.click(screen.getByRole("radio", { name: "System" }));
  display.change({ dark: true });
  expect(shownTheme()).toBe("light");
  display.change({ dark: false });
  saves();
  await vi.waitFor(() => expect(core.settings().theme).toBe("system"));
  await vi.waitFor(() => expect(shownTheme()).toBe("light"));
  expect(chosenTheme()).toBe("system");
  display.change({ dark: true });
  expect(shownTheme()).toBe("dark");
});

test.each<[Theme, string]>([
  ["light", "light"],
  ["system", "dark"],
])("with %s kept and a failed Dark save on screen, a system that turns dark leaves the window %s", async (theme, shown) => {
  const { core, display, user } = await launch(fakeCore({ settings: { theme } }));
  core.refusals.set("settings.update", refusal);
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await screen.findByRole("alert");
  display.change({ dark: true });
  expect([chosenTheme(), shownTheme()]).toEqual([theme, shown]);
});

test.each<[string, (core: FakeCore) => unknown, string]>([
  ["answers with a theme the app does not know", (core) => core.answers.set("settings.update", { ...core.settings(), theme: "auto" }), "theme"],
  ["answers with no language", (core) => core.answers.set("settings.update", { ...core.settings(), language: undefined }), "language"],
  ["refuses with a code the app does not know", (core) => core.refusals.set("settings.update", { code: "disk_full", detail: "the disk is full" }), "code"],
])("when the core %s, Dark did not save, with no code on screen and the old theme in use", async (_what, breakCore, field) => {
  const { core, user } = await launch();
  breakCore(core);
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "Dark did not save" })).toBeTruthy();
  expect(lines(alert)).toEqual(["The app still uses System. The app got an answer it did not expect."]);
  expect(core.reported).toEqual([expect.objectContaining({ name: "MalformedAnswer", field })]);
  expect([chosenTheme(), shownTheme()]).toEqual(["system", "light"]);
});

test("General saves each change at once, so it has no Save button and nothing that resets it", async () => {
  await launch();
  expect(screen.getAllByRole("button").map((button) => button.textContent)).toEqual(["Discover", "Applications", "Referrals", "My resume", "Usage$0.00 in 7 days", "Settings", "General", "AI models", "Job search", "Applying", "Applicant details", "Referrals", "Mailbox", "About", ""]);
});

test("R13.6: Submit on autopilot is on until the user turns it off in Applying, and a save that fails names it", async () => {
  const { core, user } = await launch();
  await user.click(screen.getByRole("button", { name: "Applying" }));
  const submits = await screen.findByRole<HTMLInputElement>("switch", { name: "Submit on autopilot Applications go out under your name with no click." });
  expect(submits.checked).toBe(true);
  expect(screen.getByRole("region", { name: "Autopilot" })).toBeTruthy();
  expect(await violations()).toEqual([]);
  core.refusals.set("settings.update", refusal);
  await user.click(submits);
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "Submit on autopilot did not save" })).toBeTruthy();
  expect(submits.checked).toBe(true);
  core.refusals.clear();
  await user.click(within(alert).getByRole("button", { name: "Save again" }));
  await vi.waitFor(() => expect(core.settings().autopilot_apply).toBe(false));
  expect(submits.checked).toBe(false);
});

test("R11.22: the slider in Applying sets the lowest score that autopilot applies to, and a save that fails names it", async () => {
  const { core, user } = await launch();
  await user.click(screen.getByRole("button", { name: "Applying" }));
  const slider = await screen.findByRole<HTMLInputElement>("slider", { name: "Minimum score, from targeted at 95 to broad at 50" });
  const says = () => [slider.getAttribute("aria-valuetext"), ...["Great fits only", "Good fits and better", "Weak fits included"].filter((words) => screen.queryByText(words))];
  expect(says()).toEqual(["75", "Good fits and better"]);
  for (const [end, score, words] of [[slider.min, 95, "Great fits only"], [slider.max, 50, "Weak fits included"]] as const) {
    fireEvent.change(slider, { target: { value: end } });
    await vi.waitFor(() => expect(core.settings().autopilot_min_score).toBe(score));
    expect(says()).toEqual([String(score), words]);
  }
  expect(await violations()).toEqual([]);
  core.refusals.set("settings.update", refusal);
  fireEvent.change(slider, { target: { value: slider.min } });
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "Minimum score did not save" })).toBeTruthy();
  expect(lines(alert)[0]).toMatch(/^The app still uses 50\./);
  expect(says()).toEqual(["50", "Weak fits included"]);
});

test("R11.50: Applying says when autopilot looks for jobs and how many applications it started, or what it waits for", async () => {
  const core = fakeCore();
  const [last_at, next_at] = [new Date().setHours(9, 0, 0, 0), new Date().setHours(9, 30, 0, 0)];
  const looks = { last_at, next_at, started: 3, missing: null } as const;
  const tells = async (autopilot: Applications["autopilot"]) => {
    core.answers.set("applications.list", { applications: [], autopilot });
    await emit(eventChannel, { type: "applications.changed" } satisfies Event);
  };
  const { user } = await launch(core);
  await user.click(screen.getByRole("button", { name: "Applying" }));
  await tells(looks);
  await screen.findByText("Last look: 9:00 AM. Next look: 9:30 AM. Started in the last 24 hours: 3.");
  await tells({ ...looks, missing: "resume" });
  await screen.findByText("Autopilot waits for your resume. Add it in My resume.");
  await tells({ ...looks, missing: "model" });
  await screen.findByText("Autopilot waits for an AI model that tailors resumes. Pick one in AI models.");
  expect(screen.queryByText(/Last look/)).toBeNull();
  await tells(null);
  await vi.waitFor(() => expect(screen.queryByText(/Autopilot waits/)).toBeNull());
});

test("R1.16: a theme and a language picked leave nothing in the browser's storage", async () => {
  const { user } = await launch();
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await vi.waitFor(() => expect(shownTheme()).toBe("dark"));
  await user.selectOptions(picker(), "Deutsch");
  await screen.findByRole("heading", { name: "Einstellungen" });
  expect([localStorage.length, sessionStorage.length, document.cookie]).toEqual([0, 0, ""]);
});

test("a value stands in its sentence as the core wrote it, with no HTML escapes", async () => {
  const { user } = await launch(fakeCore({ info: { version: "0.1.0-rc.1+<a&b>" } }));
  await user.click(screen.getByRole("button", { name: "About" }));
  expect(await screen.findByText("Version 0.1.0-rc.1+<a&b>")).toBeTruthy();
});

test.each([
  ["macos", "aarch64", "release", "This Mac", "Release build. This Mac runs macOS on Apple silicon."],
  ["windows", "x86_64", "release", "This PC", "Release build. This PC runs Windows on x86_64."],
  ["macos", "x86_64", "release", "This Mac", "Release build. This Mac runs macOS on x86_64."],
  ["linux", "aarch64", "debug", "This computer", "Development build. This computer runs Linux on aarch64."],
] as const)("R1.20: About on %s, %s, %s names the computer as that system does", async (os, arch, build, computer, line) => {
  const { user } = await launch(fakeCore({ info: { os, arch, build, version: "0.1.7" } }));
  expect(screen.getByRole("list", { name: computer })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "About" }));
  const about = within(await screen.findByRole("region", { name: "About" }));
  expect(about.getByText("finds you jobs").textContent).toBe("finds you jobs.");
  expect(about.getByText("Version 0.1.7")).toBeTruthy();
  expect(about.getByText(line)).toBeTruthy();
  expect(about.getByText("Licence")).toBeTruthy();
  expect(about.getByText("AGPL-3.0.")).toBeTruthy();
  expect(about.getByText("Fonts and data")).toBeTruthy();
  expect(about.getByText("The 2 fonts are SIL OFL 1.1. Places come from GeoNames and job titles from O*NET, both under CC BY 4.0. The app changed the data.")).toBeTruthy();
  expect(about.getByText("No sign-in, no account and no server of ours.")).toBeTruthy();
  if (os !== "macos") {
    expect(document.body.textContent).not.toMatch(/Mac/);
  }
});

test.each(["plan9", ""])("a core that names the OS %j, which the app does not ship for, stops the launch", async (os) => {
  const core = fakeCore({ info: { os } });
  mockIPC(core.answer);
  fakeDisplay();
  await openPage();
  expect((await screen.findByRole("alert")).textContent).toContain("The app could not start");
  expect(core.reported).toEqual([expect.objectContaining({ message: `app.info names the OS ${os}, and the app ships for macos, windows, linux` })]);
});

test.each<[string, Partial<AppInfo>, string]>([
  ["a build the app does not know", { build: "nightly" as "debug" }, "build"],
  ["no version", { version: undefined as unknown as string }, "version"],
])("a core that answers app.info with %s stops the launch, with no code on screen", async (_what, info, field) => {
  const core = fakeCore({ info });
  mockIPC(core.answer);
  fakeDisplay();
  await openPage();
  expect(lines(await screen.findByRole("alert"))).toEqual(["The app got an answer it did not expect."]);
  expect(core.reported).toEqual([expect.objectContaining({ name: "MalformedAnswer", field })]);
});
