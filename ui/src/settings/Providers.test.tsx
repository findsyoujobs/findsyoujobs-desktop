/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type ErrorCode, type Hold, type Provider, type Resume, type Routes, type Subscription } from "../api/types";
import { violations } from "../tests/axe";
import { midnight } from "../tests/fake-usage";
import { type FakeCore, fakeCore, fakeDisplay, hold, openPage, openSettings } from "../tests/fakes";

const resume: Resume = { markdown: "# Asha Raman", version: 1, source_format: "md", source_filename: "asha.md", updated_at: 0, warnings: [] };
const asha: Partial<Subscription> = { state: "signed_in", account: "asha@example.com", plan: "max" };
const noPlan = /^No AI app is signed in on this computer\./;
const overridden = { state: "overridden", variable: "PLAN_ADDRESS" } as const;
const overriddenLine = "PLAN_ADDRESS is set on this computer, and it points Claude Code away from your plan.";
const refusedLine = "Your last call was refused. To sign in again, type this in Terminal:";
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

/** Opens the step of the AI model, on a computer whose tools say `plans`. */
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
  return [...screen.getByRole("list", { name: "Providers" }).children].map((row) => [...row.querySelectorAll(".text-14, .text-14\\.5")].map((name) => name.textContent));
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

test("a plan that is signed in is picked with its account, and 1 click goes on with it, with no key and no call to a model", async () => {
  const { core, user } = await step({ claude: asha });
  const go = await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(radio("Claude Code").checked).toBe(true);
  expect(row("Claude Code").textContent).toContain("asha@example.com · Max plan · nothing extra to pay");
  expect(row("Claude Code").textContent).toContain("Ready");
  await user.click(go);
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
  const core = fakeCore();
  await settings(core);
  const claude = "Not on this computer. Install it to use your Claude plan.";
  await vi.waitFor(() => expect(row("Claude Code").textContent).toBe(`Claude Code${claude}Not installedHow to install`));
  expect(row("Z.ai Coding Plan").textContent).toBe("Z.ai Coding PlanNo key yet. Your plan covers each call.Not set upAdd a key");
  expect(row("OpenRouter").textContent).toBe("OOpenRouterNo key yet. You pay for each call.Not set upAdd a key");
  expect(row("A model on this computer").textContent).toBe("A model on this computerNo address yet. It uses no key.Not set upSet up");
  core.models.plans.set("claude", { state: "signed_out" });
  fireEvent.focus(window);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Sign in needed"));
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

  const { core: other } = await step({ claude: asha });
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
  await vi.waitFor(() => expect(asked(core, "llm.subscriptions.check")).not.toEqual([]));
  const reason = "Its tool can't switch off its own commands, so a job posting could misuse them.";
  await vi.waitFor(() => expect(row(name).textContent).toBe(`${name}${reason}Not supported yet`));
  expect(within(row(name)).queryAllByRole("button")).toEqual([]);
  expect(within(row(name)).queryAllByRole<HTMLInputElement>("radio").filter(({ disabled }) => !disabled)).toEqual([]);
  const checks = asked(core, "llm.subscriptions.check").map((input) => (input as { provider: Provider }).provider);
  expect(new Set(checks)).toEqual(new Set(["claude"]));
});

test("a tool that is signed out says how to sign in, and is ready once the user comes back from Terminal", async () => {
  const { core } = await step({ claude: { state: "signed_out" } });
  await screen.findByText(noPlan);
  expect(row("Claude Code").textContent).toContain("Installed, but not signed in. To sign in, type this in Terminal:Sign in neededclaude auth login");
  expect(radio("Claude Code").disabled).toBe(true);
  expect(screen.getByRole("button", { name: "Start without AI" })).toBeTruthy();

  core.models.plans.set("claude", { state: "pays_per_call" });
  fireEvent.focus(window);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Signed in with an API key, which pays for each call. To use your plan, type this in Terminal:Sign in neededclaude auth login"));
  expect(radio("Claude Code").disabled).toBe(true);

  core.models.plans.set("claude", asha);
  fireEvent.focus(window);
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(screen.queryByText(noPlan)).toBeNull();
});

test("a missing tool is quiet, and leads to its maker's page on how to install it", async () => {
  const { core, user } = await step({});
  await screen.findByText(noPlan);
  expect(row("Claude Code").textContent).toContain("Not on this computer.");
  expect(screen.queryByRole("alert")).toBeNull();
  await press(user, "How to install, Claude Code");
  expect(asked(core, "app.open_external")).toEqual([{ url: "https://claude.example/install" }]);
});

