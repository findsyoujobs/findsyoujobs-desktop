/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { Resume } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, hold, openPage, openSettings } from "../tests/fakes";
import { amountOf, amountWords } from "./amount";

async function launch(core: FakeCore = fakeCore({ prefs: { titles: ["Cook"] } })) {
  mockIPC(core.answer);
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await openSettings(user);
  const [nav] = screen.getAllByRole("navigation").slice(1);
  await user.click(within(nav as HTMLElement).getAllByRole("button")[2] as HTMLElement);
  return { core, user };
}

function field(name: string): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("combobox", { name });
}

function options(): string[] {
  return screen.queryAllByRole("option").filter((option) => option.closest("select") === null).map((option) => option.textContent);
}

function picked(): Element | null {
  return screen.getByRole("listbox", { name: "Suggestions" }).querySelector("[aria-selected=true]");
}

function saved(core: FakeCore): unknown[] {
  return core.sent.filter(({ name }) => name === "prefs.save").map(({ input }) => input);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("R4.12: the arrows and Enter pick a place, and the last option is the text as typed", async () => {
  const { core, user } = await launch(fakeCore({ prefs: { titles: ["Cook"], places: [] } }));
  await user.type(await screen.findByRole("combobox", { name: "Add a city, region or Remote" }), "berlin");
  await vi.waitFor(() => expect(options()).toEqual(["Berlin, Germany", "Berlin, New Hampshire, United States", "Add “berlin” as you typed it"]));
  await user.keyboard("{ArrowDown}{Enter}");
  await vi.waitFor(() => expect(saved(core)).toEqual([{ places: [{ geonames_id: 5083330, label: "Berlin, New Hampshire, United States", kind: "city" }] }]));
  expect(field("Add a city, region or Remote").value).toBe("");
  expect(options()).toEqual([]);

  await user.type(field("Add a city, region or Remote"), "berlin");
  await vi.waitFor(() => expect(options()).toEqual(["Berlin, Germany", "Add “berlin” as you typed it"]));
  await user.click(screen.getByRole("option", { name: "Add “berlin” as you typed it" }));
  await vi.waitFor(() => expect(core.wanted.prefs().places?.at(-1)).toEqual({ geonames_id: null, label: "berlin", kind: "typed" }));
});

test("Enter pressed before the places arrive takes the best one, not the text", async () => {
  const { core, user } = await launch(fakeCore({ prefs: { titles: ["Cook"], places: [] } }));
  const box = await screen.findByRole("combobox", { name: "Add a city, region or Remote" });
  let answer = (): void => undefined;
  core.holds.set("places.suggest", new Promise<void>((resolve) => (answer = resolve)));
  await user.type(box, "berl{Enter}");
  expect(saved(core)).toEqual([]);
  answer();
  await vi.waitFor(() => expect(saved(core)).toEqual([{ places: [{ geonames_id: 2950159, label: "Berlin, Germany", kind: "city" }] }]));
});

test("R4.9: the title as typed is the first option, Enter adds it, and the arrows go round the suggestions", async () => {
  const { core, user } = await launch();
  await user.type(await screen.findByRole("combobox", { name: "Add a title" }), "plat");
  const rows = ["Add “plat” as you typed it", "Platform Engineer", "Platform Software Engineer"];
  await vi.waitFor(() => expect(options()).toEqual(rows));
  expect(picked()?.textContent).toBe(rows[0]);
  expect(field("Add a title").getAttribute("aria-activedescendant")).toBe(picked()?.id);
  await user.keyboard("{Enter}");
  await vi.waitFor(() => expect(saved(core)).toEqual([{ titles: ["Cook", "plat"] }]));
  expect([field("Add a title").value, options()]).toEqual(["", []]);

  await user.type(field("Add a title"), "platf");
  await vi.waitFor(() => expect(options()).toHaveLength(3));
  await user.keyboard("{ArrowUp}");
  expect(picked()?.textContent).toBe("Platform Software Engineer");
  await user.keyboard("{ArrowDown}{ArrowDown}");
  expect(picked()?.textContent).toBe("Platform Engineer");
  await user.keyboard("{Enter}");
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Cook", "plat", "Platform Engineer"]));

  await user.type(field("Add a title"), "data");
  await vi.waitFor(() => expect(options()).toEqual(["Add “data” as you typed it", "Data Engineer"]));
  await user.keyboard("{ArrowDown}{Escape}{Enter}");
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Cook", "plat", "Platform Engineer", "data"]));
});

test("R4.9: Enter adds the title as typed when the suggestions never arrive", async () => {
  const { core, user } = await launch();
  const box = await screen.findByRole("combobox", { name: "Add a title" });
  core.holds.set("titles.suggest", new Promise<void>(() => undefined));
  await user.type(box, "  Prompt Engineer {Enter}");
  await vi.waitFor(() => expect(saved(core)).toEqual([{ titles: ["Cook", "Prompt Engineer"] }]));
});

test("a typed title that the list has takes the list's letters and shows once", async () => {
  const { core, user } = await launch();
  await user.type(await screen.findByRole("combobox", { name: "Add a title" }), "platform engineer");
  await vi.waitFor(() => expect(options()).toEqual(["Platform Engineer"]));
  await user.keyboard("{Enter}");
  await vi.waitFor(() => expect(saved(core)).toEqual([{ titles: ["Cook", "Platform Engineer"] }]));

  await user.type(field("Add a title"), "Data Engineer");
  await vi.waitFor(() => expect(options()).toEqual(["Data Engineer"]));
});

test("Enter on a title that is already there adds no suggestion in its place, and empties the box", async () => {
  const { core, user } = await launch(fakeCore({ prefs: { titles: ["Platform"] } }));
  await user.type(await screen.findByRole("combobox", { name: "Add a title" }), "platform");
  await vi.waitFor(() => expect(options()).toEqual(["Platform Engineer", "Platform Software Engineer"]));
  expect(picked()).toBeNull();
  expect(field("Add a title").hasAttribute("aria-activedescendant")).toBe(false);
  await user.keyboard("{ArrowUp}");
  expect(picked()?.textContent).toBe("Platform Software Engineer");
  await user.type(field("Add a title"), "{Backspace}m{Enter}");
  expect(field("Add a title").value).toBe("");
  expect(saved(core)).toEqual([]);
});

test("a comma adds the title before it, in the comma of any of the app's languages", async () => {
  const { core, user } = await launch();
  const box = await screen.findByRole("combobox", { name: "Add a title" });
  await user.type(box, "AI Engineer,");
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Cook", "AI Engineer"]));
  expect(field("Add a title").value).toBe("");
  await user.type(box, "エンジニア、");
  await user.type(box, "مهندس،");
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Cook", "AI Engineer", "エンジニア", "مهندس"]));
  await user.click(box);
  await user.paste("Baker, , cook, baker, Data");
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Cook", "AI Engineer", "エンジニア", "مهندس", "Baker"]));
  expect(field("Add a title").value).toBe(" Data");
});

test("a paste of 30 titles adds them all", async () => {
  const { core, user } = await launch();
  const titles = Array.from({ length: 30 }, (_, at) => `Specialist Engineer ${at + 1}`);
  await user.click(await screen.findByRole("combobox", { name: "Add a title" }));
  await user.paste(titles.join(", "));
  await user.tab();
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Cook", ...titles]));
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a title over 100 characters stays in the box with the reason, and goes in once it is shorter", async () => {
  const { core, user } = await launch();
  const box = await screen.findByRole<HTMLInputElement>("combobox", { name: "Add a title" });
  const [fits, over] = ["𝒜".repeat(100), "b".repeat(101)];
  await user.click(box);
  await user.paste(`Baker,${over},${fits},plat`);
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Cook", "Baker", fits]));
  expect(box.value).toBe(`${over},plat`);
  expect(screen.getByRole("alert").textContent).toBe("An entry can have 100 characters at most. Shorten this one to add it.");
  expect(box.getAttribute("aria-invalid")).toBe("true");

  await user.click(await screen.findByRole("option", { name: "Platform Engineer" }));
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Cook", "Baker", fits, "Platform Engineer"]));
  expect(box.value).toBe(over);
  await user.type(box, "{Enter}");
  await user.tab();
  expect([box.value, options()]).toEqual([over, []]);
  expect(core.wanted.prefs().titles).toHaveLength(4);

  await user.type(box, "{Backspace}");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(box.getAttribute("aria-invalid")).toBe("false");
  await user.type(box, "{Enter}");
  await vi.waitFor(() => expect(core.wanted.prefs().titles?.at(-1)).toBe("b".repeat(100)));
  expect(box.value).toBe("");
});

test("a title of 1 letter stays in the box with the reason once the user is done with it", async () => {
  const { core, user } = await launch();
  const box = await screen.findByRole<HTMLInputElement>("combobox", { name: "Add a title" });
  const reason = "Type at least 2 letters.";
  await user.type(box, "x");
  expect([screen.queryByRole("alert"), options()]).toEqual([null, []]);
  await user.tab();
  expect([box.value, screen.getByRole("alert").textContent, box.getAttribute("aria-invalid")]).toEqual(["x", reason, "true"]);
  await user.type(box, "{Backspace}");
  expect(screen.queryByRole("alert")).toBeNull();
  await user.type(box, "q{Enter}");
  expect([box.value, screen.getByRole("alert").textContent]).toEqual(["q", reason]);
  expect(saved(core)).toEqual([]);

  await user.type(box, "a{Enter}");
  await vi.waitFor(() => expect(saved(core)).toEqual([{ titles: ["Cook", "qa"] }]));
  expect([box.value, screen.queryByRole("alert")]).toEqual(["", null]);
  await user.click(box);
  await user.paste("Baker,z,");
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Cook", "qa", "Baker"]));
  expect([box.value, screen.getByRole("alert").textContent]).toEqual(["z,", reason]);
});

test("a place or a company over 100 characters is not cut either, and stays with the reason", async () => {
  const { core, user } = await launch(fakeCore({ prefs: { titles: ["Cook"], places: [] } }));
  await user.click(await screen.findByText("More filters: how fresh, companies and words to skip"));
  for (const name of ["Add a city, region or Remote", "Add a company"]) {
    await user.click(field(name));
    await user.paste("c".repeat(101));
    await user.keyboard("{Enter}");
    expect([field(name).value.length, options()]).toEqual([101, []]);
  }
  expect(screen.getAllByRole("alert")).toHaveLength(2);
  expect(saved(core)).toEqual([]);
});

test("a comma that an input method is still writing waits for the end of the word", async () => {
  const { core } = await launch();
  const box = await screen.findByRole("combobox", { name: "Add a title" });
  fireEvent.input(box, { target: { value: "エンジニア、" }, isComposing: true });
  expect(field("Add a title").value).toBe("エンジニア、");
  expect(saved(core)).toEqual([]);
  fireEvent.keyDown(box, { key: "Enter" });
  await vi.waitFor(() => expect(saved(core)).toEqual([{ titles: ["Cook", "エンジニア"] }]));
});

test("a title left in the box is added, also when the user leaves it to remove another one", async () => {
  const { core, user } = await launch();
  await user.type(await screen.findByRole("combobox", { name: "Add a title" }), "Forward Deployed Engineer");
  await user.tab();
  await vi.waitFor(() => expect(saved(core)).toEqual([{ titles: ["Cook", "Forward Deployed Engineer"] }]));
  expect([field("Add a title").value, options()]).toEqual(["", []]);

  await user.type(field("Add a title"), "Baker");
  await user.click(screen.getByRole("button", { name: "Remove Cook" }));
  await vi.waitFor(() => expect(core.wanted.prefs().titles).toEqual(["Forward Deployed Engineer", "Baker"]));
});

test("a half typed title stays in the box when the user looks at another window", async () => {
  const { core, user } = await launch();
  const box = await screen.findByRole("combobox", { name: "Add a title" });
  await user.type(box, "Forw");
  await vi.waitFor(() => expect(options()).toHaveLength(1));
  fireEvent.focusOut(box);
  await vi.waitFor(() => expect(options()).toEqual([]));
  expect(field("Add a title").value).toBe("Forw");
  expect(saved(core)).toEqual([]);
});

test("a place left in the box waits for the user's pick, because the text alone names no place on the map", async () => {
  const { core, user } = await launch(fakeCore({ prefs: { titles: ["Cook"], places: [] } }));
  await user.type(await screen.findByRole("combobox", { name: "Add a city, region or Remote" }), "berlin");
  await vi.waitFor(() => expect(options()).toHaveLength(3));
  await user.tab();
  expect([field("Add a city, region or Remote").value, options()]).toEqual(["berlin", []]);
  expect(saved(core)).toEqual([]);
});

test("the titles that came from the resume are counted beside the name of the box", async () => {
  const suggested = { titles: ["Cook", "Baker", "Chef"], is_old: false };
  const { user } = await launch(fakeCore({ prefs: { titles: ["cook", "Pilot", "Baker"], suggested } }));
  expect(await screen.findByText("2 suggested from your resume")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Remove cook" }));
  await user.click(screen.getByRole("button", { name: "Remove Baker" }));
  await vi.waitFor(() => expect(screen.queryByText(/^\d+ suggested from your resume$/)).toBeNull());
});

test("R4.10: the places start as the user's country, follow a new one, and stop once the user picks", async () => {
  const { core, user } = await launch(fakeCore({ settings: { country: "IN" }, prefs: { titles: ["Cook"] } }));
  const chips = (): string[] => within(screen.getByRole("list", { name: "Places" })).queryAllByRole("listitem").map((chip) => chip.textContent);
  await vi.waitFor(() => expect(chips()).toEqual(["India"]));
  await user.click(screen.getByRole("button", { name: "General" }));
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "Germany");
  await user.click(screen.getByRole("button", { name: "Job search" }));
  await vi.waitFor(() => expect(chips()).toEqual(["Germany"]));
  expect(saved(core)).toEqual([]);

  await user.click(screen.getByRole("button", { name: "Remove Germany" }));
  await vi.waitFor(() => expect(saved(core)).toEqual([{ places: [] }]));
  expect(await screen.findByText("With no place here, every place counts.")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "General" }));
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "India");
  await user.click(screen.getByRole("button", { name: "Job search" }));
  await vi.waitFor(() => expect(core.sent.filter(({ name }) => ["settings.update", "prefs.get"].includes(name)).at(-1)?.name).toBe("prefs.get"));
  expect(screen.getByText("With no place here, every place counts.")).toBeTruthy();
});

