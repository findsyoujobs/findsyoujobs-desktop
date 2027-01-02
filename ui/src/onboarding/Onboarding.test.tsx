/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type Resume, type Step } from "../api/types";
import { hintOf } from "../tests/hints";
import { violations } from "../tests/axe";
import { asked, button, card, foot, heading, press, skipToDiscover } from "../tests/card";
import { type FakeCore, fakeCore, fakeDisplay, hold, openPage, openResume } from "../tests/fakes";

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

function pick(user: UserEvent, name: string, text: string, filename: string): Promise<void> {
  return user.upload(screen.getByLabelText(name), new File([text], filename));
}

function editor(): Promise<HTMLTextAreaElement> {
  return screen.findByRole<HTMLTextAreaElement>("textbox", { name: "The text of your resume, in markdown" });
}

const readsOnce = "After the save, open/small reads your resume 1 time to suggest job titles. Likely costs less than 2 cents.";
const connectingReads = "The model reads your resume 1 time and suggests job titles. Likely costs less than 2 cents.";
const saves = "Continue saves it, and so does opening another step.";
const unknownCost = "Likely costs less than 2 cents, or runs on your plan.";
const broke = { code: "store_failed", detail: "disk full" };
const resumeKinds = "PDF, DOCX, ODT, Markdown, or TXT";
const wantedLine = "Titles, places, pay and job types";
const chromeRow = "Google Chrome | Found on this Mac · version 143 | Change";
const mailboxRow = "6 | Job-search mailbox | Optional | Sign-in codes, receipts and replies";
const peopleRow = "7 | LinkedIn | Optional | Referral asks";
const autopilotRow = "8 | Autopilot | Applications that the app sends by itself";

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

test("a new user walks from the language to Discover in 1 card, and the app then opens without onboarding", async () => {
  const core = fakeCore({ settings: { country: null }, step: "language" });
  const user = await launch(core, "de-DE");

  await heading("Sprache und Land");
  expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Dein Land" }).selectedOptions[0]?.text).toBe("Deutschland");
  expect(screen.queryByRole("navigation")).toBeNull();
  await user.selectOptions(screen.getByRole("combobox", { name: "Sprache der App" }), "English");
  await heading("Language and country");
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "India");
  await heading("Set up your job search. 1 of 8 ready.", 1);
  expect(screen.getByText("Step 1 of 8")).toBeTruthy();
  expect(card()).toEqual(["[Language and country]", "2 | AI model", `3 | Your resume | ${resumeKinds}`, `4 | What you want | ${wantedLine}`, chromeRow, mailboxRow, peopleRow, autopilotRow]);
  await press(user, "Continue");

  await heading("AI model");
  expect(core.settings()).toMatchObject({ language: "en", country: "IN" });
  await heading("Set up your job search. 2 of 8 ready.", 1);
  expect(card()).toEqual(["Language and country | English · India | Change", "[AI model]", `3 | Your resume | ${resumeKinds}`, `4 | What you want | ${wantedLine}`, chromeRow, mailboxRow, peopleRow, autopilotRow]);
  await press(user, "Add a key, OpenRouter");
  await user.type(screen.getByLabelText("API key"), "sk-test-key-WXYZ");
  await press(user, "Check key");
  await press(user, "Continue with OpenRouter");

  await heading("Your resume");
  await heading("Set up your job search. 3 of 8 ready.", 1);
  expect(card()).toEqual(["Language and country | English · India | Change", "AI model | OpenRouter | Change", "[Your resume]", `4 | What you want | ${wantedLine}`, chromeRow, mailboxRow, peopleRow, autopilotRow]);
  expect(button("Continue").disabled).toBe(true);
  await pick(user, "Choose a file", resume.markdown, "asha.md");
  await screen.findByRole("article", { name: "asha.md" });
  expect(screen.getByText(`${saves} ${readsOnce}`)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Use this resume" })).toBeNull();
  expect(core.resume()).toBeNull();
  await press(user, "Continue");

  await heading("What you want");
  expect(core.resume()).toMatchObject({ markdown: resume.markdown, source_format: "md", source_filename: "asha.md", version: 1 });
  expect(core.wanted.calls()).toBe(1);
  await heading("Set up your job search. 4 of 8 ready.", 1);
  expect(card()).toEqual(["Language and country | English · India | Change", "AI model | OpenRouter | Change", "Your resume | asha.md | Change", "[What you want]", chromeRow, mailboxRow, peopleRow, autopilotRow]);
  await vi.waitFor(() => expect(chips("Job titles")).toEqual(["Backend Engineer", "Site Reliability Engineer"]));
  expect(screen.getByText("open/small read your resume. The call cost $0.0042, as the provider reports it.")).toBeTruthy();
  expect(chips("Places")).toEqual(["India"]);
  expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Currency" }).value).toBe("INR");
  await press(user, "Continue");

  await skipToDiscover(user);
  expect(core.wanted.step()).toBe("done");
  expect(screen.getByRole("navigation", { name: "Screens" })).toBeTruthy();

  await openPage();
  await heading("Discover", 1);
  expect(asked(core, "onboarding.complete")).toEqual(["language", "model", "resume", "wanted", "chrome", "mailbox", "people", "autopilot"].map((step) => ({ step })));
  expect(core.reported).toEqual([]);
});