test("with no plan and no key the step says what works now, and goes on without a model", async () => {
  const { core, user } = await step({});
  await screen.findByText(noPlan);
  expect(screen.getByText(/^Works now: finding jobs\./)).toBeTruthy();
  expect(screen.getAllByRole("radio").every((each) => !(each as HTMLInputElement).checked)).toBe(true);
  await press(user, "Start without AI");
  await heading("Your resume");
  expect(asked(core, "llm.providers.connect")).toEqual([]);
});

test("a user with a plan can still start without AI, and the app connects nothing", async () => {
  const { core, user } = await step({ claude: asha });
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  await press(user, "Start without AI");
  await heading("Your resume");
  expect(asked(core, "llm.providers.connect")).toEqual([]);
  expect(modelRow()).toEqual(["AI model", "Skipped · jobs get no score", "Set up"]);
});

test("a user whose only connected provider fails can still start without AI, next to a plan the app found", async () => {
  const { core, user } = await step({ claude: asha });
  const scrolled = vi.spyOn(HTMLElement.prototype, "scrollIntoView");
  core.models.verdicts.set("openrouter", "network");
  await press(user, "Add a key, OpenRouter");
  await addKey(user);
  expect(scrolled.mock.contexts).toContain(await screen.findByRole("alert"));
  expect(screen.getByRole("button", { name: "Continue with Claude Code" })).toBeTruthy();
  await press(user, "Start without AI");
  await heading("Your resume");
});

test("a tool that does not answer says so at once, and is asked again", async () => {
  const core = fakeCore({ step: "model" });
  core.refusals.set("llm.subscriptions.check", { code: "timeout", detail: "30 s" });
  const user = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The app could not tell who is signed in");
  expect(screen.queryByText(noPlan)).toBeNull();
  expect(row("Claude Code").textContent).not.toContain("Ready");
  core.refusals.clear();
  core.models.plans.set("claude", asha);
  await user.click(within(screen.getByRole("alert")).getByRole("button"));
  await screen.findByRole("button", { name: "Continue with Claude Code" });
});

test("a plan that lost its sign-in since the app looked keeps the step open and says so", async () => {
  const { core, user } = await step({ claude: asha });
  const go = await screen.findByRole("button", { name: "Continue with Claude Code" });
  core.models.plans.set("claude", { state: "signed_out" });
  core.refusals.set("llm.providers.connect", { code: "cli_signed_out", detail: "claude is SignedOut" });
  await user.click(go);
  expect((await screen.findByRole("alert")).textContent).toContain("Nobody is signed in to this plan. Sign in, then try again.");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Installed, but not signed in."));
  expect(row("Claude Code").textContent).not.toContain("Ready");
  expect(await heading("AI model")).toBeTruthy();
  expect(asked(core, "onboarding.complete")).toEqual([]);
});

test("a connected plan that is signed out can't be picked", async () => {
  const core = fakeCore({ step: "model" });
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  core.models.plans.set("claude", { state: "signed_out" });
  await launch(core);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Installed, but not signed in."));
  expect(radio("Claude Code").checked).toBe(false);
  expect(radio("Claude Code").disabled).toBe(true);
  expect(screen.queryByRole("button", { name: /^Continue/ })).toBeNull();
});

test("a key with no work is never the app's own pick, with a plan or with none", async () => {
  const core = fakeCore({ step: "model" });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  for (const { kind } of (core.models.run("llm.routes.get", {}) as Routes).routes) {
    await core.answer("dispatch", { name: "llm.routes.set", input: { kind, provider: null } });
  }
  await launch(core);
  await screen.findByRole("button", { name: "Remove, OpenRouter" });
  await vi.waitFor(() => expect(asked(core, "llm.subscriptions.check")).toHaveLength(1));
  expect(radio("OpenRouter").checked).toBe(false);
  expect(radio("OpenRouter").disabled).toBe(false);
  core.models.plans.set("claude", asha);
  fireEvent.focus(window);
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(radio("Claude Code").checked).toBe(true);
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
  core.models.work("openrouter", "auth_failed");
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
  await screen.findByRole("heading", { level: 1, name: "Set up your job search. 2 of 7 ready." });
});