test("a provider connected in Settings starts the 1 call for a kept resume, and Job search shows its titles and cost", async () => {
  const resume: Resume = { markdown: "# Asha", version: 1, source_format: "md", source_filename: "asha.md", updated_at: 0, warnings: [] };
  const { core, user } = await launch(fakeCore({ resume, prefs: { titles: ["Cook"] } }));
  expect(core.wanted.calls()).toBe(0);
  await user.click(screen.getByRole("button", { name: "AI models" }));
  await user.click(await screen.findByRole("button", { name: "Add a key, OpenRouter" }));
  await user.type(screen.getByLabelText("API key"), "sk-test-key-WXYZ");
  await user.click(screen.getByRole("button", { name: "Check key" }));
  await vi.waitFor(() => expect(core.wanted.calls()).toBe(1));
  await user.click(screen.getByRole("button", { name: "Job search" }));
  expect(await screen.findByRole("button", { name: "Add Backend Engineer" })).toBeTruthy();
  expect(screen.getByText("open/small read your resume. The call cost $0.0042, as the provider reports it.")).toBeTruthy();
});

test("remote work is found by its name in the app's language", async () => {
  const { core, user } = await launch(fakeCore({ settings: { language: "de" }, prefs: { titles: ["Cook"], places: [] } }));
  await user.type(await screen.findByRole("combobox", { name: "Stadt, Region oder Homeoffice hinzufügen" }), "home{Enter}");
  await vi.waitFor(() => expect(core.wanted.prefs().places).toEqual([{ geonames_id: null, label: "Remote", kind: "remote" }]));
  expect(screen.getByRole("button", { name: "Homeoffice entfernen" })).toBeTruthy();
});