test("a user with a resume at hand reaches Discover from launch with 1 click on each step", async () => {
  const core = fakeCore({ step: "language", resume, prefs: { titles: ["Cook"] } });
  const user = await launch(core);
  for (const step of ["Language and country", "AI model", "Your resume", "What you want"]) {
    await heading(step);
    await vi.waitFor(() => expect(screen.queryByRole<HTMLButtonElement>("button", { name: /^(Continue|Start without AI)$/ })?.disabled).toBe(false));
    await press(user, /^(Continue|Start without AI)$/);
  }
  await skipToDiscover(user);
});

test.each<[Step, string]>([
  ["language", "Language and country"],
  ["model", "AI model"],
  ["resume", "Your resume"],
  ["wanted", "What you want"],
  ["chrome", "Google Chrome"],
  ["mailbox", "Job-search mailbox"],
  ["people", "LinkedIn"],
  ["autopilot", "Autopilot"],
])("a user who quit at the step %s comes back to it", async (step, title) => {
  await launch(fakeCore({ step }));
  expect(await heading(title)).toBeTruthy();
  expect(screen.getAllByRole("heading", { level: 2, name: title })).toHaveLength(1);
});

test("a step that opens takes the focus to its title, which does not scroll", async () => {
  const core = fakeCore({ step: "model" });
  const user = await launch(core);
  await heading("AI model");
  await press(user, "Start without AI");
  const title = await heading("Your resume");
  expect(document.activeElement).toBe(title);
  expect(title.closest(".scroll-pane")).toBeNull();
});

test("Change on the first row at step 3 opens step 1, and Save there comes back to step 3", async () => {
  const core = fakeCore({ settings: { country: "IN" }, step: "resume" });
  await connect(core);
  const user = await launch(core);
  await heading("Your resume");
  await press(user, "Change, Language and country");
  await heading("Language and country");
  await heading("Set up your job search. 3 of 8 ready.", 1);
  expect(card()).toEqual(["[Language and country]", "AI model | OpenRouter | Change", "3 | Your resume | You are here", `4 | What you want | ${wantedLine}`, chromeRow, mailboxRow, peopleRow, autopilotRow]);
  expect(screen.queryByRole("button", { name: "Continue" })).toBeNull();
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "Germany");
  await press(user, "Save");
  await heading("Your resume");
  expect(card()[0]).toBe("Language and country | English · Germany | Change");
  expect(core.wanted.step()).toBe("resume");
});

test("Cancel on a step the user changes goes back to their own step, and their own step has none", async () => {
  const core = fakeCore({ step: "wanted", settings: { country: "IN" }, resume, prefs: { titles: ["Cook"] } });
  const user = await launch(core);
  await heading("What you want");
  expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
  for (const [row, title] of [["Change, Language and country", "Language and country"], ["Set up, AI model", "AI model"], ["Change, Your resume", "Your resume"]] as const) {
    await press(user, row);
    await heading(title);
    expect(card()[3]).toBe("4 | What you want | You are here");
    await press(user, "Cancel");
    await heading("What you want");
  }
  expect(asked(core, "onboarding.complete")).toEqual([]);
  expect(core.updates()).toEqual([]);
});

test("Cancel on step 1 brings back the language and the country the user had", async () => {
  const core = fakeCore({ step: "resume", settings: { country: "IN" } });
  const user = await launch(core);
  await press(user, "Change, Language and country");
  await heading("Language and country");
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "Germany");
  await user.selectOptions(screen.getByRole("combobox", { name: "The app's language" }), "Deutsch");
  await heading("Sprache und Land");
  await press(user, "Abbrechen");
  await heading("Your resume");
  expect(core.settings()).toMatchObject({ language: "en", country: "IN" });
  expect(card()[0]).toBe("Language and country | English · India | Change");
});

test("when Cancel can't bring the country back, the step stays and says why", async () => {
  const core = fakeCore({ step: "resume", settings: { country: "IN" } });
  const user = await launch(core);
  await press(user, "Change, Language and country");
  await heading("Language and country");
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "Germany");
  await vi.waitFor(() => expect(core.settings().country).toBe("DE"));
  core.refusals.set("settings.update", broke);
  await press(user, "Cancel");
  expect((await screen.findByRole("alert")).textContent).toContain("store_failed");
  expect(screen.getByRole("heading", { level: 2, name: "Language and country" })).toBeTruthy();
});