test("a key that the call for titles finds refused stops counting, and its message leads to the field for a new one", async () => {
  const core = fakeCore({ step: "wanted", resume });
  core.wanted.hold();
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  const user = await launch(core);
  await heading("What you want");
  await vi.waitFor(() => expect(modelRow()).toEqual(["AI model", "OpenRouter", "Change"]));

  core.models.work("openrouter", "auth_failed");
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
  core.models.work("claude", "auth_failed");
  const user = await launch(core);
  expect((await screen.findByRole("alert")).textContent).toContain("The AI provider refused your key or sign-in.");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain(refusedLine));
  expect(within(row("Claude Code")).getByText("claude auth login")).toBeTruthy();
  expect(row("Claude Code").textContent).not.toContain("nothing extra to pay");
  await press(user, "Continue with Claude Code");
  await heading("Your resume");
  expect(asked(core, "llm.providers.connect")).toEqual([{ provider: "claude" }, { provider: "claude" }]);
  expect(modelRow()).toEqual(["AI model", "Claude Code", "Change"]);
});

test("in Settings, Job search leads from a refused key to the field for a new one, and then asks again", async () => {
  const core = fakeCore({ resume, prefs: { titles: ["Cook"] } });
  core.wanted.hold();
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  core.models.work("openrouter", "auth_failed");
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
const covered = "This call uses your plan. If the plan is used up, the app stops the call, and a part of it can still cost extra.";
const keyPlan = "Your plan covers the call.";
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
  expect(form).toContain(`The check is 1 small call. ${keyPlan}`);
  expect(form).toContain(`${connecting} ${keyPlan}`);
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

test("a row answers a press on Connect and on Test at once, and takes no second press until the core is done", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  const user = await settings(core);
  const connect = await screen.findByRole<HTMLButtonElement>("button", { name: "Connect, Claude Code" });
  const connected = hold(core, "llm.providers.connect");
  await user.click(connect);
  expect(connect.disabled).toBe(true);
  connected();
  await press(user, "Test, Claude Code");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("claude-small answered in"));

  const tested = hold(core, "llm.providers.test");
  await press(user, "Test, Claude Code");
  expect(row("Claude Code").textContent).toContain("Testing");
  expect(row("Claude Code").textContent).not.toContain("claude-small answered in");
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Test, Claude Code" }).disabled).toBe(true);
  tested();
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("claude-small answered in"));
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Test, Claude Code" }).disabled).toBe(false);
});

test("a Test that the core refuses gives the button back with the reason", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  const user = await settings(core);
  await press(user, "Connect, Claude Code");
  core.refusals.set("llm.providers.test", { code: "store_failed", detail: "disk full" });
  await press(user, "Test, Claude Code");
  await screen.findByRole("alert");
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Test, Claude Code" }).disabled).toBe(false);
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
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(screen.getByText(`${connecting} ${covered}`)).toBeTruthy();
  expect(core.wanted.calls()).toBe(0);
  await press(user, "Continue with Claude Code");
  await vi.waitFor(() => expect(core.wanted.calls()).toBe(1));
});

test("a plan in use that the user signed out of is not ready, whatever its last test said", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  await core.answer("dispatch", { name: "llm.providers.test", input: { provider: "claude" } });
  core.models.plans.set("claude", { state: "signed_out" });
  await settings(core);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Installed, but not signed in"));
  expect(row("Claude Code").textContent).not.toContain("Ready");
  expect(row("Claude Code").textContent).toContain("Not working");
  expect(screen.queryByRole("button", { name: "Test, Claude Code" })).toBeNull();
});

/** Settings with a connected plan, whose sign-in the test then changes. */
async function planInUse({ isTested } = { isTested: true }): Promise<{ core: FakeCore; user: UserEvent }> {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  if (isTested) await core.answer("dispatch", { name: "llm.providers.test", input: { provider: "claude" } });
  const user = await settings(core);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Ready"));
  return { core, user };
}

test("a plan whose tool a variable points elsewhere names the variable, and offers no press that can't help", async () => {
  const { core } = await planInUse();
  core.models.plans.set("claude", overridden);
  fireEvent.focus(window);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain(`${overriddenLine} Remove it, then open the app again.`));
  expect(row("Claude Code").textContent).toContain("Not working");
  expect(row("Claude Code").textContent).not.toContain("claude auth login");
  expect(within(row("Claude Code")).getAllByRole("button").map(({ textContent }) => textContent)).toEqual(["Remove"]);
});