test("Escape closes the list, a title already there is not offered again, and a lookup that fails says why", async () => {
  const { core, user } = await launch(fakeCore({ prefs: { titles: ["Platform Engineer"] } }));
  await user.type(await screen.findByRole("combobox", { name: "Add a title" }), "platform");
  await vi.waitFor(() => expect(options()).toEqual(["Add “platform” as you typed it", "Platform Software Engineer"]));
  await user.keyboard("{Escape}");
  expect(options()).toEqual([]);
  await user.type(field("Add a title"), " engineer{Enter}");
  expect(saved(core)).toEqual([]);

  core.refusals.set("titles.suggest", { code: "store_failed", detail: "disk full" });
  await user.type(field("Add a title"), "xy");
  expect((await screen.findByRole("alert")).textContent).toBe("The app could not read or save your data.");
});

test.each([
  ["Settings", "done", "text-ink"],
  ["onboarding", "wanted", "text-accText"],
] as const)("ui.md section 3.2: in %s a chosen chip has the tone of its board", async (_place, step, tone) => {
  mockIPC(fakeCore({ step, prefs: { titles: ["Cook"], workplaces: ["remote"], freshness_days: null } }).answer);
  fakeDisplay();
  await openPage();
  if (step === "done") {
    const user = userEvent.setup();
    await openSettings(user);
    await user.click(screen.getByRole("button", { name: "Job search" }));
  }
  const tones = (name: string): string[] => [...screen.getByRole("button", { name }).classList].filter((style) => /^text-[a-z]/i.test(style));
  await screen.findByRole("button", { name: "Remote" });
  expect([tones("Remote"), tones("Any"), tones("On-site")]).toEqual([[tone], [tone], ["text-ink2"]]);
});