test.each(["Cancel", "Start without AI", "Change, Your resume"])("%s on the AI model closes a form the user had open", async (way) => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Cook"] } });
  const user = await launch(core);
  await press(user, "Set up, AI model");
  await press(user, "Add a key, OpenRouter");
  await screen.findByRole("form", { name: "OpenRouter" });
  await user.click(way === "Cancel" ? within(foot("Start without AI")).getByRole("button", { name: way }) : button(way));
  await heading(way === "Change, Your resume" ? "Your resume" : "What you want");
  await press(user, "Set up, AI model");
  await screen.findByRole("button", { name: "Add a key, OpenRouter" });
  expect(screen.queryByRole("form")).toBeNull();
});

test("an AI model the user went without is a skipped row, and Set up opens it again", async () => {
  const core = fakeCore({ settings: { country: "IN" }, step: "resume" });
  const user = await launch(core);
  await heading("Set up your job search. 2 of 8 ready, 1 skipped.", 1);
  expect(card()[1]).toBe("AI model | Skipped · jobs get no score | Set up");
  await press(user, "Set up, AI model");
  await heading("AI model");
  await press(user, "Add a key, OpenRouter");
  await user.type(screen.getByLabelText("API key"), "sk-test-key-WXYZ");
  await press(user, "Check key");
  await press(user, "Continue with OpenRouter");
  await heading("Your resume");
  await heading("Set up your job search. 3 of 8 ready.", 1);
  expect(card()[1]).toBe("AI model | OpenRouter | Change");
});

test("with a resume kept, the form of a provider says before the check that the model reads it, and the likely cost", async () => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Cook"] } });
  const user = await launch(core);
  await press(user, "Set up, AI model");
  await press(user, "Add a key, OpenRouter");
  const form = await screen.findByRole("form", { name: "OpenRouter" });
  expect(hintOf(within(form).getByRole("button", { name: "Check key" }))).toBe(`1 small AI call. Costs a fraction of a cent. ${connectingReads}`);
  expect(core.wanted.calls()).toBe(0);
  await press(user, "Set up, A model on this computer");
  const local = within(await screen.findByRole("form", { name: "A model on this computer" }));
  expect(hintOf(local.getByRole("button", { name: "Test" }))).toBe("1 small AI call. Costs nothing. The model reads your resume 1 time and suggests job titles. Costs nothing.");
  await press(user, "Add a key, OpenRouter");
  await user.type(screen.getByLabelText("API key"), "sk-test-key-WXYZ");
  await press(user, "Check key");
  await vi.waitFor(() => expect(core.wanted.calls()).toBe(1));
  await press(user, "Add a key, An OpenAI API key");
  await screen.findByRole("form", { name: "An OpenAI API key" });
  expect(screen.queryByText(/reads your resume 1 time/)).toBeNull();
});

test("with no resume yet, the form of a provider names no call", async () => {
  const user = await launch(fakeCore({ step: "model" }));
  await press(user, "Add a key, OpenRouter");
  await screen.findByRole("form", { name: "OpenRouter" });
  expect(screen.queryByText(/reads your resume 1 time/)).toBeNull();
});

test("a row says when the app could not read what the user chose there", async () => {
  const core = fakeCore({ step: "wanted" });
  core.refusals.set("llm.providers.list", broke);
  core.refusals.set("resume.get", broke);
  await launch(core);
  await heading("What you want");
  await vi.waitFor(() => expect(card().slice(1, 3)).toEqual(["AI model | Your AI providers did not open | Change", "Your resume | Your resume did not open | Change"]));
});

test("a resume with no file name shows its version on its row", async () => {
  await launch(fakeCore({ step: "wanted", resume: { ...resume, version: 3, source_format: "typed", source_filename: null } }));
  await vi.waitFor(() => expect(card()[2]).toBe("Your resume | Version 3 | Change"));
});

test("while a step saves, no other row opens", async () => {
  const core = fakeCore({ step: "model" });
  const user = await launch(core);
  await heading("AI model");
  const answer = hold(core, "onboarding.complete");
  await press(user, "Start without AI");
  expect(button("Change, Language and country").disabled).toBe(true);
  expect(button("Start without AI").disabled).toBe(true);
  answer();
  await heading("Your resume");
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
  expect(screen.getByText("Pick your country to go on.")).toBeTruthy();
  await user.selectOptions(country, "France");
  await vi.waitFor(() => expect(button("Continue").disabled).toBe(false));
  expect(screen.queryByText("Pick your country to go on.")).toBeNull();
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
  await heading("Your resume");
  expect(screen.queryByRole("alert")).toBeNull();
});

test("without a model there is no call: the user types a title, and the app says why it suggests none", async () => {
  const core = fakeCore({ step: "resume", resume });
  const user = await launch(core);
  await heading("Your resume");
  await vi.waitFor(() => expect(button("Continue").disabled).toBe(false));
  await press(user, "Continue");
  await heading("What you want");
  expect(core.wanted.calls()).toBe(0);
  expect(await screen.findByText("Your job search needs at least 1 job title.")).toBeTruthy();
  expect(button("Continue").disabled).toBe(true);

  expect(screen.getByText("No AI model is connected, so the app suggests no titles. You can connect one in the row “AI model”, or later in Settings.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Suggest titles from my resume" })).toBeNull();

  await user.type(screen.getByRole("combobox", { name: "Add a title" }), "Platform Engineer{Enter}");
  await vi.waitFor(() => expect(chips("Job titles")).toEqual(["Platform Engineer"]));
  await press(user, "Continue");
  await skipToDiscover(user);
  expect(core.wanted.prefs().titles).toEqual(["Platform Engineer"]);
});

