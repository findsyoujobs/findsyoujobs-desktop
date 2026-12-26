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
    ["An Anthropic API key"],
    ["An OpenAI API key"],
    ["A Google API key"],
    ["An xAI API key"],
    ["Z.ai", "Z.ai Coding Plan", "API key"],
    ["OpenRouter"],
    ["OpenCode"],
    ["A model on this computer"],
  ]);
  expect(within(screen.getByRole("list", { name: "Z.ai" })).getAllByRole("listitem")).toHaveLength(2);
});

test("a way that is not ready says in its row what is missing, and never that it is ready", async () => {
  await settings(fakeCore());
  expect(row("Z.ai Coding Plan").textContent).toBe("Z.ai Coding PlanNo key yet. Your plan covers each call.Not set upAdd a key");
  expect(row("OpenRouter").textContent).toBe("OOpenRouterNo key yet. You pay for each call.Not set upAdd a key");
  expect(row("A model on this computer").textContent).toBe("A model on this computerNo address yet. It uses no key.Not set upSet up");
  expect(within(screen.getByRole("list", { name: "Providers" })).queryByText("Ready")).toBeNull();
});

test("a new key goes to the address that the provider has", async () => {
  const core = fakeCore();
  const base_url = "https://gateway.example/v1";
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ", base_url } });
  core.models.refuse("openrouter");
  const user = await settings(core);
  await addKey(user, "sk-test-the-second-key");
  await vi.waitFor(() => expect(row("OpenRouter").textContent).toContain("Ready"));
  expect(asked(core, "llm.providers.connect").at(-1)).toEqual({ provider: "openrouter", key: "sk-test-the-second-key", base_url });
});

const connecting = "When you connect a provider, its model reads your resume 1 time to suggest job titles. Your provider can charge you for that call.";

async function keyForm(user: UserEvent, name: string): Promise<string> {
  await press(user, `Add a key, ${name}`);
  return (await screen.findByRole("form", { name })).textContent;
}

test("in Settings, the form of the first provider names the call that reads the resume before the call goes out", async () => {
  const core = fakeCore({ resume });
  const user = await settings(core);
  expect(await keyForm(user, "OpenRouter")).toContain(connecting);
  expect(row("Z.ai Coding Plan").textContent).toContain("Your plan covers each call.");
  const form = await keyForm(user, "Z.ai Coding Plan");
  expect(form).toContain("The check is 1 small call.");
  expect(form).toContain(connecting);
  expect(core.wanted.calls()).toBe(0);

  expect(await keyForm(user, "OpenRouter")).toContain("The check is 1 small call.");
  await addKey(user);
  await vi.waitFor(() => expect(core.wanted.calls()).toBe(1));
  expect(await keyForm(user, "OpenCode")).not.toContain(connecting);
  await press(user, "Remove, OpenRouter");
  await vi.waitFor(() => expect(row("OpenRouter").textContent).toContain("You pay for each call."));
  expect(await keyForm(user, "OpenRouter")).not.toContain(connecting);
  expect(core.wanted.calls()).toBe(1);
});

test("Test says that it makes 1 small call, until its answer names the cost", async () => {
  const core = fakeCore();
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openrouter", key: "sk-test-key-WXYZ" } });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "zai-coding", key: "sk-test-key-WXYZ" } });
  const user = await settings(core);
  await screen.findByRole("button", { name: "Test, OpenRouter" });
  expect(row("OpenRouter").textContent).toContain("Test makes 1 small call.");
  expect(row("Z.ai Coding Plan").textContent).toContain("Test makes 1 small call.");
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

test("the address of a company hides under Advanced", async () => {
  const user = await settings(fakeCore());
  await press(user, "Add a key, OpenRouter");
  expect(screen.getByText("Advanced").closest("details")?.open).toBe(false);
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