test("the last title, workplace and job type stay, each with its reason", async () => {
  const { core, user } = await launch(fakeCore({ prefs: { titles: ["Cook"], workplaces: ["remote"], job_types: ["contract"] } }));
  const remove = await screen.findByRole<HTMLButtonElement>("button", { name: "Remove Cook" });
  expect([remove.disabled, remove.title]).toEqual([true, "Your job search needs at least 1 job title."]);
  expect(screen.getByText("Your job search needs at least 1 job title.")).toBeTruthy();
  const remote = screen.getByRole<HTMLButtonElement>("button", { name: "Remote" });
  expect([remote.disabled, remote.title]).toEqual([true, "At least 1 stays on."]);
  const contract = screen.getByRole<HTMLInputElement>("switch", { name: "Contract" });
  expect([contract.disabled, contract.title]).toEqual([true, "At least 1 stays on."]);

  await user.click(screen.getByRole("button", { name: "On-site" }));
  await user.click(screen.getByRole("switch", { name: "Full time" }));
  await vi.waitFor(() => expect(saved(core)).toEqual([{ workplaces: ["remote", "onsite"] }, { job_types: ["full_time", "contract"] }]));
  expect(remote.disabled).toBe(false);
});

test("R4.11: the pay reads as the user's country writes it, keeps its currency when the country changes, and a wrong amount saves nothing", async () => {
  const { core, user } = await launch(fakeCore({ settings: { country: "IN" }, prefs: { titles: ["Cook"] } }));
  const amount = await screen.findByRole("textbox", { name: "Lowest pay a year" });
  await user.type(amount, "30,00,000{Enter}");
  await vi.waitFor(() => expect(saved(core)).toEqual([{ pay_floor: { amount: 3_000_000, currency: "INR" } }]));
  await vi.waitFor(() => expect(screen.getByRole<HTMLInputElement>("textbox", { name: "Lowest pay a year" }).value).toBe("30,00,000"));

  await user.clear(screen.getByRole("textbox", { name: "Lowest pay a year" }));
  await user.type(screen.getByRole("textbox", { name: "Lowest pay a year" }), "60k{Enter}");
  expect((await screen.findByRole("alert")).textContent).toBe("Type a whole number, such as 60,000.");
  expect(saved(core)).toHaveLength(1);

  await user.click(screen.getByRole("button", { name: "General" }));
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "Germany");
  await vi.waitFor(() => expect(core.settings().country).toBe("DE"));
  await user.click(screen.getByRole("button", { name: "Job search" }));
  await vi.waitFor(() => expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Currency" }).value).toBe("INR"));
  await user.selectOptions(screen.getByRole("combobox", { name: "Currency" }), "EUR");
  await vi.waitFor(() => expect(core.wanted.prefs().pay_floor).toEqual({ amount: 3_000_000, currency: "EUR" }));
});