test("old suggestions offer no new call without a model, and a connected model offers it", async () => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Cook"], suggested: { titles: ["Cook"], is_old: true } } });
  const user = await launch(core);
  expect(await screen.findByText(/^No AI model is connected, so/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Suggest again" })).toBeNull();
  await press(user, "Set up, AI model");
  await press(user, "Add a key, OpenRouter");
  core.wanted.hold();
  await user.type(screen.getByLabelText("API key"), "sk-test-key-WXYZ");
  await press(user, "Check key");
  await emit(eventChannel, core.wanted.end("titles_unparseable"));
  await press(user, "Continue with OpenRouter");
  await heading("What you want");
  expect(screen.queryByText(/^No AI model is connected, so/)).toBeNull();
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
  expect(await screen.findByText("Your AI model reads your resume now.")).toBeTruthy();
  await emit(eventChannel, core.wanted.end());
  await vi.waitFor(() => expect(chips("Job titles")).toEqual(["Backend Engineer", "Site Reliability Engineer"]));
  expect(core.wanted.calls()).toBe(1);
  expect(asked(core, "titles.from_resume")).toEqual([]);
});

test("Change on a kept resume goes back to it, and Save there costs no second call", async () => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Backend Engineer"], suggested: { titles: ["Backend Engineer"], is_old: false } } });
  await connect(core);
  expect(core.wanted.calls()).toBe(1);
  const user = await launch(core);
  await heading("What you want");
  await press(user, "Change, Your resume");
  await heading("Your resume");
  await vi.waitFor(() => expect(button("Save").disabled).toBe(false));
  await press(user, "Save");
  await heading("What you want");
  expect(core.wanted.calls()).toBe(1);
});

test("the header promises only what a quit keeps: a finished step stays, and a file before Continue does not", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", resume.markdown, "asha.md");
  await screen.findByRole("article", { name: "asha.md" });
  expect(within(screen.getByRole("banner")).getByText("Each finished step is saved")).toBeTruthy();
  await openPage();
  expect(await screen.findByLabelText("Choose a file")).toBeTruthy();

  await pick(user, "Choose a file", resume.markdown, "asha.md");
  await press(user, "Continue");
  await heading("What you want");
  await openPage();
  await heading("What you want");
  await vi.waitFor(() => expect(card()[2]).toBe("Your resume | asha.md | Change"));
});

test("the resume step says what it waits for, and Continue opens once the app has read a file", async () => {
  const core = fakeCore({ step: "resume" });
  const answer = hold(core, "resume.import");
  const user = await launch(core);
  await screen.findByText("Add your resume to go on.");
  expect(button("Continue").disabled).toBe(true);
  await pick(user, "Choose a file", resume.markdown, "asha.md");
  await screen.findByText("Reading your resume.");
  expect(button("Continue").disabled).toBe(true);
  answer();
  expect(await screen.findByText(saves)).toBeTruthy();
  expect(button("Continue").disabled).toBe(false);
});

test("Continue waits for the save before it completes the step", async () => {
  const core = fakeCore({ step: "resume" });
  const answer = hold(core, "resume.save");
  const user = await launch(core);
  await heading("Your resume");
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", resume.markdown, "asha.md");
  await press(user, "Continue");
  expect(button("Continue").disabled).toBe(true);
  expect(screen.queryByLabelText("Replace file")).toBeNull();
  expect(asked(core, "onboarding.complete")).toEqual([]);
  answer();
  await heading("What you want");
  expect(asked(core, "resume.save")).toHaveLength(1);
  expect(asked(core, "onboarding.complete")).toEqual([{ step: "resume" }]);
});

test("a resume that did not save stays on the step with the reason, and Continue tries again", async () => {
  const core = fakeCore({ step: "resume" });
  core.refusals.set("resume.save", broke);
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", resume.markdown, "asha.md");
  await press(user, "Continue");
  await screen.findByRole("alert");
  const alert = within(foot("Continue")).getByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("asha.md did not save");
  expect(alert.textContent).toContain("store_failed");
  expect(within(alert).queryByRole("button")).toBeNull();
  expect(asked(core, "onboarding.complete")).toEqual([]);

  core.refusals.clear();
  await press(user, "Continue");
  await heading("What you want");
  expect(core.resume()).toMatchObject({ source_filename: "asha.md", version: 1 });
});

