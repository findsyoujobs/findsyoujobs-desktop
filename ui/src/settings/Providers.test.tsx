/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type ErrorCode, type Provider, type Resume, type Routes, type Subscription } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";

const resume: Resume = { markdown: "# Asha Raman", version: 1, source_format: "md", source_filename: "asha.md", updated_at: 0, warnings: [] };
const asha: Partial<Subscription> = { state: "signed_in", account: "asha@example.com", plan: "max" };
const runs = "For each AI call, the app runs Claude Code on this computer, with its own tools switched off. Each call counts toward your plan's limits.";
/** The plans whose tool can't turn its own tools off. */
const unsupported = [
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

/** Opens the step of the AI model, on a computer whose tools say `plans` once the core asks them. */
async function step(plans: Partial<Record<Provider, Partial<Subscription>>>, kept: Parameters<typeof fakeCore>[0] = {}) {
  const core = fakeCore({ step: "model", ...kept });
  for (const [provider, plan] of Object.entries(plans)) core.models.plans.set(provider as Provider, plan);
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

test("a plan the user picks goes on with 1 click, with no key and no call to a model", async () => {
  const { core, user } = await step({ claude: asha });
  await user.click(await screen.findByRole("radio", { name: "Claude Code" }));
  expect(row("Claude Code").textContent).not.toContain("Ready");
  await press(user, "Continue with Claude Code");
  await heading("Your resume");
  expect(asked(core, "llm.providers.connect")).toEqual([{ provider: "claude" }]);
  expect(asked(core, "llm.providers.test")).toEqual([]);
  expect(modelRow()).toEqual(["AI model", "Claude Code", "Change"]);
  expect(core.reported).toEqual([]);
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
  expect(row("Claude Code").textContent).toBe(`Claude Code${runs}Connect`);
  expect(row("Z.ai Coding Plan").textContent).toBe("Z.ai Coding PlanNo key yet. Your plan covers each call.Not set upAdd a key");
  expect(row("OpenRouter").textContent).toBe("OOpenRouterNo key yet. You pay for each call.Not set upAdd a key");
  expect(row("A model on this computer").textContent).toBe("A model on this computerNo address yet. It uses no key.Not set upSet up");
  expect(within(screen.getByRole("list", { name: "Providers" })).queryByText("Ready")).toBeNull();
});

test("the app says what a plan's call runs and that the plan's limits apply, before Connect and before Continue", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  const user = await settings(core);
  await screen.findByRole("button", { name: "Connect, Claude Code" });
  expect(row("Claude Code").textContent).toContain(runs);
  expect(asked(core, "llm.providers.connect")).toEqual([]);
  await press(user, "Connect, Claude Code");
  await screen.findByRole("button", { name: "Test, Claude Code" });
  expect(row("Claude Code").textContent).not.toContain(runs);

  const { core: other, user: newcomer } = await step({ claude: asha });
  await newcomer.click(radio("Claude Code"));
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(row("Claude Code").textContent).toContain(runs);
  expect(asked(other, "llm.providers.connect")).toEqual([]);
});

test("1 click on Connect gives every kind of work a provider and a model", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  const user = await settings(core);
  await press(user, "Connect, Claude Code");
  await screen.findByRole("button", { name: "Test, Claude Code" });
  const menus = within(screen.getByRole("region", { name: "Which model does each job" })).getAllByRole<HTMLSelectElement>("combobox");
  await vi.waitFor(() => expect(new Set(menus.map(({ value }) => value))).toEqual(new Set(["claude", "claude-small"])));
  expect(menus).toHaveLength(18);
  expect(asked(core, "llm.routes.set_all")).toEqual([]);
});

test.each([
  ...unsupported.map((plan) => ["onboarding", ...plan] as const),
  ...unsupported.map((plan) => ["Settings", ...plan] as const),
])("in %s, the plan of %s says that the app can't use it yet and why, and nothing starts its tool", async (place, provider, name) => {
  const core = fakeCore(place === "Settings" ? {} : { step: "model" });
  core.models.plans.set(provider, { state: "signed_in" });
  await (place === "Settings" ? settings(core) : launch(core));
  await screen.findByRole("list", { name: "Providers" });
  const reason = "Its tool can't switch off its own commands, so a job posting could misuse them.";
  expect(row(name).textContent).toBe(`${name}${reason}Not supported yet`);
  expect(within(row(name)).queryAllByRole("button")).toEqual([]);
  expect(within(row(name)).queryAllByRole<HTMLInputElement>("radio").filter(({ disabled }) => !disabled)).toEqual([]);
  expect(asked(core, "llm.subscriptions.check")).toEqual([]);
});

