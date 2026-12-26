/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type Resume, type Routes } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";

const resume: Resume = { markdown: "# Asha Raman", version: 1, source_format: "md", source_filename: "asha.md", updated_at: 0, warnings: [] };
/** The plans that only a command-line tool can use. */
const unsupported = [
  ["claude", "Claude Code"],
  ["codex", "Codex on your ChatGPT plan"],
  ["agy", "Gemini"],
  ["grok", "Grok"],
] as const;

async function launch(core: FakeCore): Promise<UserEvent> {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  return userEvent.setup();
}

/** Opens the step of the AI model. */
async function step() {
  const core = fakeCore({ step: "model" });
  const user = await launch(core);
  await heading("AI model");
  return { core, user };
}

async function settings(core: FakeCore): Promise<UserEvent> {
  const user = await launch(core);
  await openSettings(user);
  await user.click(screen.getByRole("button", { name: "AI models" }));
  await screen.findByRole("list", { name: "Providers" });
  return user;
}

function heading(name: string): Promise<HTMLElement> {
  return screen.findByRole("heading", { level: 2, name });
}

async function press(user: UserEvent, name: string | RegExp): Promise<void> {
  await user.click(await screen.findByRole("button", { name }));
}

function asked(core: FakeCore, name: string): unknown[] {
  return core.sent.filter((call) => call.name === name).map(({ input }) => input);
}

/** The names in each row, from the top: a company and then its ways to connect, or the only way. */
function companies(): (string | null)[][] {
  return [...screen.getByRole("list", { name: "Providers" }).children].map((row) => [...row.querySelectorAll(".text-\\[14px\\]")].map((name) => name.textContent));
}

function row(name: string): HTMLElement {
  const found = within(screen.getByRole("list", { name: "Providers" })).getByText(name).closest("li");
  if (!found) throw new Error(`${name} is in no row`);
  return found;
}

function radio(name: string): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("radio", { name });
}

/** The row of the AI model in the card, as its parts. */
function modelRow(): string[] {
  const list = screen.getByRole("list", { name: /^Set up your job search/ });
  return [...(list.children[1]?.firstElementChild?.children ?? [])].map((part) => part.textContent).filter((text) => text !== "");
}

async function addKey(user: UserEvent, key = "sk-test-key-WXYZ"): Promise<void> {
  await user.type(await screen.findByLabelText("API key"), key);
  await press(user, "Check key");
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  history.replaceState(null, "", "/");
});

test.each(["onboarding", "Settings"])("in %s, each company shows every way to connect it with no press, its plan before its key", async (place) => {
  const core = fakeCore(place === "Settings" ? {} : { step: "model" });
  await (place === "Settings" ? settings(core) : launch(core));
  await screen.findByRole("list", { name: "Providers" });
  expect(companies()).toEqual([
    ["Anthropic", "Claude Code", "API key"],
    ["OpenAI", "Codex on your ChatGPT plan", "API key"],
    ["Google", "Gemini", "API key"],
    ["xAI", "Grok", "API key"],
    ["Z.ai", "Z.ai Coding Plan", "API key"],
    ["OpenRouter"],
    ["OpenCode"],
    ["A model on this computer"],
  ]);
  expect(within(screen.getByRole("list", { name: "Anthropic" })).getAllByRole("listitem")).toHaveLength(2);
});

test("a way that is not ready says in its row what is missing, and never that it is ready", async () => {
  await settings(fakeCore());
  expect(row("Z.ai Coding Plan").textContent).toBe("Z.ai Coding PlanNo key yet. Your plan covers each call.Not set upAdd a key");
  expect(row("OpenRouter").textContent).toBe("OOpenRouterNo key yet. You pay for each call.Not set upAdd a key");
  expect(row("A model on this computer").textContent).toBe("A model on this computerNo address yet. It uses no key.Not set upSet up");
  expect(within(screen.getByRole("list", { name: "Providers" })).queryByText("Ready")).toBeNull();
});