test("in onboarding, a plan whose tool a variable points elsewhere can't be picked, and its row says why", async () => {
  await step({ claude: overridden });
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain(overriddenLine));
  expect(screen.getByRole<HTMLInputElement>("radio", { name: "Claude Code" }).disabled).toBe(true);
  expect(document.body.textContent).not.toContain("No AI app is signed in on this computer.");
});

/** The end of a job's score, which the core sends for real work. */
async function scoreEnds(error_code: ErrorCode | null): Promise<void> {
  await emit(eventChannel, { type: "operation.changed", id: "score-1", kind: "score", state: error_code ? "failed" : "succeeded", error_code, progress: null, progress_note: null });
}

test.each([
  ["cli_signed_out", { state: "signed_out" }, "Nobody is signed in to this plan. Sign in, then try again.", "Installed, but not signed in."],
  ["cli_pays_per_call", { state: "pays_per_call" }, "The command-line tool for this plan is signed in with an API key, which pays for each call.", "Signed in with an API key, which pays for each call."],
  ["cli_missing", { state: "missing" }, "The command-line tool for this plan is not on this computer.", "Not on this computer."],
  ["cli_overridden", overridden, "A variable on this computer points the tool of this plan to a key or to another address.", overriddenLine],
] as const)("in Settings, a Connect that ends in %s says so, and the row stops saying that the plan is ready", async (code, plan, message, line) => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  const user = await settings(core);
  const connect = await screen.findByRole("button", { name: "Connect, Claude Code" });
  core.models.plans.set("claude", plan);
  await user.click(connect);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The change did not go through");
  expect(alert.textContent).toContain(message);
  expect(alert.textContent).toContain(code);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain(line));
  expect(row("Claude Code").textContent).not.toContain("Ready");
  expect(row("Claude Code").textContent).not.toContain("nothing extra to pay");

  core.models.plans.set("claude", asha);
  fireEvent.focus(window);
  await screen.findByRole("button", { name: "Connect, Claude Code" });
  expect(screen.queryByRole("alert")).toBeNull();
  await press(user, "Connect, Claude Code");
  await screen.findByRole("button", { name: "Test, Claude Code" });
});

test("Try again on a plan takes the message of the last Connect away", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  const user = await settings(core);
  const connect = await screen.findByRole("button", { name: "Connect, Claude Code" });
  core.models.plans.set("claude", { state: "signed_out" });
  await user.click(connect);
  await screen.findByRole("alert");
  core.models.plans.set("claude", { state: "pays_per_call" });
  await press(user, "Try again, Claude Code");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Signed in with an API key"));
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

test("in Settings, a plan that its company refused says how to sign in again, and is connected again or removed", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  core.models.work("claude", "auth_failed");
  const user = await settings(core);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain(refusedLine));
  expect(within(row("Claude Code")).getByText("claude auth login")).toBeTruthy();
  expect(row("Claude Code").textContent).toContain("Not working");
  expect(row("Claude Code").textContent).not.toContain("nothing extra to pay");
  await screen.findByRole("button", { name: "Remove, Claude Code" });
  await press(user, "Connect, Claude Code");
  await screen.findByRole("button", { name: "Test, Claude Code" });
  expect(row("Claude Code").textContent).toContain("nothing extra to pay");

  core.models.work("claude", "auth_failed");
  await scoreEnds("auth_failed");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain(refusedLine));
  await press(user, "Remove, Claude Code");
  await vi.waitFor(() => expect(asked(core, "llm.providers.disconnect")).toEqual([{ provider: "claude" }]));
});

test.each([
  ["auth_failed", { state: "signed_out" }, "Installed, but not signed in."],
  ["cli_signed_out", { state: "signed_out" }, "Installed, but not signed in."],
  ["cli_pays_per_call", { state: "pays_per_call" }, "Signed in with an API key, which pays for each call."],
  ["cli_missing", { state: "missing" }, "Not on this computer."],
  ["cli_overridden", overridden, overriddenLine],
] as const)("work that ends in %s asks again who is signed in to the plan, with no focus and no press", async (code, plan, line) => {
  const { core } = await planInUse();
  const before = asked(core, "llm.subscriptions.check").length;
  core.models.plans.set("claude", plan);
  await scoreEnds(null);
  expect(asked(core, "llm.subscriptions.check")).toHaveLength(before);
  await scoreEnds(code);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain(line));
  expect(row("Claude Code").textContent).not.toContain("nothing extra to pay");
  expect(row("Claude Code").textContent).not.toContain("Ready");
  expect(row("Claude Code").textContent).toContain("Remove");
});