test("with no plan and no key the step says what works now, and goes on without a model", async () => {
  const { core, user } = await step({});
  expect(await screen.findByText(/^Works now: finding jobs\./)).toBeTruthy();
  expect(screen.getAllByRole("radio").every((each) => !(each as HTMLInputElement).checked)).toBe(true);
  await press(user, "Start without AI");
  await heading("Your resume");
  expect(asked(core, "llm.providers.connect")).toEqual([]);
});

test("a user with a plan can still start without AI, and the app connects nothing", async () => {
  const { core, user } = await step({ claude: asha });
  await user.click(await screen.findByRole("radio", { name: "Claude Code" }));
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  await press(user, "Start without AI");
  await heading("Your resume");
  expect(asked(core, "llm.providers.connect")).toEqual([]);
  expect(modelRow()).toEqual(["AI model", "Skipped · jobs get no score", "Set up"]);
});

test("a user whose only connected provider fails can still start without AI, next to a plan they picked", async () => {
  const { core, user } = await step({ claude: asha });
  const scrolled = vi.spyOn(HTMLElement.prototype, "scrollIntoView");
  core.models.verdicts.set("openrouter", "network");
  await press(user, "Add a key, OpenRouter");
  await addKey(user);
  expect(scrolled.mock.contexts).toContain(await screen.findByRole("alert"));
  await user.click(radio("Claude Code"));
  expect(screen.getByRole("button", { name: "Continue with Claude Code" })).toBeTruthy();
  await press(user, "Start without AI");
  await heading("Your resume");
});