test.each([
  ...unsupported.map((plan) => ["onboarding", ...plan] as const),
  ...unsupported.map((plan) => ["Settings", ...plan] as const),
])("in %s, the plan of %s says that the app can't use it yet, and nothing starts its tool", async (place, _, name) => {
  const core = fakeCore(place === "Settings" ? {} : { step: "model" });
  await (place === "Settings" ? settings(core) : launch(core));
  await screen.findByRole("list", { name: "Providers" });
  const reason = "The app can't use this plan yet. Use an API key instead.";
  expect(row(name).textContent).toBe(`${name}${reason}Not supported yet`);
  expect(within(row(name)).queryAllByRole("button")).toEqual([]);
  expect(within(row(name)).queryAllByRole<HTMLInputElement>("radio").filter(({ disabled }) => !disabled)).toEqual([]);
  expect(asked(core, "llm.subscriptions.check")).toEqual([]);
});

test("with no plan and no key the step says what works now, and goes on without a model", async () => {
  const { core, user } = await step();
  expect(await screen.findByText(/^Works now: finding jobs\./)).toBeTruthy();
  expect(screen.getAllByRole("radio").every((each) => !(each as HTMLInputElement).checked)).toBe(true);
  await press(user, "Start without AI");
  await heading("Your resume");
  expect(asked(core, "llm.providers.connect")).toEqual([]);
});

test("a key with no work is never the app's own pick", async () => {
  const core = fakeCore({ step: "model" });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  for (const { kind } of (core.models.run("llm.routes.get", {}) as Routes).routes) {
    await core.answer("dispatch", { name: "llm.routes.set", input: { kind, provider: null } });
  }
  await launch(core);
  await screen.findByRole("button", { name: "Remove, OpenRouter" });
  expect(radio("OpenRouter").checked).toBe(false);
  expect(radio("OpenRouter").disabled).toBe(false);
});

test("a refused key is no model: the button stays, the row asks for a new key, and a good one goes on", async () => {
  const { core, user } = await step();
  core.models.verdicts.set("openrouter", "waits");
  await press(user, "Add a key, OpenRouter");
  await addKey(user);
  await vi.waitFor(() => expect(row("OpenRouter").textContent).toContain("Testing"));
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Continue with OpenRouter" }).disabled).toBe(true);
  await emit(eventChannel, core.models.end("openrouter", "auth_failed"));
  expect((await screen.findByRole("alert")).textContent).toContain("OpenRouter refused this key.");
  expect(screen.queryByRole("button", { name: /^Continue/ })).toBeNull();
  expect(radio("OpenRouter").disabled).toBe(true);

  core.models.verdicts.clear();
  await addKey(user, "sk-test-the-second-key");
  await press(user, "Continue with OpenRouter");
  await heading("Your resume");
  expect(modelRow()).toEqual(["AI model", "OpenRouter", "Change"]);
});

test("a new key goes to the address that the provider has, also where the step shows no address", async () => {
  const core = fakeCore({ step: "model" });
  const base_url = "https://gateway.example/v1";
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ", base_url } });
  core.models.refuse("openrouter");
  const user = await launch(core);
  await addKey(user, "sk-test-the-second-key");
  await screen.findByRole("button", { name: "Continue with OpenRouter" });
  expect(asked(core, "llm.providers.connect").at(-1)).toEqual({ provider: "openrouter", key: "sk-test-the-second-key", base_url });
});

test("a user who goes on with a refused key gets a row that says so, and not a finished step", async () => {
  const { core, user } = await step();
  core.models.verdicts.set("openrouter", "auth_failed");
  await press(user, "Add a key, OpenRouter");
  await addKey(user);
  await screen.findByRole("alert");
  await press(user, "Start without AI");
  await heading("Your resume");
  expect(modelRow()).toEqual(["AI model", "OpenRouter refused this key.", "Paste a new key"]);
  await screen.findByRole("heading", { level: 1, name: "Set up your job search. 1 of 4 ready." });
});