test("a country changed before any pay was typed changes the currency on offer", async () => {
  const { user } = await launch();
  await vi.waitFor(() => expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Currency" }).value).toBe("USD"));
  await user.click(screen.getByRole("button", { name: "General" }));
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "India");
  await user.click(screen.getByRole("button", { name: "Job search" }));
  await vi.waitFor(() => expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Currency" }).value).toBe("INR"));
});

test("R4.12: Job search opened while the core still keeps a new country turns to that country's place and currency", async () => {
  const { core, user } = await launch(fakeCore({ settings: { country: "IN" }, prefs: { titles: ["Cook"] } }));
  const shown = (): string[] => [
    ...within(screen.getByRole("list", { name: "Places" })).queryAllByRole("listitem").map((chip) => chip.textContent),
    screen.getByRole<HTMLSelectElement>("combobox", { name: "Currency" }).value,
  ];
  await vi.waitFor(() => expect(shown()).toEqual(["India", "INR"]));
  const keep = hold(core, "settings.update");
  await user.click(screen.getByRole("button", { name: "General" }));
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "Germany");
  await user.click(screen.getByRole("button", { name: "Job search" }));
  await vi.waitFor(() => expect(core.sent.filter(({ name }) => name === "prefs.get")).toHaveLength(2));
  expect(shown()).toEqual(["India", "INR"]);
  keep();
  await vi.waitFor(() => expect(shown()).toEqual(["Germany", "EUR"]));
  expect(saved(core)).toEqual([]);
});