test("a kept resume is not saved again when only the step did not finish", async () => {
  const core = fakeCore({ step: "resume" });
  core.refusals.set("onboarding.complete", broke);
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", resume.markdown, "asha.md");
  await press(user, "Continue");
  expect((await screen.findByRole("alert")).textContent).toContain("This step did not finish");
  core.refusals.clear();
  await press(user, "Continue");
  await heading("What you want");
  expect(core.resume()?.version).toBe(1);
});

test("a file that takes the place of the first is the only one saved", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", "# First", "first.md");
  await screen.findByRole("article", { name: "first.md" });
  const { classList } = screen.getByText("Replace file");
  expect(["bg-fill", "text-13", "font-semibold", "text-ink2"].filter((style) => !classList.contains(style)), "the type of the OnbResume board").toEqual([]);
  await pick(user, "Replace file", "# Second", "second.md");
  await screen.findByRole("article", { name: "second.md" });
  await press(user, "Continue");
  await heading("What you want");
  expect(asked(core, "resume.save")).toEqual([{ markdown: "# Second", source_format: "md", source_filename: "second.md" }]);
  expect(card()[2]).toBe("Your resume | second.md | Change");
});

test("a file the app could not read says why, and leaves the user a way to pick another", async () => {
  const core = fakeCore({ step: "resume" });
  core.refusals.set("resume.import", { code: "pdf_no_text", detail: "2 pages" });
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", "%PDF", "scan.pdf");
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("The app could not read scan.pdf");
  expect(button("Continue").disabled).toBe(true);
  expect(screen.getByText("Add your resume to go on.")).toBeTruthy();
  core.refusals.clear();
  await pick(user, "Choose a file", resume.markdown, "asha.md");
  await screen.findByRole("article", { name: "asha.md" });
  expect(screen.queryByRole("alert")).toBeNull();
});

test("an unreadable replacement leaves the unsaved good file, and Continue saves that one", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", "# Good", "good.md");
  await screen.findByRole("article", { name: "good.md" });
  core.refusals.set("resume.import", { code: "pdf_no_text", detail: "2 pages" });
  await pick(user, "Replace file", "%PDF", "scan.pdf");
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("The app could not read scan.pdf");
  expect(within(alert).queryByRole("button")).toBeNull();
  expect(screen.getByRole("article", { name: "good.md" })).toBeTruthy();
  await press(user, "Continue");
  await heading("What you want");
  expect(asked(core, "resume.save")).toEqual([{ markdown: "# Good", source_format: "md", source_filename: "good.md" }]);
});

test("Cancel while the app reads a replacement brings the unsaved good file back", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", "# Good", "good.md");
  await screen.findByRole("article", { name: "good.md" });
  hold(core, "resume.import");
  await pick(user, "Replace file", "# Slow", "slow.md");
  await screen.findByText("Reading your resume.");
  await press(user, "Cancel");
  expect(await screen.findByRole("article", { name: "good.md" })).toBeTruthy();
});

test("a user with no file pastes the text of their resume, and Continue saves it", async () => {
  const core = fakeCore({ step: "resume" });
  await connect(core);
  const user = await launch(core);
  await press(user, "Paste the text");
  const text = await editor();
  expect(document.activeElement).toBe(text);
  expect(button("Continue").disabled).toBe(true);
  expect(screen.getByText("Add your resume to go on.")).toBeTruthy();
  await user.type(text, "# Asha Raman");
  expect(await screen.findByText(`${saves} ${readsOnce}`)).toBeTruthy();
  await press(user, "Continue");
  await heading("What you want");
  expect(asked(core, "resume.save")).toEqual([{ markdown: "# Asha Raman", source_format: "typed" }]);
  expect(core.wanted.calls()).toBe(1);
  expect(card()[2]).toBe("Your resume | Version 1 | Change");
});

test("the paste box says what it takes, and shows the resume check of the pasted text before Continue", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await press(user, "Paste the text");
  const text = await editor();
  expect(screen.getByText("The text of your resume, in markdown")).toBeTruthy();
  const hint = screen.getByText("Plain text works too. In markdown, # starts a heading and - starts a bullet point.");
  expect(text.getAttribute("aria-describedby")).toBe(hint.id);
  expect(screen.queryByText("The resume check found nothing to fix.")).toBeNull();

  core.answers.set("resume.import", { markdown: "Asha Raman", format: "md", warnings: [{ code: "flat", line: null }] });
  await user.click(text);
  await user.paste("Asha Raman");
  const check = await screen.findByRole("region", { name: "Check these in your resume" });
  expect(within(check).getAllByRole("listitem").map((row) => row.textContent)).toEqual(["It has no headings and no bullet points."]);
  expect(asked(core, "resume.import")).toEqual([{ filename: "resume.md", bytes: btoa("Asha Raman") }]);

  core.answers.clear();
  await user.paste("\n# Work");
  expect(await screen.findByText("The resume check found nothing to fix.")).toBeTruthy();
  await user.clear(text);
  expect(screen.queryByText("The resume check found nothing to fix.")).toBeNull();
  await user.paste("# Asha");
  await press(user, "Continue");
  await heading("What you want");
  expect(core.resume()?.markdown).toBe("# Asha");
});