test("a key that the call for titles finds refused stops counting, and its message leads to the field for a new one", async () => {
  const core = fakeCore({ step: "wanted", resume });
  core.wanted.hold();
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  const user = await launch(core);
  await heading("What you want");
  await vi.waitFor(() => expect(modelRow()).toEqual(["AI model", "OpenRouter", "Change"]));

  core.models.refuse("openrouter");
  await emit(eventChannel, core.wanted.end("auth_failed"));
  await vi.waitFor(() => expect(modelRow()).toEqual(["AI model", "OpenRouter refused this key.", "Paste a new key"]));
  await user.click(within(await screen.findByRole("alert")).getByRole("button", { name: "Paste a new key" }));
  await heading("AI model");
  await addKey(user, "sk-test-the-second-key");
  await press(user, "Continue with OpenRouter");
  await heading("What you want");
  expect(modelRow()).toEqual(["AI model", "OpenRouter", "Change"]);
  expect(await screen.findByRole("button", { name: "Try again" })).toBeTruthy();
});

test("in Settings, Job search leads from a refused key to the field for a new one, and then asks again", async () => {
  const core = fakeCore({ resume, prefs: { titles: ["Cook"] } });
  core.wanted.hold();
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  core.models.refuse("openrouter");
  const user = await launch(core);
  await openSettings(user);
  await press(user, "Job search");
  await emit(eventChannel, core.wanted.end("auth_failed"));
  const alert = await screen.findByRole("alert");
  await user.click(await within(alert).findByRole("button", { name: "Paste a new key" }));
  await addKey(user, "sk-test-the-second-key");
  await vi.waitFor(() => expect(row("OpenRouter").textContent).toContain("Ready"));
  await press(user, "Job search");
  expect(within(await screen.findByRole("alert")).getByRole("button", { name: "Try again" })).toBeTruthy();
});

test.each([
  ["the first", {}, []],
  ["the second", { openrouter: "sk-test-key-WXYZ" }, [{ provider: "local", model: "llama" }]],
])("a model on this computer gets the work by the name that it answered with, as %s provider", async (_, connected, set) => {
  const { core, user } = await step();
  for (const [provider, key] of Object.entries(connected)) core.models.run("llm.providers.connect", { provider, key });
  await press(user, "Set up, A model on this computer");
  await user.type(screen.getByLabelText("Address"), "http://localhost:1234/v1");
  await press(user, "Test");
  await press(user, "Continue with A model on this computer");
  await heading("Your resume");
  expect(asked(core, "llm.routes.set_all")).toEqual(set);
  const { routes } = core.models.run("llm.routes.get", {}) as Routes;
  expect(new Set(routes.map(({ provider, model }) => `${provider} ${model}`))).toEqual(new Set(["local llama"]));
});

const connecting = "When you connect a provider, its model reads your resume 1 time to suggest job titles.";
const working = "When you give a model your work, it reads your resume 1 time to suggest job titles.";
const paid = "This call likely costs less than 2 cents.";
const covered = "This call uses your plan. It costs extra only if the plan is used up and you turned on paid extra usage.";
const free = "This call costs nothing.";

async function keyForm(user: UserEvent, name: string): Promise<string> {
  await press(user, `Add a key, ${name}`);
  return (await screen.findByRole("form", { name })).textContent;
}