test.each<[string, number | null | undefined]>([
  ["", null],
  ["  ", null],
  ["60000", 60_000],
  ["60,000", 60_000],
  ["1.250.000", 1_250_000],
  ["30,00,000", 3_000_000],
  ["1 250 000", 1_250_000],
  ["1’250’000", 1_250_000],
  ["٦٠٬٠٠٠", 60_000],
  ["६०,०००", 60_000],
  ["60.5", undefined],
  ["85000.50", undefined],
  ["1,250.000", undefined],
  ["60k", undefined],
  ["-5", undefined],
  ["0", undefined],
  ["2000000001", undefined],
  ["<b>1</b>", undefined],
])("the pay %j reads as %s", (text, amount) => {
  expect(amountOf(text)).toBe(amount);
});

test.each(["en", "de", "es", "fr", "hi", "it", "ja", "nl", "pl", "pt", "ru", "zh", "ar"] as const)("an amount written in %s reads back as itself", (language) => {
  for (const country of [null, "IN", "DE", "CH", "US"]) {
    const { settings } = fakeCore({ settings: { language, country } });
    for (const amount of [950, 60_000, 3_000_000, 2_000_000_000]) {
      expect(amountOf(amountWords(settings(), amount))).toBe(amount);
    }
  }
});

test.each([
  [false, "If the plan is used up, the app stops the call, and a part of it can still cost extra."],
  [true, "It costs extra only if the plan is used up."],
])("the button that asks a plan's model for titles says when the call costs extra, with paid extra usage allowed: %s", async (extra_usage_allowed, words) => {
  const core = fakeCore({ settings: { extra_usage_allowed }, prefs: { titles: ["Cook"], suggested: { titles: ["Cook", "Baker"], is_old: true } } });
  core.models.plans.set("claude", { state: "signed_in" });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  await launch(core);
  expect(await screen.findByText(`This is 1 call to your AI model. This call uses your plan. ${words}`)).toBeTruthy();
});

