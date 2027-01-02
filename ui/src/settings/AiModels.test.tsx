/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type ErrorCode, type Hold, type Provider, type TestAnswer } from "../api/types";
import { hintOf } from "../tests/hints";
import { goodAnswer } from "../tests/fake-models";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";

const key = "sk-test-0123456789abcdefWXYZ";

async function launch(core: FakeCore = fakeCore()) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await openSettings(user);
  await user.click(screen.getByRole("button", { name: "AI models" }));
  return { core, user };
}

function press(user: UserEvent, name: string | RegExp): Promise<void> {
  return screen.findByRole("button", { name }).then((button) => user.click(button));
}

/** Connects a provider, whose key the app then checks with 1 call. */
async function connect(user: UserEvent, name = "OpenRouter", typed: { key?: string; address?: string } = { key }): Promise<void> {
  const isLocal = name === "A model on this computer";
  await press(user, `${isLocal ? "Set up" : "Add a key"}, ${name}`);
  const form = within(screen.getByRole("form", { name }));
  if (typed.key) await user.type(form.getByLabelText(/^API key/), typed.key);
  if (typed.address) await user.type(form.getByLabelText("Address"), typed.address);
  await user.click(form.getByRole("button", { name: isLocal ? "Test" : "Check key" }));
}

/** A core whose tests of OpenRouter run until the test ends them. */
function slowCore(): FakeCore {
  const core = fakeCore();
  core.models.verdicts.set("openrouter", "waits");
  return core;
}

function row(name: string): HTMLElement {
  const found = within(screen.getByRole("list", { name: "Providers" })).getByText(name).closest("li");
  if (!found) throw new Error(`${name} is in no row`);
  return found;
}

async function endTest(core: FakeCore, provider: Provider, how: TestAnswer | ErrorCode): Promise<void> {
  await emit(eventChannel, core.models.end(provider, how));
}

function asked(core: FakeCore, name: string): unknown[] {
  return core.sent.filter((call) => call.name === name).map(({ input }) => input);
}

function chosen(work: string): string[] {
  return ["provider", "model"].map((part) => screen.getByRole<HTMLSelectElement>("combobox", { name: `${work}, ${part}` }).value);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  history.replaceState(null, "", "/");
});

test("before the first key, 8 companies wait to be set up and every kind of work is off", async () => {
  const { core } = await launch();
  expect((await screen.findByRole("list", { name: "Providers" })).children).toHaveLength(8);
  const menus = within(screen.getByRole("region", { name: "Which model does each job" })).getAllByRole<HTMLSelectElement>("combobox");
  expect(menus).toHaveLength(18);
  expect(menus.filter(({ disabled }) => !disabled)).toEqual([]);
  expect(asked(core, "llm.models.list")).toEqual([]);
});

test("the launch and General ask only who pays for each work, so the keychain stays closed and no tool starts", async () => {
  const core = fakeCore();
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  await openSettings(userEvent.setup());
  const asks = core.sent.map(({ name }) => name).filter((name) => name.startsWith("llm."));
  expect([...new Set(asks)].sort()).toEqual(["llm.holds.list", "llm.providers.list", "llm.routes.get"]);
});

test("a pasted key connects the provider, gives it all the work, and the page keeps no copy of the key", async () => {
  const { core, user } = await launch();
  await connect(user);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("…WXYZ, in your keychain."));
  expect(asked(core, "llm.providers.connect")).toEqual([{ provider: "openrouter", key, base_url: "" }]);
  expect(screen.queryByRole("form")).toBeNull();
  expect(chosen("Scoring jobs")).toEqual(["openrouter", "open/small"]);
  expect(document.documentElement.outerHTML).not.toContain(key);
  expect([localStorage.length, sessionStorage.length]).toEqual([0, 0]);
});

test("Check key saves the key and makes 1 call, the row says that the key works, and the hint of Test says which model answered, how fast and for how much", async () => {
  const { core, user } = await launch(slowCore());
  await connect(user);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Testing"));
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Test, OpenRouter" }).disabled).toBe(true);
  await endTest(core, "openrouter", goodAnswer);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Ready"));
  expect(within(row("OpenRouter")).getByRole("status").textContent).toBe("The key works.");
  expect(hintOf(screen.getByRole("button", { name: "Test, OpenRouter" }))).toBe(
    "1 small AI call. Costs a fraction of a cent. open/small answered in 1.2 sec. The check cost $0.0000123, as the provider reports it.",
  );
  expect(asked(core, "llm.providers.test")).toEqual([{ provider: "openrouter" }]);
});

