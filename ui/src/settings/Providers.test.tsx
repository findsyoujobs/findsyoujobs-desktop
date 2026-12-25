/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type Provider, type Resume, type Subscription } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";

const resume: Resume = { markdown: "# Asha Raman", version: 1, source_format: "md", source_filename: "asha.md", updated_at: 0, warnings: [] };
const asha: Partial<Subscription> = { state: "signed_in", account: "asha@example.com", plan: "max" };
const noPlan = /^No AI app is signed in on this computer\./;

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

/** The name of each company, from the top. */
function companies(): (string | undefined)[] {
  return [...screen.getByRole("list", { name: "Providers" }).children].map((row) => row.querySelector(".font-bold")?.textContent);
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

test("the companies come in order, and the one whose plan is signed in comes first with its options open", async () => {
  await step({ codex: { ...asha, plan: "plus" } });
  await screen.findByRole("button", { name: "Continue with Codex on your ChatGPT plan" });
  expect(companies()).toEqual(["OpenAI", "Anthropic", "Google", "xAI", "OpenRouter", "Z.ai", "OpenCode", "A model on this computer"]);
  expect(row("Codex on your ChatGPT plan").textContent).toContain("Plus plan");
  expect(within(row("OpenAI")).getByText("API key")).toBeTruthy();
  expect(row("Anthropic").textContent).toContain("Claude Code or API key");
  expect(row("Z.ai").textContent).toContain("Z.ai Coding Plan or API key");
});

test("of 2 signed-in plans the app picks the first, and shows the second as ready to pick", async () => {
  const { core, user } = await step({ claude: asha, agy: { state: "signed_in" } });
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  await vi.waitFor(() => expect(companies().slice(0, 2)).toEqual(["Anthropic", "Google"]));
  expect(row("Google").textContent).toContain("Gemini · Signed in · nothing extra to pay");
  await press(user, /^Google/);
  await user.click(radio("Gemini"));
  await press(user, "Continue with Gemini");
  await heading("Your resume");
  expect(asked(core, "llm.providers.connect")).toEqual([{ provider: "agy" }]);
});

test("a tool that is signed out says how to sign in, and is ready once the user comes back from Terminal", async () => {
  const { core, user } = await step({ claude: { state: "signed_out" }, grok: { state: "pays_per_call" } });
  await screen.findByText(noPlan);
  expect(row("Claude Code").textContent).toContain("Installed, but not signed in. To sign in, type this in Terminal:claude auth login");
  expect(radio("Claude Code").disabled).toBe(true);
  expect(screen.getByRole("button", { name: "Start without AI" })).toBeTruthy();
  await press(user, /^xAI/);
  expect(row("Grok").textContent).toContain("Signed in with an API key, which pays for each call. To use your plan, type this in Terminal:grok login");

  core.models.plans.set("claude", asha);
  fireEvent.focus(window);
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(screen.queryByText(noPlan)).toBeNull();
});

test("the company of a tool that is installed and signed out is open, so the user sees how to sign in", async () => {
  await step({ codex: { state: "signed_out" } });
  await screen.findByText("codex login");
  expect(row("Codex on your ChatGPT plan").textContent).toContain("Installed, but not signed in.");
});

test("a missing tool is quiet, and leads to its maker's page on how to install it", async () => {
  const { core, user } = await step({});
  await screen.findByText(noPlan);
  await press(user, /^Google/);
  expect(row("Gemini").textContent).toContain("Not on this computer.");
  expect(screen.queryByRole("alert")).toBeNull();
  await press(user, "How to install, Gemini");
  expect(asked(core, "app.open_external")).toEqual([{ url: "https://agy.example/install" }]);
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

test("a tool that does not answer says why and is asked again, and the others stay usable", async () => {
  const core = fakeCore({ step: "model" });
  core.refusals.set("llm.subscriptions.check", { code: "timeout", detail: "30 s" });
  const user = await launch(core);
  await press(user, /^Anthropic/);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The app could not tell who is signed in");
  core.refusals.clear();
  core.models.plans.set("claude", asha);
  await user.click(within(alert).getByRole("button"));
  await screen.findByRole("button", { name: "Continue with Claude Code" });
});

test("a plan that lost its sign-in since the app looked keeps the step open and says so", async () => {
  const { core, user } = await step({ claude: asha });
  const go = await screen.findByRole("button", { name: "Continue with Claude Code" });
  core.models.plans.set("claude", { state: "signed_out" });
  core.refusals.set("llm.providers.connect", { code: "cli_signed_out", detail: "claude is SignedOut" });
  await user.click(go);
  expect((await screen.findByRole("alert")).textContent).toContain("Nobody is signed in to this plan. Sign in, then try again.");
  expect(await heading("AI model")).toBeTruthy();
  expect(asked(core, "onboarding.complete")).toEqual([]);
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
  await press(user, "Continue with Claude Code");
  await heading("Your resume");
  expect(asked(core, "llm.routes.set_all")).toEqual([{ provider: "claude", model: null }]);
  expect(modelRow()).toEqual(["AI model", "Claude Code", "Change"]);
});

test("a model on this computer gets the work by the name that it answered with", async () => {
  const { core, user } = await step({});
  await press(user, "Set up, A model on this computer");
  await user.type(screen.getByLabelText("Address"), "http://localhost:1234/v1");
  await press(user, "Test");
  await press(user, "Continue with A model on this computer");
  await heading("Your resume");
  expect(asked(core, "llm.routes.set_all")).toEqual([{ provider: "local", model: "llama" }]);
});

test("in Settings a plan next to another company's key is connected with 1 click, gets all the work with a second, and is tested and removed", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", asha);
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  const user = await settings(core);
  expect(screen.queryByRole("radio")).toBeNull();
  await press(user, /^Anthropic/);
  await press(user, "Connect, Claude Code");
  const providers = () => screen.getAllByRole<HTMLSelectElement>("combobox", { name: /, provider$/ }).map(({ value }) => value);
  const all = await screen.findByRole("button", { name: "Use for all work, Claude Code" });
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
const covered = "This call uses your plan and costs nothing extra.";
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
  await press(user, /^Z\.ai/);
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

test("in Settings, the row of a plan says before Connect that its model reads the resume and that it costs nothing extra", async () => {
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
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "local", base_url: "http://localhost:1234/v1" } });
  await core.answer("dispatch", { name: "llm.providers.test", input: { provider: "local" } });
  const user = await settings(core);
  expect(row("A model on this computer").textContent).toContain(`${working} ${free}`);
  expect(await keyForm(user, "OpenRouter")).not.toContain("reads your resume");
  await press(user, /^Anthropic/);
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
  await press(user, /^Anthropic/);
  expect(row("Claude Code").textContent).toContain(`Test makes 1 small call. ${covered}`);
  await press(user, "Test, Claude Code");
  await vi.waitFor(() => expect(row("Claude Code").textContent).toContain("claude-small answered in"));
  expect(row("Claude Code").textContent).not.toContain("Test makes 1 small call.");
});

test("in onboarding, the line beside Continue says that the plan's model reads a kept resume at no extra cost", async () => {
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

test("axe finds no violation in the step with a plan, a refused key and an open company", async () => {
  const { core, user } = await step({ claude: asha, codex: { state: "signed_out" } });
  await screen.findByRole("button", { name: "Continue with Claude Code" });
  expect(await violations()).toEqual([]);
  core.models.verdicts.set("openrouter", "auth_failed");
  await press(user, "Add a key, OpenRouter");
  await addKey(user);
  await screen.findByRole("alert");
  await press(user, /^OpenAI/);
  expect(await violations()).toEqual([]);
});