test("a resume saved after the suggestion offers a new one with its cost, and a tap adds a suggested title", async () => {
  const { core, user } = await launch(fakeCore({ prefs: { titles: ["Cook"], suggested: { titles: ["Cook", "Baker"], is_old: true } } }));
  expect(await screen.findByText("Your resume changed after these suggestions.")).toBeTruthy();
  expect(screen.getByText("This is 1 call to your AI model. On a plan, this call costs extra only if the plan is used up. If you pay for each call, it likely costs less than 2 cents.")).toBeTruthy();
  const suggested = within(screen.getByRole("list", { name: "Suggested from your resume" }));
  expect(suggested.getAllByRole("button").map((chip) => chip.getAttribute("aria-label"))).toEqual(["Add Baker"]);
  await user.click(suggested.getByRole("button"));
  await vi.waitFor(() => expect(saved(core)).toEqual([{ titles: ["Cook", "Baker"] }]));
  expect(core.sent.filter(({ name }) => name === "titles.from_resume")).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Suggest again" }));
  expect(await screen.findByRole("button", { name: "Add Site Reliability Engineer" })).toBeTruthy();
  expect(core.wanted.prefs().titles).toEqual(["Cook", "Baker"]);
});

test.each([
  ["extra_usage", 0.42, "Your plan is used up, so this call was paid extra usage. The call cost $0.42, as the provider reports it."],
  ["extra_usage", null, "Your plan is used up, so this call was paid extra usage. The cost of the call is not known."],
  ["plan", 0, "Your plan covers the call."],
] as const)("titles whose call ended as %s at %j say what it cost", async (cost_source, cost_usd, words) => {
  const titles_call = { state: "succeeded", error_code: null, model: "claude-opus-5-5", cost_usd, cost_source, waits_for: null } as const;
  await launch(fakeCore({ prefs: { titles: ["Cook"], suggested: { titles: ["Baker"], is_old: false }, titles_call } }));
  expect(await screen.findByText(`claude-opus-5-5 read your resume. ${words}`)).toBeTruthy();
});

test("titles that failed name the call and its cost beside Try again", async () => {
  const titles_call = { state: "failed", error_code: "timeout", model: null, cost_usd: null, cost_source: null, waits_for: null } as const;
  const core = fakeCore({ prefs: { titles: ["Cook"], titles_call } });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openai", key: "sk-test-key-WXYZ" } });
  await launch(core);
  const cost = "Try againThis is 1 call to your AI model. This call likely costs less than 2 cents.";
  await vi.waitFor(() => expect(screen.getByRole("alert").textContent).toContain(cost));
});

test("More filters keeps how fresh, and the companies and the words to skip", async () => {
  const { core, user } = await launch();
  await user.click(await screen.findByText("More filters: how fresh, companies and words to skip"));
  await user.click(screen.getByRole("button", { name: "7 days" }));
  await user.type(field("Add a company"), "Acme, Inc.");
  await user.type(field("Add a word"), "<script>{Enter}");
  await vi.waitFor(() => expect(saved(core)).toEqual([{ freshness_days: 7 }, { exclude_companies: ["Acme, Inc."] }, { exclude_keywords: ["<script>"] }]));
  expect(document.querySelector("script[src]")?.closest("#root") ?? null).toBeNull();
  await user.click(screen.getByRole("button", { name: "Remove Acme, Inc." }));
  await vi.waitFor(() => expect(core.wanted.prefs().exclude_companies).toEqual([]));
  expect(document.activeElement).toBe(field("Add a company"));
});