test("a late check of older text never shows over the check of the newer text", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await press(user, "Paste the text");
  await user.click(await editor());
  core.answers.set("resume.import", { markdown: "Asha", format: "md", warnings: [{ code: "flat", line: null }] });
  const answer = hold(core, "resume.import");
  await user.paste("Asha");
  await vi.waitFor(() => expect(asked(core, "resume.import")).toHaveLength(1));
  core.holds.clear();
  core.answers.clear();
  await user.paste("\n# Work");
  await screen.findByText("The resume check found nothing to fix.");
  core.answers.set("resume.import", { markdown: "Asha", format: "md", warnings: [{ code: "flat", line: null }] });
  answer();
  await user.tab();
  expect(screen.getByText("The resume check found nothing to fix.")).toBeTruthy();
});

test("pasted text the app can't check says why, and stays in the box", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await press(user, "Paste the text");
  await user.click(await editor());
  core.refusals.set("resume.import", { code: "doc_too_large", detail: "1000001 bytes" });
  await user.paste("# Asha");
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("The app could not read My resume");
  expect(alert.textContent).toContain("doc_too_large");
  expect((await editor()).value).toBe("# Asha");
});

test("a scanned file offers to paste the text, and Cancel brings the upload back", async () => {
  const core = fakeCore({ step: "resume" });
  core.refusals.set("resume.import", { code: "pdf_no_text", detail: "2 pages" });
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", "%PDF", "scan.pdf");
  await user.click(within(await screen.findByRole("alert")).getByRole("button", { name: "Paste the text" }));
  await editor();
  expect(screen.queryByRole("alert")).toBeNull();
  await press(user, "Cancel");
  expect(await screen.findByLabelText("Choose a file")).toBeTruthy();
  expect(screen.getAllByRole("button", { name: "Paste the text" })).toHaveLength(1);
  expect(asked(core, "resume.save")).toEqual([]);
});

test("a new file the user leaves for another row is saved, and a restart still has it", async () => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Cook"] } });
  const user = await launch(core);
  await press(user, "Change, Your resume");
  await screen.findByRole("article", { name: "My resume" });
  await pick(user, "Replace file", "# New", "new.md");
  await screen.findByRole("article", { name: "new.md" });
  const answer = hold(core, "resume.save");
  await press(user, "Change, Language and country");
  expect(screen.queryByRole("heading", { level: 2, name: "Language and country" })).toBeNull();
  answer();
  await heading("Language and country");
  expect(card()[2]).toBe("Your resume | new.md | Change");
  await press(user, "Save");
  await heading("What you want");
  await press(user, "Continue");
  await skipToDiscover(user);
  expect(core.resume()).toMatchObject({ source_filename: "new.md", version: 2 });

  await openPage();
  await openResume(user);
  await screen.findByRole("heading", { name: "New" });
  expect(asked(core, "resume.save")).toHaveLength(1);
});

test.each([
  ["openrouter", { provider: "openrouter", key: "sk-test-key-WXYZ" }, readsOnce],
  ["claude", { provider: "claude" }, "After the save, claude-small reads your resume 1 time to suggest job titles. On your plan. Can cost extra once the plan is used up."],
])("a new file on %s says that another row saves it too, and names the call and its cost, before the user leaves", async (_, input, reads) => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Cook"] } });
  core.models.plans.set("claude", { state: "signed_in" });
  await core.answer("dispatch", { name: "llm.providers.connect", input });
  const user = await launch(core);
  await press(user, "Change, Your resume");
  await screen.findByRole("article", { name: "My resume" });
  await pick(user, "Replace file", "# New", "new.md");
  await screen.findByRole("article", { name: "new.md" });
  expect(await screen.findByText(`Save keeps it, and so does opening another step. ${reads}`)).toBeTruthy();
  expect(core.wanted.calls()).toBe(1);
  await press(user, "Change, Language and country");
  await heading("Language and country");
  expect(core.wanted.calls()).toBe(2);
});

test("text the user pasted and left for another row is saved, and a box with no text is not", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await press(user, "Paste the text");
  await user.type(await editor(), "  ");
  await press(user, "Change, Language and country");
  await heading("Language and country");
  expect(asked(core, "resume.save")).toEqual([]);
  await press(user, "Save");
  await press(user, "Paste the text");
  await user.type(await editor(), "# Typed");
  await press(user, "Change, Language and country");
  await heading("Language and country");
  expect(core.resume()).toMatchObject({ markdown: "# Typed", source_format: "typed", version: 1 });
});

test("a new file that does not save keeps the user on the resume step with the reason", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", "# New", "new.md");
  await screen.findByRole("article", { name: "new.md" });
  core.refusals.set("resume.save", broke);
  await press(user, "Change, Language and country");
  expect(within(await screen.findByRole("alert")).getByRole("heading").textContent).toBe("new.md did not save");
  expect(screen.getByRole("heading", { level: 2, name: "Your resume" })).toBeTruthy();
  expect(button("Change, Language and country").disabled).toBe(false);
});