test("a refused key says who refused it, and a new key goes in right there", async () => {
  const { core, user } = await launch(slowCore());
  await connect(user);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Testing"));
  await endTest(core, "openrouter", "auth_failed");
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Not working"));
  expect(within(row("OpenRouter")).getByRole("alert").textContent).toContain("OpenRouter refused this key.");
  expect(screen.queryByRole("button", { name: "Test, OpenRouter" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Open OpenRouter keys" }));
  expect(asked(core, "app.open_external")).toEqual([{ url: "https://openrouter.example/keys" }]);

  await user.type(screen.getByLabelText("API key"), "sk-test-the-second-key-0001");
  await user.click(screen.getByRole("button", { name: "Check key" }));
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Testing"));
  expect(within(row("OpenRouter")).queryByRole("alert")).toBeNull();
  await endTest(core, "openrouter", goodAnswer);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("The key works."));
  expect(screen.queryByRole("form")).toBeNull();
});

test("a key that real work finds refused stops being ready on the page that is open", async () => {
  const { core, user } = await launch();
  await connect(user);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Ready"));
  core.models.work("openrouter", "auth_failed");
  await emit(eventChannel, { type: "operation.changed", id: "score-1", kind: "scoring", state: "failed", error_code: "auth_failed", progress: null, progress_note: null });
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("OpenRouter refused this key."));
  expect(row("OpenRouter").textContent).not.toContain("Ready");
  expect(screen.getByRole("form", { name: "OpenRouter" })).toBeTruthy();
});

test.each<ErrorCode>(["timeout", "network", "provider_error", "keychain_unavailable"])("a test that ends in %s names it and keeps the key", async (code) => {
  const { core, user } = await launch(slowCore());
  await connect(user);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Testing"));
  await endTest(core, "openrouter", code);
  await waitFor(() => expect(within(row("OpenRouter")).getByRole("status").textContent).toContain(code));
  expect(screen.getByRole("button", { name: "Change, OpenRouter" })).toBeTruthy();
});

test("a provider the app can't reach points at its address", async () => {
  const { core, user } = await launch(slowCore());
  await connect(user);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Testing"));
  await endTest(core, "openrouter", "network");
  await screen.findByText("The app could not reach the AI provider. Check its address and your network.");
});

test("a connect the core refuses keeps the form and the typed key, and says why", async () => {
  const core = fakeCore();
  core.refusals.set("llm.providers.connect", { code: "address_invalid", detail: "not an address" });
  const { user } = await launch(core);
  await connect(user, "OpenRouter", { key, address: "nonsense" });
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The key did not save");
  expect(screen.getByLabelText<HTMLInputElement>("API key").value).toBe(key);
  expect(screen.getByLabelText<HTMLInputElement>("Address").value).toBe("nonsense");
  core.refusals.clear();
  await user.click(screen.getByRole("button", { name: "Check key" }));
  await waitFor(() => expect(screen.queryByRole("form")).toBeNull());
});

test("a model on this computer needs an address and no key, and shows both", async () => {
  const { core, user } = await launch();
  await connect(user, "A model on this computer", { address: "http://localhost:1234/v1" });
  await waitFor(() => expect(row("A model on this computer").textContent).toContain("It uses no key."));
  expect(row("A model on this computer").textContent).toContain("http://localhost:1234/v1");
  expect(asked(core, "llm.providers.connect")).toEqual([{ provider: "local", key: "", base_url: "http://localhost:1234/v1" }]);
});

test("Cancel closes the form and sends nothing", async () => {
  const { core, user } = await launch();
  await press(user, "Add a key, OpenRouter");
  await user.type(screen.getByLabelText("API key"), key);
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("form")).toBeNull();
  expect(asked(core, "llm.providers.connect")).toEqual([]);
});

test("Remove forgets the provider and turns its work off", async () => {
  const { user } = await launch();
  await connect(user);
  await press(user, "Remove, OpenRouter");
  await screen.findByRole("button", { name: "Add a key, OpenRouter" });
  expect(chosen("Scoring jobs")).toEqual(["", ""]);
});

test("each kind of work picks its own provider and model, and can be off", async () => {
  const { core, user } = await launch();
  await connect(user);
  await screen.findByRole("button", { name: "Test, OpenRouter" });
  await connect(user, "An Anthropic API key");
  await screen.findByRole("button", { name: "Test, An Anthropic API key" });
  await user.selectOptions(screen.getByRole("combobox", { name: "Scoring jobs, provider" }), "An Anthropic API key");
  await waitFor(() => expect(chosen("Scoring jobs")).toEqual(["anthropic", "claude-small"]));
  await user.selectOptions(screen.getByRole("combobox", { name: "Scoring jobs, model" }), "claude-large");
  await waitFor(() => expect(chosen("Scoring jobs")).toEqual(["anthropic", "claude-large"]));
  await user.selectOptions(screen.getByRole("combobox", { name: "Cover letters, provider" }), "Off");
  await waitFor(() => expect(chosen("Cover letters")).toEqual(["", ""]));
  expect(chosen("Casey")).toEqual(["openrouter", "open/small"]);
  expect(asked(core, "llm.routes.set")).toEqual([
    { kind: "score", provider: "anthropic" },
    { kind: "score", provider: "anthropic", model: "claude-large" },
    { kind: "cover", provider: null },
  ]);
});

