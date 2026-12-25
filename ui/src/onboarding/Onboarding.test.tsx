/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type Resume, type Step } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";

const resume: Resume = {
  markdown: "# Asha Raman\n\n- Built the billing service",
  version: 1,
  source_format: "md",
  source_filename: "asha.md",
  updated_at: Date.UTC(2026, 11, 1),
  warnings: [],
};

async function launch(core: FakeCore, language = "en-US") {
  vi.spyOn(navigator, "language", "get").mockReturnValue(language);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  return userEvent.setup();
}

function heading(name: string): Promise<HTMLElement> {
  return screen.findByRole("heading", { level: 1, name });
}

async function press(user: UserEvent, name: string | RegExp): Promise<void> {
  await user.click(await screen.findByRole("button", { name }));
}

function button(name: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

function asked(core: FakeCore, name: string): unknown[] {
  return core.sent.filter((call) => call.name === name).map(({ input }) => input);
}

function chips(name: string): string[] {
  return within(screen.getByRole("list", { name }))
    .queryAllByRole("listitem")
    .map((chip) => chip.textContent);
}

async function connect(core: FakeCore): Promise<void> {
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("a new user walks from the language to Discover, and the app then opens without onboarding", async () => {
  const core = fakeCore({ settings: { country: null }, step: "language" });
  const user = await launch(core, "de-DE");

  await heading("Sprache und Land");
  expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Dein Land" }).selectedOptions[0]?.text).toBe("Deutschland");
  expect(screen.queryByRole("navigation")).toBeNull();
  await user.selectOptions(screen.getByRole("combobox", { name: "Sprache der App" }), "English");
  await heading("Language and country");
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "India");
  await press(user, "Continue");

  await heading("Set up your job search");
  expect(screen.getByText("1 of 4 done")).toBeTruthy();
  expect(screen.getByText("Your next step: AI model")).toBeTruthy();
  expect(core.settings()).toMatchObject({ language: "en", country: "IN" });
  await press(user, "Continue");

  await heading("AI model");
  await press(user, "Set up, OpenRouter");
  await user.type(screen.getByLabelText("API key"), "sk-test-key-WXYZ");
  await press(user, "Save");
  await press(user, "Continue");
  await heading("Set up your job search");
  await press(user, "Continue");

  await heading("Your resume");
  expect(button("Continue").disabled).toBe(true);
  await user.upload(screen.getByLabelText("Choose a file"), new File([resume.markdown], "asha.md"));
  expect(await screen.findByText("If an AI model is connected, it reads a new resume 1 time to suggest job titles. Your provider can charge you for that call.")).toBeTruthy();
  expect(core.wanted.calls()).toBe(0);
  await press(user, "Use this resume");
  await vi.waitFor(() => expect(button("Continue").disabled).toBe(false));
  expect(core.wanted.calls()).toBe(1);
  await press(user, "Continue");
  await heading("Set up your job search");
  await press(user, "Continue");

  await heading("What you want");
  await vi.waitFor(() => expect(chips("Job titles")).toEqual(["Backend Engineer", "Site Reliability Engineer"]));
  expect(screen.getByText("open/small read your resume. The call cost $0.0042, as the provider reports it.")).toBeTruthy();
  expect(chips("Places")).toEqual(["India"]);
  expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Currency" }).value).toBe("INR");
  await press(user, "Continue");

  await heading("You're set");
  expect(core.wanted.step()).toBe("done");
  await press(user, "Open Discover");
  await heading("Discover");
  expect(screen.getByRole("navigation", { name: "Screens" })).toBeTruthy();

  await openPage();
  await heading("Discover");
  expect(asked(core, "onboarding.complete")).toEqual(["language", "model", "resume", "wanted"].map((step) => ({ step })));
  expect(core.reported).toEqual([]);
});

test.each<[Step, string]>([
  ["language", "Language and country"],
  ["model", "AI model"],
  ["resume", "Your resume"],
  ["wanted", "What you want"],
])("a user who quit at the step %s comes back to it", async (step, title) => {
  await launch(fakeCore({ step }));
  expect(await heading(title)).toBeTruthy();
  expect(document.activeElement).toBe(await heading(title));
});

test("with a kept language and no country, the computer's language stays out once the user picked one", async () => {
  const core = fakeCore({ settings: { country: null }, step: "language" });
  const user = await launch(core, "de-DE");
  await user.selectOptions(await screen.findByRole("combobox", { name: "Sprache der App" }), "Français");
  await heading("Langue et pays");
  expect(core.settings()).toMatchObject({ language: "fr", country: "DE" });
  await openPage();
  await heading("Langue et pays");
});

test("a computer with no country the app lists leaves the country open, and Continue waits for one", async () => {
  const core = fakeCore({ settings: { country: null }, step: "language" });
  const user = await launch(core, "en");
  await heading("Language and country");
  const country = screen.getByRole<HTMLSelectElement>("combobox", { name: "Your country" });
  expect(country.selectedOptions[0]?.text).toBe("Pick a country");
  expect(button("Continue").disabled).toBe(true);
  await user.selectOptions(country, "France");
  await vi.waitFor(() => expect(button("Continue").disabled).toBe(false));
});

test("when the country does not save, the step stays and says why", async () => {
  const core = fakeCore({ settings: { country: null }, step: "language" });
  core.refusals.set("settings.update", { code: "store_failed", detail: "disk full" });
  const user = await launch(core);
  await heading("Language and country");
  await press(user, "Continue");
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("United States did not save");
  expect(alert.textContent).toContain("store_failed");
  expect(asked(core, "onboarding.complete")).toEqual([]);
});

test("a step the core does not complete stays open with the reason, and Continue tries again", async () => {
  const core = fakeCore({ step: "model" });
  core.refusals.set("onboarding.complete", { code: "store_failed", detail: "disk full" });
  const user = await launch(core);
  await heading("AI model");
  await press(user, "Start without AI");
  expect((await screen.findByRole("alert")).textContent).toContain("This step did not finish");
  core.refusals.clear();
  await press(user, "Start without AI");
  await heading("Set up your job search");
});

test("without a model there is no call: the user types a title, and the app says why it suggests none", async () => {
  const core = fakeCore({ step: "resume", resume });
  core.refusals.set("titles.from_resume", { code: "no_model", detail: "extract" });
  const user = await launch(core);
  await heading("Your resume");
  await vi.waitFor(() => expect(button("Continue").disabled).toBe(false));
  await press(user, "Continue");
  await press(user, "Continue");
  await heading("What you want");
  expect(core.wanted.calls()).toBe(0);
  expect(await screen.findByText("Your job search needs at least 1 job title.")).toBeTruthy();
  expect(button("Continue").disabled).toBe(true);

  await press(user, "Suggest titles from my resume");
  expect(await screen.findByText("No AI model is connected. You can type your job titles yourself.")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();

  await user.type(screen.getByRole("combobox", { name: "Add a title" }), "Platform Engineer{Enter}");
  await vi.waitFor(() => expect(chips("Job titles")).toEqual(["Platform Engineer"]));
  await press(user, "Continue");
  await heading("You're set");
  expect(core.wanted.prefs().titles).toEqual(["Platform Engineer"]);
});

test("a call that failed says why and what it cost, and the user types titles by hand or tries again", async () => {
  const core = fakeCore({ step: "wanted", resume });
  core.wanted.hold();
  await connect(core);
  core.wanted.end("titles_unparseable");
  const user = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("Your AI model suggested no titles");
  expect(alert.textContent).toContain("You can type your job titles yourself. The AI model's answer held no job titles the app can read.");
  expect(alert.textContent).toContain("titles_unparseable");
  expect(screen.getByText("The call cost $0.0042, as the provider reports it.")).toBeTruthy();
  expect(core.wanted.calls()).toBe(1);

  await press(user, "Try again");
  expect(await screen.findByText("Your AI model reads your resume now.")).toBeTruthy();
  await emit(eventChannel, core.wanted.end());
  await vi.waitFor(() => expect(chips("Job titles")).toEqual(["Backend Engineer", "Site Reliability Engineer"]));
  expect(screen.queryByRole("alert")).toBeNull();
  expect(core.wanted.calls()).toBe(2);
});

test("a call that the last quit cut off says so, and opening the step again asks nothing", async () => {
  const core = fakeCore({ step: "wanted", resume });
  core.wanted.hold();
  await connect(core);
  core.wanted.end("interrupted");
  await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The app closed during the call, so the answer is lost.");
  expect(screen.getByText("The cost of the call is not known.")).toBeTruthy();
  await openPage();
  await heading("What you want");
  await screen.findByRole("alert");
  expect(core.wanted.calls()).toBe(1);
});

test("the user goes on while the model reads, and the titles arrive on the step", async () => {
  const core = fakeCore({ step: "resume", resume });
  core.wanted.hold();
  await connect(core);
  const user = await launch(core);
  await heading("Your resume");
  await vi.waitFor(() => expect(button("Continue").disabled).toBe(false));
  await press(user, "Continue");
  await press(user, "Continue");
  expect(await screen.findByText("Your AI model reads your resume now.")).toBeTruthy();
  await emit(eventChannel, core.wanted.end());
  await vi.waitFor(() => expect(chips("Job titles")).toEqual(["Backend Engineer", "Site Reliability Engineer"]));
  expect(core.wanted.calls()).toBe(1);
  expect(asked(core, "titles.from_resume")).toEqual([]);
});

test("the map takes the user back to a finished step, and a second Continue there costs no second call", async () => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Backend Engineer"], suggested: { titles: ["Backend Engineer"], is_old: false } } });
  await connect(core);
  expect(core.wanted.calls()).toBe(1);
  const user = await launch(core);
  await heading("What you want");
  await press(user, "All steps");
  await heading("Set up your job search");
  expect(screen.getByText("3 of 4 done")).toBeTruthy();
  await press(user, "Change, Your resume");
  await heading("Your resume");
  await vi.waitFor(() => expect(button("Continue").disabled).toBe(false));
  await press(user, "Continue");
  await heading("Set up your job search");
  expect(core.wanted.calls()).toBe(1);
  await press(user, "Continue");
  await heading("What you want");
});

test("a preference that did not save keeps the user on the step", async () => {
  const core = fakeCore({ step: "wanted", prefs: { titles: ["Cook"] } });
  core.refusals.set("prefs.save", { code: "store_failed", detail: "disk full" });
  const user = await launch(core);
  await user.click(await screen.findByRole("button", { name: "Hybrid" }));
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("Your job search did not save");
  expect(button("Hybrid").getAttribute("aria-pressed")).toBe("true");
  await press(user, "Continue");
  expect(asked(core, "onboarding.complete")).toEqual([]);

  core.refusals.clear();
  await press(user, "Save again");
  await vi.waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  expect(core.wanted.prefs().workplaces).toEqual(["remote", "onsite"]);
  await press(user, "Continue");
  await heading("You're set");
});

test("when the core can't say which step the user is at, the app says so and asks again", async () => {
  const core = fakeCore({ step: "model" });
  core.refusals.set("onboarding.state", { code: "store_failed", detail: "disk full" });
  const user = await launch(core);
  expect((await screen.findByRole("alert")).textContent).toContain("The app could not start");
  core.refusals.clear();
  await press(user, "Try again");
  await heading("AI model");
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on any screen of onboarding in %s", async (language) => {
  const core = fakeCore({ settings: { language }, step: "language", resume, prefs: { suggested: { titles: ["Cook", "Baker"], is_old: true }, titles: ["Cook"] } });
  const user = await launch(core);
  for (let screens = 0; screens < 8; screens += 1) {
    await screen.findByRole("heading", { level: 1 });
    await vi.waitFor(() => expect(document.querySelector("[aria-busy=true]")).toBeNull());
    expect(await violations()).toEqual([]);
    const next = screen.getAllByRole<HTMLButtonElement>("button").at(-1);
    const before = document.querySelector("h1");
    await vi.waitFor(() => expect(next?.disabled).toBe(false));
    await user.click(next as HTMLElement);
    await vi.waitFor(() => expect(document.querySelector("h1")).not.toBe(before));
  }
  expect(await screen.findByRole("navigation")).toBeTruthy();
});