test("while the app reads a file, no other row opens", async () => {
  const core = fakeCore({ step: "resume" });
  const answer = hold(core, "resume.import");
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", "# New", "new.md");
  await screen.findByText("Reading your resume.");
  expect(button("Change, Language and country").disabled).toBe(true);
  answer();
  await screen.findByRole("article", { name: "new.md" });
  expect(button("Change, Language and country").disabled).toBe(false);
});

test("a new file over a kept resume waits for Save, and Keep the old one drops it", async () => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Cook"] } });
  const user = await launch(core);
  await press(user, "Change, Your resume");
  await screen.findByRole("article", { name: "My resume" });
  await pick(user, "Replace file", "# New", "new.md");
  await screen.findByRole("article", { name: "new.md" });
  await press(user, "Keep the old one");
  await screen.findByRole("article", { name: "My resume" });
  await press(user, "Save");
  await heading("What you want");
  expect(asked(core, "resume.save")).toEqual([]);

  await press(user, "Change, Your resume");
  await screen.findByRole("article", { name: "My resume" });
  await pick(user, "Replace file", "# New", "new.md");
  await screen.findByRole("article", { name: "new.md" });
  await press(user, "Save");
  await heading("What you want");
  expect(core.resume()).toMatchObject({ source_filename: "new.md", version: 2 });
});

test("while a new file waits for Save, the way back is Keep the old one, and Cancel follows it", async () => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Cook"] } });
  const user = await launch(core);
  await press(user, "Change, Your resume");
  await screen.findByRole("article", { name: "My resume" });
  await pick(user, "Replace file", "# New", "new.md");
  await screen.findByRole("article", { name: "new.md" });
  expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
  await press(user, "Keep the old one");
  await press(user, "Cancel");
  await heading("What you want");
  expect(asked(core, "resume.save")).toEqual([]);
});

test("the step's button saves what the user edits, an edit with no change saves nothing, and an empty one can't go on", async () => {
  const core = fakeCore({ step: "resume", resume });
  const user = await launch(core);
  await press(user, "Edit");
  await press(user, "Continue");
  await heading("What you want");
  expect(asked(core, "resume.save")).toEqual([]);

  await press(user, "Change, Your resume");
  await press(user, "Edit");
  const text = await editor();
  expect(screen.getAllByRole("button", { name: "Save" })).toHaveLength(1);
  await user.clear(text);
  expect(button("Save").disabled).toBe(true);
  expect(screen.getByText("Add your resume to go on.")).toBeTruthy();
  await user.type(text, "# Asha R");
  await press(user, "Save");
  await heading("What you want");
  expect(asked(core, "resume.save")).toEqual([{ markdown: "# Asha R", source_format: "md", source_filename: "asha.md", is_edit: true }]);

  await press(user, "Change, Your resume");
  await press(user, "Edit");
  await user.type(await editor(), "x");
  await press(user, "Cancel");
  await screen.findByRole("article", { name: "My resume" });
  expect(core.resume()?.markdown).toBe("# Asha R");
});

test("an edit that did not save stays in the box with the reason, and Continue tries again", async () => {
  const core = fakeCore({ step: "resume", resume });
  core.refusals.set("resume.save", broke);
  const user = await launch(core);
  await press(user, "Edit");
  const text = await editor();
  await user.type(text, "!");
  await press(user, "Continue");
  await screen.findByRole("alert");
  expect(within(within(foot("Continue")).getByRole("alert")).getByRole("heading").textContent).toBe("My resume did not save");
  expect(text.value).toBe(`${resume.markdown}!`);
  core.refusals.clear();
  await press(user, "Continue");
  await heading("What you want");
  expect(core.resume()?.markdown).toBe(`${resume.markdown}!`);
});

test("when the app can't tell if a model is connected, the step says what a connected one does and may cost", async () => {
  const core = fakeCore({ step: "resume" });
  core.refusals.set("llm.providers.list", broke);
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  await pick(user, "Choose a file", resume.markdown, "asha.md");
  expect(await screen.findByText(`${saves} If an AI model is connected, it reads a new resume 1 time to suggest job titles. ${unknownCost}`)).toBeTruthy();
});

test("when the kept resume does not open, the step offers no upload over it, and Try again opens it", async () => {
  const core = fakeCore({ step: "resume", resume });
  core.refusals.set("resume.get", broke);
  const user = await launch(core);
  expect(within(await screen.findByRole("alert")).getByRole("heading").textContent).toBe("Your resume did not open");
  expect(document.querySelector('input[type="file"]')).toBeNull();
  expect(button("Continue").disabled).toBe(true);
  core.refusals.clear();
  await press(user, "Try again");
  await screen.findByRole("article", { name: "My resume" });
  expect(button("Continue").disabled).toBe(false);
});