test("a plan with nobody signed in keeps the step open and says so", async () => {
  const { core, user } = await step({ claude: { state: "signed_out" } });
  await user.click(await screen.findByRole("radio", { name: "Claude Code" }));
  await press(user, "Continue with Claude Code");
  expect((await screen.findByRole("alert")).textContent).toContain("Nobody is signed in to this plan. Sign in, then try again.");
  expect(row("Claude Code").textContent).not.toContain("Ready");
  expect(await heading("AI model")).toBeTruthy();
  expect(asked(core, "onboarding.complete")).toEqual([]);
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
  const { core, user } = await step({});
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
  const { core, user } = await step({});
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

test("a plan that its company refused works again once the user signs in and goes on", async () => {
  const core = fakeCore({ step: "model" });
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  core.models.refuse("claude");
  const user = await launch(core);
  expect((await screen.findByRole("alert")).textContent).toContain("The AI provider refused your key or sign-in.");
  expect(row("Claude Code").textContent).toContain("Not working");
  await user.click(radio("Claude Code"));
  await press(user, "Continue with Claude Code");
  await heading("Your resume");
  expect(asked(core, "llm.providers.connect")).toEqual([{ provider: "claude" }, { provider: "claude" }]);
  expect(modelRow()).toEqual(["AI model", "Claude Code", "Change"]);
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

test("a plan picked after a refused key gets all the work", async () => {
  const { core, user } = await step({ claude: asha });
  core.models.verdicts.set("openrouter", "auth_failed");
  await press(user, "Add a key, OpenRouter");
  await addKey(user);
  await screen.findByRole("alert");
  await user.click(radio("Claude Code"));
  await press(user, "Continue with Claude Code");
  await heading("Your resume");
  expect(asked(core, "llm.routes.set_all")).toEqual([{ provider: "claude", model: null }]);
  expect(modelRow()).toEqual(["AI model", "Claude Code", "Change"]);
});

test.each([
  ["the first", {}, []],
  ["the second", { openrouter: "sk-test-key-WXYZ" }, [{ provider: "local", model: "llama" }]],
])("a model on this computer gets the work by the name that it answered with, as %s provider", async (_, connected, set) => {
  const { core, user } = await step({});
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

test("in Settings a plan next to another company's key is connected with 1 click, gets all the work with a second, and is tested and removed", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  const user = await settings(core);
  expect(screen.queryByRole("radio")).toBeNull();
  await press(user, "Connect, Claude Code");
  const providers = () => screen.getAllByRole<HTMLSelectElement>("combobox", { name: /, provider$/ }).map(({ value }) => value);
  const all = await screen.findByRole("button", { name: "Use for all work, Claude Code" });
  expect(asked(core, "llm.providers.test")).toEqual([]);
  expect(new Set(providers())).toEqual(new Set(["openrouter"]));
  expect(screen.queryByRole("button", { name: "Use for all work, OpenRouter" })).toBeNull();
  await user.click(all);
  await vi.waitFor(() => expect(new Set(providers())).toEqual(new Set(["claude"])));
  expect(screen.queryByRole("button", { name: "Use for all work, Claude Code" })).toBeNull();
  await press(user, "Test, Claude Code");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("claude-small answered in"));
  expect(row("Claude Code").textContent).not.toContain("The key works.");
  await press(user, "Remove, Claude Code");
  await screen.findByRole("button", { name: "Connect, Claude Code" });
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

test("in Settings, the row of a plan says before Connect that its model reads the resume and when that costs extra", async () => {
  const core = fakeCore({ resume });
  core.models.plans.set("claude", asha);
  const user = await settings(core);
  await screen.findByRole("button", { name: "Connect, Claude Code" });
  expect(row("Claude Code").textContent).toContain(`${connecting} ${covered}`);
  expect(core.wanted.calls()).toBe(0);
  await press(user, "Connect, Claude Code");
  await vi.waitFor(() => expect(core.wanted.calls()).toBe(1));
  await screen.findByRole("button", { name: "Test, Claude Code" });
  expect(row("Claude Code").textContent).not.toContain(connecting);
});

test("in Settings, a second plan says that its model reads the resume only where a press gives it the work", async () => {
  const core = fakeCore({ resume });
  core.models.plans.set("claude", asha);
  core.models.run("llm.providers.connect", { provider: "local", base_url: "http://localhost:1234/v1" });
  core.models.run("llm.providers.test", { provider: "local" });
  core.models.run("llm.routes.set", { kind: "extract", provider: null });
  const user = await settings(core);
  expect(row("A model on this computer").textContent).toContain(`${working} ${free}`);
  expect(await keyForm(user, "OpenRouter")).not.toContain("reads your resume");
  await screen.findByRole("button", { name: "Connect, Claude Code" });
  expect(row("Claude Code").textContent).not.toContain("reads your resume");
  await press(user, "Connect, Claude Code");
  await screen.findByRole("button", { name: "Use for all work, Claude Code" });
  expect(row("Claude Code").textContent).toContain(`${working} ${covered}`);
  expect(core.wanted.calls()).toBe(0);
  await press(user, "Use for all work, Claude Code");
  await vi.waitFor(() => expect(core.wanted.calls()).toBe(1));
  await vi.waitFor(() => expect(document.body.textContent).not.toContain(working));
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
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  const user = await settings(core);
  await screen.findByRole("button", { name: "Test, OpenRouter" });
  expect(row("OpenRouter").textContent).toContain("Test makes 1 small call. This call costs a fraction of a cent.");
  expect(row("Claude Code").textContent).toContain(`Test makes 1 small call. ${covered}`);
  await press(user, "Test, Claude Code");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("claude-small answered in"));
  expect(row("Claude Code").textContent).not.toContain("Test makes 1 small call.");
});

test("in onboarding, the line beside Continue says that the plan's model reads a kept resume and when that costs extra", async () => {
  const core = fakeCore({ step: "wanted", resume, prefs: { titles: ["Cook"] } });
  core.models.plans.set("claude", asha);
  const user = await launch(core);
  await press(user, "Set up, AI model");
  await user.click(await screen.findByRole("radio", { name: "Claude Code" }));
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(screen.getByText(`${connecting} ${covered}`)).toBeTruthy();
  expect(core.wanted.calls()).toBe(0);
  await press(user, "Continue with Claude Code");
  await vi.waitFor(() => expect(core.wanted.calls()).toBe(1));
});

/** Settings with a connected plan, whose sign-in the test then changes. */
async function planInUse(): Promise<{ core: FakeCore; user: UserEvent }> {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  await core.answer("dispatch", { name: "llm.providers.test", input: { provider: "claude" } });
  const user = await settings(core);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Ready"));
  return { core, user };
}

/** The end of a job's score, which the core sends for real work. */
async function scoreEnds(error_code: ErrorCode | null): Promise<void> {
  await emit(eventChannel, { type: "operation.changed", id: "score-1", kind: "score", state: error_code ? "failed" : "succeeded", error_code, progress: null, progress_note: null });
}

test.each([
  ["cli_signed_out", { state: "signed_out" }, "Nobody is signed in to this plan. Sign in, then try again."],
  ["cli_pays_per_call", { state: "pays_per_call" }, "The command-line tool for this plan is signed in with an API key, which pays for each call."],
  ["cli_missing", { state: "missing" }, "The command-line tool for this plan is not on this computer."],
] as const)("in Settings, a Connect that ends in %s says so, and the row never says that the plan is ready", async (code, plan, message) => {
  const core = fakeCore();
  core.models.plans.set("claude", plan);
  const user = await settings(core);
  await press(user, "Connect, Claude Code");
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The change did not go through");
  expect(alert.textContent).toContain(message);
  expect(alert.textContent).toContain(code);
  expect(row("Claude Code").textContent).not.toContain("Ready");

  core.models.plans.set("claude", asha);
  await press(user, "Connect, Claude Code");
  await screen.findByRole("button", { name: "Test, Claude Code" });
  expect(screen.queryByRole("alert")).toBeNull();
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

test("in Settings, a plan that its company refused is connected again or removed", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  core.models.refuse("claude");
  const user = await settings(core);
  expect(row("Claude Code").textContent).toContain("Not working");
  await screen.findByRole("button", { name: "Remove, Claude Code" });
  await press(user, "Connect, Claude Code");
  await screen.findByRole("button", { name: "Test, Claude Code" });
  expect(row("Claude Code").textContent).toContain("Your plan covers each call.");

  core.models.refuse("claude");
  await scoreEnds("auth_failed");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Not working"));
  await press(user, "Remove, Claude Code");
  await vi.waitFor(() => expect(asked(core, "llm.providers.disconnect")).toEqual([{ provider: "claude" }]));
});

test("a plan that is used up and goes on for money says so in its row, and each press names a price", async () => {
  const { core, user } = await planInUse();
  core.models.usedUp.add("claude");
  await press(user, "Test, Claude Code");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("You pay for each call."));
  expect(row("Claude Code").textContent).not.toContain("Your plan covers each call.");
  await press(user, "Remove, Claude Code");
  await screen.findByRole("button", { name: "Connect, Claude Code" });
});

test.each([
  [0.42, "Your plan is used up, so this call was paid extra usage. The check cost $0.42, as the provider reports it."],
  [null, "Your plan is used up, so this call was paid extra usage. The cost of the check is not known."],
] as const)("a check that was paid extra usage of %s says so, and not that the plan covers it", async (cost_usd, words) => {
  const { core, user } = await planInUse();
  core.models.verdicts.set("claude", "waits");
  await press(user, "Test, Claude Code");
  await emit(eventChannel, core.models.end("claude", { model: "claude-small", latency_ms: 900, cost_usd, cost_source: "extra_usage" }));
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain(words));
  expect(row("Claude Code").textContent).not.toContain("Your plan covers the check.");
});

test("the address of a company hides under Advanced in Settings, and is not in onboarding", async () => {
  const user = await settings(fakeCore());
  await press(user, "Add a key, OpenRouter");
  expect(screen.getByText("Advanced").closest("details")?.open).toBe(false);
  await openPage();
  const { user: other } = await step({});
  await press(other, "Add a key, OpenRouter");
  expect(screen.queryByText("Advanced")).toBeNull();
  expect(screen.queryByLabelText("Address")).toBeNull();
});

test("axe finds no violation in the step with a plan and a refused key", async () => {
  const { core, user } = await step({ claude: asha });
  await user.click(await screen.findByRole("radio", { name: "Claude Code" }));
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(await violations()).toEqual([]);
  core.models.verdicts.set("openrouter", "auth_failed");
  await press(user, "Add a key, OpenRouter");
  await addKey(user);
  await screen.findByRole("alert");
  expect(await violations()).toEqual([]);
});