test("a route the core refuses goes back, and says why", async () => {
  const { core, user } = await launch();
  await connect(user);
  await waitFor(() => expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Scoring jobs, model" }).options).toHaveLength(2));
  core.refusals.set("llm.routes.set", { code: "store_failed", detail: "disk full" });
  await user.selectOptions(screen.getByRole("combobox", { name: "Scoring jobs, model" }), "open/large");
  expect((await screen.findByRole("alert")).textContent).toContain("The change did not go through");
  expect(chosen("Scoring jobs")).toEqual(["openrouter", "open/small"]);
});

test("a model list that does not load names its provider, keeps the chosen model, and loads on Try again", async () => {
  const core = fakeCore();
  core.refusals.set("llm.models.list", { code: "network", detail: "refused" });
  const { user } = await launch(core);
  await connect(user);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The models of OpenRouter did not load");
  expect(chosen("Scoring jobs")).toEqual(["openrouter", "open/small"]);
  core.refusals.clear();
  await user.click(within(alert).getByRole("button"));
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("a provider with a key at the user's own address lists its models only after a test that worked", async () => {
  const core = slowCore();
  const typed = { key, address: "https://proxy.example/v1" };
  const { user } = await launch(core);
  await connect(user, "OpenRouter", typed);
  const wait = "OpenRouter: press Test to load its models.";
  await screen.findByText(wait);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Testing"));
  await endTest(core, "openrouter", "provider_error");
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Not working"));
  expect(asked(core, "llm.models.list")).toEqual([]);

  await press(user, "Test, OpenRouter");
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Testing"));
  await endTest(core, "openrouter", goodAnswer);
  await waitFor(() => expect(screen.queryByText(wait)).toBeNull());
  expect(asked(core, "llm.models.list")).toEqual([{ provider: "openrouter" }]);

  await launch(core);
  await screen.findByText(wait);
  expect(chosen("Scoring jobs")).toEqual(["openrouter", "open/small"]);
  expect(asked(core, "llm.models.list")).toHaveLength(1);
});

test("providers that do not open say why, and open on the next try", async () => {
  const core = fakeCore();
  core.refusals.set("llm.providers.list", { code: "keychain_unavailable", detail: "locked" });
  const { user } = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("Your AI providers did not open");
  core.refusals.clear();
  await user.click(within(alert).getByRole("button"));
  expect((await screen.findByRole("list", { name: "Providers" })).children).toHaveLength(8);
});

test("a new launch shows the provider, its last test and its models again", async () => {
  const { core, user } = await launch();
  await connect(user);
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Ready"));
  await launch(core);
  await screen.findByRole("button", { name: "Test, OpenRouter" });
  expect(row("OpenRouter").textContent).toContain("Ready");
  await waitFor(() => expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Scoring jobs, model" }).options).toHaveLength(2));
});

const until = new Date(2026, 11, 26).getTime();

function pausedCore(hold: Partial<Hold>): FakeCore {
  const core = fakeCore();
  core.models.run("llm.providers.connect", { provider: "openrouter", key, base_url: "" });
  if (hold.reason === "auth_failed") core.models.work("openrouter", "auth_failed");
  core.usage.hold({ reason: "paused", provider: "openrouter", model: null, detail: "503 overloaded", until, needs_user: false, waiting: 4, ...hold });
  return core;
}

test("a provider the app paused says until when, why and what waits, and Try again lets a call through", async () => {
  const { core, user } = await launch(pausedCore({}));
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Paused until Dec 26, 12:00 AM"));
  expect(row("OpenRouter").textContent).toContain("The AI provider kept failing, so the app paused its calls. Next try: Dec 26, 12:00 AM. Work that waits: 4.");
  expect(row("OpenRouter").textContent).toContain("paused · 503 overloaded");
  expect(hintOf(screen.getByRole("button", { name: "Try again, OpenRouter" }))).toBe("1 AI call. Each call likely costs less than $0.18.");
  await press(user, "Try again, OpenRouter");
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Not tested"));
  expect(asked(core, "llm.holds.retry")).toEqual([{ provider: "openrouter" }]);
  expect(screen.queryByRole("button", { name: "Try again, OpenRouter" })).toBeNull();
});

test("a key refused 5 times in a row asks for a new one, and that ends the pause", async () => {
  const { core, user } = await launch(pausedCore({ reason: "auth_failed", detail: "401", needs_user: true }));
  const field = await screen.findByLabelText("API key");
  core.usage.hold();
  await user.type(field, "sk-test-the-second-key-0001");
  await user.click(screen.getByRole("button", { name: "Check key" }));
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("Ready"));
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a hold on 1 model leaves its provider's state alone, and names the model", async () => {
  await launch(pausedCore({ reason: "model_unavailable", model: "open/large", detail: "404", until: null, needs_user: true }));
  await waitFor(() => expect(row("OpenRouter").textContent).toContain("This AI model is not available. Work that waits: 4."));
  expect(row("OpenRouter").textContent).toContain("model_unavailable · open/large · 404");
  expect(row("OpenRouter").textContent).toContain("Not tested");
});

test("a Try again the core refuses says why and keeps the pause", async () => {
  const core = pausedCore({});
  core.refusals.set("llm.holds.retry", { code: "store_failed", detail: "the disk is full" });
  const { user } = await launch(core);
  await press(user, "Try again, OpenRouter");
  await waitFor(() => expect(within(row("OpenRouter")).getByRole("alert").textContent).toContain("store_failed"));
  expect(row("OpenRouter").textContent).toContain("Paused until");
});

test("the user picks how many jobs are scored at once, and No limit saves as null", async () => {
  const { core, user } = await launch();
  const menu = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Calls at once" });
  expect([...menu.options].map(({ text }) => text)).toEqual(["1", "2", "4", "8", "20", "No limit"]);
  expect(menu.value).toBe("4");
  expect(hintOf(menu)).toBe("Jobs the app scores at the same time. Above 8, your provider may refuse some calls.");
  await user.selectOptions(menu, "8");
  await user.selectOptions(menu, "No limit");
  await waitFor(() => expect(core.updates()).toEqual([{ scoring_cap: 8 }, { scoring_cap: null }]));
  expect(menu.selectedOptions[0]?.text).toBe("No limit");
});

test("while a plan scores the jobs, no more calls at once are offered than it runs, whatever was saved for a key", async () => {
  const core = fakeCore({ settings: { scoring_cap: null } });
  core.models.plans.set("claude", { state: "signed_in" });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  const { user } = await launch(core);
  const menu = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Calls at once" });
  expect([...menu.options].map(({ text }) => text)).toEqual(["1", "2", "4"]);
  expect(menu.value).toBe("4");
  expect(hintOf(menu)).toBe("Jobs the app scores at the same time. Your plan runs 4 AI calls at once at most.");
  await user.selectOptions(menu, "2");
  await waitFor(() => expect(core.updates()).toEqual([{ scoring_cap: 2 }]));

  await user.selectOptions(screen.getByRole("combobox", { name: "Scoring jobs, provider" }), "openrouter");
  await waitFor(() => expect([...menu.options].map(({ text }) => text)).toEqual(["1", "2", "4", "8", "20", "No limit"]));
});

test("paid extra usage is off, is offered only with a plan, and ends what waits for it once the user turns it on", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", { state: "signed_in" });
  const { user } = await launch(core);
  await screen.findByRole("combobox", { name: "Calls at once" });
  expect(screen.queryByRole("switch", { name: /^Paid extra usage/ })).toBeNull();

  await press(user, "Connect, Claude Code");
  const paid = await screen.findByRole<HTMLInputElement>("switch", { name: /^Paid extra usage/ });
  expect(paid.checked).toBe(false);
  core.models.usedUp.add("claude");
  core.usage.useUp("claude");
  await user.click(paid);
  await waitFor(() => expect(core.updates()).toEqual([{ extra_usage_allowed: true }]));
  expect(paid.checked).toBe(true);
  expect((await screen.findByRole("alert")).textContent).toContain("so each AI call now costs extra");
  await waitFor(() => expect(row("Claude Code").textContent).toContain("used up, so each call costs extra"));

  core.models.usedUp.clear();
  await user.click(paid);
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  await waitFor(() => expect(row("Claude Code").textContent).toContain("nothing extra to pay"));
  expect(paid.checked).toBe(false);
});

test("paid extra usage that did not save says so and stays off", async () => {
  const core = fakeCore();
  core.models.plans.set("claude", { state: "signed_in" });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "claude" } });
  core.refusals.set("settings.update", { code: "store_failed", detail: "the disk is full" });
  const { user } = await launch(core);
  const paid = await screen.findByRole<HTMLInputElement>("switch", { name: /^Paid extra usage/ });
  await user.click(paid);
  expect((await screen.findByRole("alert")).textContent).toContain("Paid extra usage did not save");
  expect(paid.checked).toBe(false);
});

test("a number of calls that did not save says so, with the one the app still uses", async () => {
  const core = fakeCore();
  core.refusals.set("settings.update", { code: "store_failed", detail: "the disk is full" });
  const { user } = await launch(core);
  await user.selectOptions(await screen.findByRole("combobox", { name: "Calls at once" }), "20");
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("Calls at once did not save");
  expect(alert.textContent).toContain("The app still uses 4.");
});