test("the button of the step for the job search stands below the titles and the filters", async () => {
  await launch(fakeCore({ step: "wanted", prefs: { titles: ["Cook"] } }));
  await screen.findByText("Job types");
  expect(foot("Continue").previousElementSibling?.contains(screen.getByRole("combobox", { name: "Add a title" }))).toBe(true);
});

test.each([
  ["language", "Language and country", false],
  ["resume", "Your resume", false],
  ["wanted", "What you want", true],
  ["mailbox", "Job-search mailbox", true],
  ["people", "LinkedIn", true],
] as const)("at the step %s, the page scrolls and stays at its end: %s, %s", async (step, title, scrolls) => {
  await launch(fakeCore({ step, prefs: { titles: ["Cook"] } }));
  await heading(title);
  const page = screen.getByRole("main").className.split(" ");
  expect([page.includes("scroll-pane"), page.includes("flex-col-reverse")]).toEqual([scrolls, scrolls]);
  expect(screen.getByRole("main").firstElementChild?.classList.contains("min-h-0")).toBe(!scrolls);
  expect(screen.getByRole("region", { name: title }).querySelectorAll(".scroll-pane")).toHaveLength(scrolls ? 0 : 1);
});

test("a preference that did not save keeps the user on the step", async () => {
  const core = fakeCore({ step: "wanted", prefs: { titles: ["Cook"] } });
  core.refusals.set("prefs.save", { code: "store_failed", detail: "disk full" });
  const user = await launch(core);
  await user.click(await screen.findByRole("button", { name: "Hybrid" }));
  await screen.findByRole("alert");
  const alert = within(foot("Continue")).getByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("Your job search did not save");
  expect(button("Hybrid").getAttribute("aria-pressed")).toBe("true");
  await press(user, "Continue");
  expect(asked(core, "onboarding.complete")).toEqual([]);

  core.refusals.clear();
  await press(user, "Save again");
  await vi.waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  expect(core.wanted.prefs().workplaces).toEqual(["remote", "onsite"]);
  await press(user, "Continue");
  await skipToDiscover(user);
});

test("the last step opens Discover on the scan it started, and no empty screen comes first", async () => {
  const core = fakeCore({ step: "wanted", prefs: { titles: ["Cook"] } });
  const user = await launch(core);
  await vi.waitFor(() => expect(asked(core, "jobs.list")).toHaveLength(1));
  const scan = { id: "scan-1", kind: "scan", state: "running", requested_by: "user", created_at: 1, started_at: 1, finished_at: null, progress: 0, progress_note: "0/356/0", error_code: null, retried_as: null, application_id: null, contact_id: null, job_id: null };
  core.answers.set("operations.list", { operations: [scan], total: 1 });
  const answer = hold(core, "jobs.list");
  await press(user, "Continue");
  await skipToDiscover(user);
  expect(screen.queryByText("No jobs yet")).toBeNull();
  expect(document.querySelectorAll("[data-skeleton]")).toHaveLength(1);
  answer();
  expect(await screen.findByText("I'm looking for your first jobs.")).toBeTruthy();
  expect(screen.getByText("Scanning, 0 of 356 sources. Jobs found: 0")).toBeTruthy();
  expect(screen.queryByText("No jobs yet")).toBeNull();
  expect(asked(core, "scan.run")).toEqual([]);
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

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on any step of onboarding in %s", async (language) => {
  const core = fakeCore({ settings: { language }, step: "language", resume, prefs: { suggested: { titles: ["Cook", "Baker"], is_old: true }, titles: ["Cook"] } });
  const user = await launch(core);
  for (let at = 0; at < 7; at += 1) {
    await vi.waitFor(() => expect(document.querySelectorAll("li[aria-current=step] h2[tabindex]")).toHaveLength(1));
    await vi.waitFor(() => expect(document.querySelector("[aria-busy=true]")).toBeNull());
    expect(await violations()).toEqual([]);
    const before = document.querySelector("li[aria-current=step]");
    const next = [...(before?.querySelectorAll("button") ?? [])].at(-1);
    await vi.waitFor(() => expect(next?.disabled).toBe(false));
    await user.click(next as HTMLElement);
    await vi.waitFor(() => expect(document.querySelector("li[aria-current=step]")).not.toBe(before));
  }
  expect(await screen.findByRole("navigation")).toBeTruthy();
});

test("R1.18: axe finds no WCAG 2.2 AA violation while the user picks, reads and edits a resume", async () => {
  const core = fakeCore({ step: "resume" });
  const user = await launch(core);
  await screen.findByLabelText("Choose a file");
  expect(await violations()).toEqual([]);
  const answer = hold(core, "resume.import");
  await pick(user, "Choose a file", resume.markdown, "asha.md");
  await screen.findByText("Reading your resume.");
  expect(await violations()).toEqual([]);
  answer();
  await screen.findByRole("article", { name: "asha.md" });
  expect(await violations()).toEqual([]);
  await press(user, "Continue");
  await press(user, "Change, Your resume");
  await press(user, "Edit");
  expect(await violations()).toEqual([]);
});