test("a row whose Test failed is ready again once real work gets an answer, and not before", async () => {
  const { core, user } = await planInUse();
  core.models.verdicts.set("claude", "timeout");
  await press(user, "Test, Claude Code");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Not working"));
  await scoreEnds("reply_cut");
  expect(row("Claude Code").textContent).toContain("Not working");
  core.models.work("claude", null);
  await scoreEnds(null);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Ready"));
  expect(row("Claude Code").textContent).not.toContain("Not working");
  expect(within(row("Claude Code")).queryByRole("alert")).toBeNull();
});

test("a plan whose tool started on an API key says that, and not that the plan is used up", async () => {
  const { core, user } = await planInUse();
  core.models.work("claude", "cli_started_on_key");
  await scoreEnds("cli_started_on_key");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Signed in with an API key, which pays for each call. To use your plan, type this in Terminal:"));
  expect(within(row("Claude Code")).getByRole("alert").textContent).toContain("started the call on an API key, so the app ended it before the answer.");
  expect(within(row("Claude Code")).getByText("claude auth login")).toBeTruthy();
  expect(row("Claude Code").textContent).toContain("Not working");
  expect(row("Claude Code").textContent).not.toContain("used up");
  await press(user, "Connect, Claude Code");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("Ready"));
});

test("a connected plan whose tool stops answering is not ready", async () => {
  const { core } = await planInUse();
  core.refusals.set("llm.subscriptions.check", { code: "timeout", detail: "30 s" });
  fireEvent.focus(window);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("The app could not tell who is signed in"));
  expect(row("Claude Code").textContent).toContain("Not working");
  expect(row("Claude Code").textContent).not.toContain("Ready");
});

test("a plan that is used up and goes on for money says so in its row, and each press names a price", async () => {
  const { core, user } = await planInUse();
  core.models.usedUp.add("claude");
  await press(user, "Test, Claude Code");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("asha@example.com · Max plan · used up, so each call costs extra"));
  expect(row("Claude Code").textContent).not.toContain("nothing extra to pay");
  await press(user, "Remove, Claude Code");
  await screen.findByRole("button", { name: "Connect, Claude Code" });
});

const usedUp: Hold = { reason: "extra_usage_off", provider: "claude", model: null, detail: "claude: the plan is used up", until: midnight, needs_user: true, waiting: 3 };

test("a plan that is used up while paid extra usage is off says when it resets, and that a press starts no call until then", async () => {
  const { core } = await planInUse({ isTested: false });
  expect(row("Claude Code").textContent).toContain(`Test makes 1 small call. ${covered}`);
  core.usage.hold(usedUp);
  await scoreEnds("extra_usage_off");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("asha@example.com · Max plan · used up for now"));
  const words = row("Claude Code").textContent;
  expect(words).toContain("Paused until Dec 26, 12:00 AM");
  expect(words).toContain("Your plan at the AI provider is used up for now, and paid extra usage is off. Your plan resets: Dec 26, 12:00 AM. Work that waits: 3.");
  expect(words).toContain("Until your plan resets, Test does not start a call.");
  expect(words).not.toContain("Test makes 1 small call.");
  expect(words).not.toContain("This is 1 call to your AI model.");
  expect(screen.queryByRole("button", { name: "Try again, Claude Code" })).toBeNull();
  expect(screen.getByRole("button", { name: "Test, Claude Code" })).toBeTruthy();
});

test("a plan that is used up and did not say when it resets can be tried, and the press names its cost", async () => {
  const { core, user } = await planInUse({ isTested: false });
  core.usage.hold({ ...usedUp, until: null });
  await scoreEnds("extra_usage_off");
  const again = await screen.findByRole("button", { name: "Try again, Claude Code" });
  const words = row("Claude Code").textContent;
  expect(words).toContain("asha@example.com · Max plan · used up for now");
  expect(words).toContain(`Test makes 1 small call. ${covered}`);
  expect(words).toContain(`This is 1 call to your AI model. ${covered.replace("This", "Each")}`);
  await user.click(again);
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("nothing extra to pay"));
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
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(await violations()).toEqual([]);
  core.models.verdicts.set("openrouter", "auth_failed");
  await press(user, "Add a key, OpenRouter");
  await addKey(user);
  await screen.findByRole("alert");
  expect(await violations()).toEqual([]);
});