test("in Settings, the form of the first provider names the call that reads the resume and its likely cost before the call goes out", async () => {
  const core = fakeCore({ resume });
  const user = await settings(core);
  expect(document.body.textContent).not.toContain(working);
  expect(await keyForm(user, "OpenRouter")).toContain(`${connecting} ${paid}`);
  expect(row("Z.ai Coding Plan").textContent).toContain("Your plan covers each call.");
  const form = await keyForm(user, "Z.ai Coding Plan");
  expect(form).toContain(`The check is 1 small call. ${covered}`);
  expect(form).toContain(`${connecting} ${covered}`);
  expect(core.wanted.calls()).toBe(0);

  expect(await keyForm(user, "OpenRouter")).toContain("The check is 1 small call. This call costs a fraction of a cent.");
  await addKey(user);
  await vi.waitFor(() => expect(core.wanted.calls()).toBe(1));
  expect(await keyForm(user, "OpenCode")).not.toContain(connecting);
  await press(user, "Remove, OpenRouter");
  await vi.waitFor(() => expect(row("OpenRouter").textContent).toContain("You pay for each call."));
  expect(await keyForm(user, "OpenRouter")).not.toContain(connecting);
  expect(core.wanted.calls()).toBe(1);
});

test("the row for reading a resume says what the pick of a model starts, until a model has read it", async () => {
  const core = fakeCore({ resume });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "local", base_url: "http://localhost:1234/v1" } });
  const user = await settings(core);
  const menu = await screen.findByRole("combobox", { name: "Reading your resume, model" });
  expect(menu.closest("li")?.textContent).toContain(`${working} ${free}`);
  expect(screen.getByRole("combobox", { name: "Scoring jobs, model" }).closest("li")?.textContent).not.toContain(working);
  await user.selectOptions(menu, "llama");
  await vi.waitFor(() => expect(core.wanted.calls()).toBe(1));
  await vi.waitFor(() => expect(menu.closest("li")?.textContent).not.toContain(working));
});

test("Test says that it makes 1 small call and what that costs, until its answer names the cost", async () => {
  const core = fakeCore();
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "zai-coding", key: "sk-test-key-WXYZ" } });
  const user = await settings(core);
  await screen.findByRole("button", { name: "Test, OpenRouter" });
  expect(row("OpenRouter").textContent).toContain("Test makes 1 small call. This call costs a fraction of a cent.");
  expect(row("Z.ai Coding Plan").textContent).toContain(`Test makes 1 small call. ${covered}`);
  await press(user, "Test, Z.ai Coding Plan");
  await vi.waitFor(() => expect(row("Z.ai Coding Plan").textContent).toContain("glm-small answered in"));
  expect(row("Z.ai Coding Plan").textContent).not.toContain("Test makes 1 small call.");
});

test("a key that the core refuses says so, also once the user opened another form", async () => {
  const core = fakeCore();
  const user = await settings(core);
  await press(user, "Add a key, OpenRouter");
  let answer = (): void => undefined;
  core.holds.set("llm.providers.connect", new Promise((done) => (answer = done)));
  core.refusals.set("llm.providers.connect", { code: "keychain_unavailable", detail: "locked" });
  await addKey(user);
  await press(user, "Add a key, OpenCode");
  answer();
  expect((await screen.findByRole("alert")).textContent).toContain("keychain_unavailable");
  expect(screen.getByRole("form", { name: "OpenCode" }).textContent).not.toContain("The key did not save");
});

test("the address of a company hides under Advanced in Settings, and is not in onboarding", async () => {
  const user = await settings(fakeCore());
  await press(user, "Add a key, OpenRouter");
  expect(screen.getByText("Advanced").closest("details")?.open).toBe(false);
  await openPage();
  const { user: other } = await step();
  await press(other, "Add a key, OpenRouter");
  expect(screen.queryByText("Advanced")).toBeNull();
  expect(screen.queryByLabelText("Address")).toBeNull();
});

test("axe finds no violation in the step with a refused key", async () => {
  const { core, user } = await step();
  await screen.findByRole("list", { name: "Providers" });
  expect(await violations()).toEqual([]);
  core.models.verdicts.set("openrouter", "auth_failed");
  await press(user, "Add a key, OpenRouter");
  await addKey(user);
  await screen.findByRole("alert");
  expect(await violations()).toEqual([]);
});