test("a refused change goes back to what the core kept, and preferences that did not open say so", async () => {
  const core = fakeCore({ prefs: { titles: ["Cook"] } });
  core.refusals.set("prefs.get", { code: "store_failed", detail: "disk full" });
  const { user } = await launch(core);
  expect((await screen.findByRole("alert")).textContent).toContain("Your job search did not open");
  core.refusals.clear();
  await user.click(screen.getByRole("button", { name: "Try again" }));
  core.refusals.set("prefs.save", { code: "invalid_input", detail: "no" });
  await user.type(await screen.findByRole("combobox", { name: "Add a title" }), "data{Enter}");
  expect((await screen.findByRole("alert")).textContent).toContain("Your job search did not save");
  await vi.waitFor(() => expect(within(screen.getByRole("list", { name: "Job titles" })).getAllByRole("listitem")).toHaveLength(1));
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on Job search in %s", async (language) => {
  const { user } = await launch(fakeCore({ settings: { language }, prefs: { titles: ["Cook"], suggested: { titles: ["Baker"], is_old: true } } }));
  await vi.waitFor(() => expect(document.querySelector("details")).not.toBeNull());
  expect(await violations()).toEqual([]);
  await user.click(document.querySelector("summary") as HTMLElement);
  await user.type(screen.getAllByRole("combobox")[0] as HTMLElement, "plat");
  await screen.findByRole("listbox");
  expect(await violations()).toEqual([]);
});

test("a call for titles that waits says what for and when it goes out, and offers no second call", async () => {
  const until = new Date(2026, 11, 26).getTime();
  const waits_for = { reason: "rate_limited", provider: "openrouter", model: null, detail: "429", until, waiting: 1 } as const;
  await launch(fakeCore({ prefs: { titles: ["Cook"], titles_call: { state: "waiting", error_code: null, model: null, cost_usd: null, cost_source: null, waits_for } } }));
  expect(await screen.findByText("The AI provider got too many requests at once. Next try: Dec 26, 12:00 AM.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Suggest titles from my resume" })).toBeNull();
});

const scanned = { id: "scan-1", kind: "scan", state: "succeeded", requested_by: "user", created_at: 0, started_at: 1_000, finished_at: 445_000, progress: null, progress_note: null, error_code: null, retried_as: null, application_id: null, contact_id: null, job_id: null };
const read = { read: 19, new_jobs: 23, unread: [], read_none: false, not_wanted: 0, is_search_old: false, empty_titles: [] };
const nine = new Date(2026, 11, 28, 9, 0).getTime();

test("R5.20: the user picks how often the app looks for jobs, and the screen says when the next scan is and what the last one did", async () => {
  const core = fakeCore({ prefs: { titles: ["Cook"] } });
  core.answers.set("operations.list", { operations: [scanned], total: 1 });
  core.answers.set("sources.list", { sources: [], job_boards: [], turned_off: [], company_systems: 0, missing: [], last_scan: read, scan_every: "day", next_scan_at: nine });
  const { user } = await launch(core);
  const picks = await screen.findByRole("radiogroup", { name: "Look for new jobs" });
  expect(within(picks).getAllByRole("radio").map((radio) => radio.parentElement?.textContent)).toEqual(["Every hour", "Every 4 hours", "Every day", "On app open", "Never"]);
  expect(within(picks).getByRole<HTMLInputElement>("radio", { name: "Every day" }).checked).toBe(true);
  expect(await screen.findByText("Next scan: Dec 28, 9:00 AM. The last scan read 19 sources in 7 minutes 24 seconds. New jobs: 23.")).toBeTruthy();

  core.answers.set("sources.list", { sources: [], job_boards: [], turned_off: [], company_systems: 0, missing: [], last_scan: read, scan_every: "off", next_scan_at: null });
  await user.click(within(picks).getByRole("radio", { name: "Never" }));
  expect(await screen.findByText(/^The next scan starts when you press Scan now\. The last scan read 19/)).toBeTruthy();
  expect(saved(core)).toEqual([{ scan_every: "off" }]);
  expect(within(picks).getByRole<HTMLInputElement>("radio", { name: "Never" }).checked).toBe(true);
});

test("R5.20: before the first scan the row says only when the next one is", async () => {
  const core = fakeCore({ prefs: { titles: ["Cook"], scan_every: "app_open" } });
  await launch(core);
  expect(await screen.findByText("The next scan starts when you open the app.")).toBeTruthy();
});

test("R5.20: while a scan runs the row says so", async () => {
  const core = fakeCore({ prefs: { titles: ["Cook"] } });
  core.answers.set("operations.list", { operations: [{ ...scanned, state: "running", finished_at: null }], total: 1 });
  await launch(core);
  expect(await screen.findByText("Scanning")).toBeTruthy();
});
