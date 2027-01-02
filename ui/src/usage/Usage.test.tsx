/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type Event, eventChannel, type Hold, type OperationState } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { midnight, nothingUsed } from "../tests/fake-usage";

const broke = { code: "store_failed", detail: "the disk is full" };
const dayLimit: Hold = { reason: "spend_limit_day", provider: null, model: null, detail: "$3.02 of $3.00", until: midnight, needs_user: true, waiting: 63 };

function spent(): FakeCore {
  const core = fakeCore();
  const scored = { ...nothingUsed, calls: 1_302, paid: 1_290, unpriced: 12, tokens_in: 3_100_000, tokens_out: 402_000, spend_usd: 7.22 };
  const read = { ...nothingUsed, calls: 1, unpriced: 1, tokens_in: 900 };
  const chat = { ...nothingUsed, calls: 140, plan: 140, tokens_in: 16_000, tokens_out: 9_000 };
  core.usage.show({
    total: { calls: 1_443, paid: 1_290, plan: 140, local: 0, unpriced: 13, tokens_in: 3_116_900, tokens_out: 411_000, spend_usd: 7.22 },
    last_7_days_usd: 4.12,
    runs: 1_320,
    columns: [
      { starts_on: "2026-12-01", spend_usd: 2.5 },
      { starts_on: "2026-12-02", spend_usd: 0 },
      { starts_on: "2026-12-03", spend_usd: 4.72 },
    ],
    kinds: [
      { kind: "score", runs: 1_290, models: ["claude-haiku-5-5"], used: scored },
      { kind: "chat", runs: 9, models: ["claude-sonnet-5-5"], used: chat },
      { kind: "extract", runs: 1, models: ["open/small"], used: read },
      { kind: "scan", runs: 20, models: [], used: nothingUsed },
    ],
    models: [
      { provider: "anthropic", model: "claude-haiku-5-5", cost_sources: ["price_list", "unknown"], used: scored },
      { provider: "openrouter", model: "open/small", cost_sources: ["unknown"], used: read },
    ],
    month: { spend_usd: 7.22, unpriced: 13, resets_at: new Date(2027, 0, 1).getTime() },
    day: { spend_usd: 0.56, unpriced: 0, resets_at: midnight },
  });
  return core;
}

async function launch(core: FakeCore = spent(), width = 1280) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay({ width });
  await openPage();
  await screen.findAllByRole("navigation");
  return { core, user: userEvent.setup() };
}

async function open(core?: FakeCore, width?: number) {
  const { user, ...rest } = await launch(core, width);
  const [sidebar] = screen.getAllByRole("navigation");
  await user.click(within(sidebar as HTMLElement).getAllByRole("button")[4] as HTMLElement);
  return { user, ...rest };
}

function moved(state: OperationState, progress: number | null = null): Promise<void> {
  const event: Event = { type: "operation.changed", id: "1", kind: "score", state, progress, progress_note: null, error_code: null };
  return emit(eventChannel, event);
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function rowsOf(name: string): string[][] {
  const [, ...rows] = within(screen.getByRole("table", { name })).getAllByRole("row");
  return rows.map((row) => [...row.children].map((cell) => cell.textContent));
}

function field(name: string): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("textbox", { name });
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  history.replaceState(null, "", "/");
});

test("the sidebar names the spend of the last 7 days, and Usage shows the dollars, the calls and the runs", async () => {
  await open();
  expect(screen.getByRole("button", { name: "Usage: $4.12 in 7 days", current: "page" })).toBeTruthy();
  expect(await screen.findByRole("heading", { name: "Usage", level: 1 })).toBeTruthy();
  expect(screen.getByRole("group", { name: "Spend" }).textContent).toBe("Spend$7.22In the last 7 days: $4.12.");
  expect(screen.getByRole("group", { name: "Model calls" }).textContent).toBe("Model calls1,443Paid: 1,290. On a plan: 140. Calls with no known cost: 13.");
  expect(screen.getByRole("group", { name: "Runs" }).textContent).toContain("1,320");
});

test("ui.md section 4.1: the sidebar names a spend under 1 cent in whole words, which wrap where they do not fit", async () => {
  const core = spent();
  core.usage.show({ last_7_days_usd: 0.000136 });
  await open(core);
  const row = screen.getByRole("button", { name: "Usage: <$0.01 in 7 days" });
  expect([...within(row).getByText("<$0.01 in 7 days").classList]).not.toContain("truncate");
  expect([...within(row).getByText("Usage").classList]).toContain("shrink-0");
});

test("each kind of work has its runs, calls, tokens and dollars, and a cost nobody knows is never $0.00", async () => {
  await open();
  expect(rowsOf("Where it went, by kind of work")).toEqual([
    ["Scoring jobsclaude-haiku-5-5 · Calls with no known cost: 12.", "1,290", "1,302", "3,100,000", "402,000", "$7.22"],
    ["Caseyclaude-sonnet-5-5", "9", "140", "16,000", "9,000", "On your plan"],
    ["Reading your resumeopen/small · Calls with no known cost: 1.", "1", "1", "900", "0", "Not known"],
    ["Finding jobsNo model call", "20", "0", "0", "0", "$0.00"],
    ["All work", "1,320", "1,443", "3,116,900", "411,000", "$7.22"],
  ]);
});

test("a plan that went on for money says so beside its dollars", async () => {
  const core = spent();
  const used = { ...nothingUsed, calls: 3, paid: 1, plan: 2, tokens_in: 900, tokens_out: 90, spend_usd: 0.42 };
  core.usage.show({ models: [{ provider: "claude", model: "claude-opus-5-5", cost_sources: ["plan", "extra_usage"], used }] });
  await open(core);
  expect(rowsOf("Where it went, by provider and model")[0]).toEqual(["claude-opus-5-5Claude Code", "3", "900", "90", "$0.42", "On your plan, Paid extra usage, beyond your plan"]);
});

test("each model names its provider and where its cost comes from", async () => {
  await open();
  expect(rowsOf("Where it went, by provider and model")).toEqual([
    ["claude-haiku-5-5An Anthropic API key", "1,302", "3,100,000", "402,000", "$7.22", "The app's price list, Not known"],
    ["open/smallOpenRouter", "1", "900", "0", "Not known", "Not known"],
    ["All providersCalls with no known cost: 13.", "1,443", "3,116,900", "411,000", "$7.22", ""],
  ]);
});

test("the chart says each column's dollars, and a pick asks for weeks or months", async () => {
  const { core, user } = await open();
  const chart = screen.getByRole("figure", { name: "Lowest: $0.00, Dec 2. Highest: $4.72, Dec 3." });
  expect(within(chart).getAllByRole("listitem").map((column) => column.textContent)).toEqual(["Dec 1: $2.50", "Dec 2: $0.00", "Dec 3: $4.72, so far"]);
  expect(screen.getByRole("heading", { name: "Spend a day" })).toBeTruthy();

  core.usage.show({ columns: [{ starts_on: "2026-11-01", spend_usd: 1 }, { starts_on: "2026-12-01", spend_usd: 7.22 }] });
  await user.click(screen.getByRole("radio", { name: "By month" }));
  expect(await screen.findByRole("heading", { name: "Spend a month" })).toBeTruthy();
  expect(screen.getByRole("figure", { name: "Lowest: $1.00, Nov 2026. Highest: $7.22, Dec 2026." })).toBeTruthy();
  expect(sent(core, "usage.summary").at(-1)).toEqual({ by: "month" });
});

test("the screen follows the work: a call that ends brings its cost, and a run's progress asks nothing", async () => {
  const { core } = await open();
  const before = sent(core, "usage.summary").length;
  await moved("running", 0.5);
  core.usage.show({ last_7_days_usd: 4.13 });
  expect(sent(core, "usage.summary")).toHaveLength(before);
  await moved("succeeded");
  expect(await screen.findByRole("button", { name: "Usage: $4.13 in 7 days" })).toBeTruthy();
});

test("each limit shows what is used and when it resets, and a new one is saved as the user leaves the field", async () => {
  const { core, user } = await open();
  const day = field("Spend limit a day, in dollars");
  expect(day.value).toBe("3.00");
  expect(screen.getByText("Spent today: $0.56 of $3.00. The limit resets: Dec 26, 12:00 AM.")).toBeTruthy();
  expect(
    screen.getByText("Spent this month: $7.22 of $25.00. The limit resets: Jan 1, 12:00 AM. Calls the limit does not count, because nobody knows their cost: 13."),
  ).toBeTruthy();
  await user.clear(day);
  await user.type(day, "7.5{Enter}");
  expect(await screen.findByText(/^Spent today: \$0\.56 of \$7\.50\./)).toBeTruthy();
  expect(core.updates()).toEqual([{ spend_limit_day_usd: 7.5 }]);
  expect(field("Spend limit a day, in dollars").value).toBe("7.50");
});

test("an empty field takes the limit off, and an amount the app can't read changes nothing", async () => {
  const { core, user } = await open();
  const month = field("Spend limit a month, in dollars");
  await user.clear(month);
  await user.type(month, "lots{Enter}");
  expect((await screen.findByRole("alert")).textContent).toBe("Type an amount from 0 to 100,000, such as 25.00.");
  expect(month.getAttribute("aria-invalid")).toBe("true");
  expect(core.updates()).toEqual([]);
  await user.clear(month);
  await user.tab();
  expect(await screen.findByText(/^Spent this month: \$7\.22\. Calls/)).toBeTruthy();
  expect(core.updates()).toEqual([{ spend_limit_month_usd: null }]);
  expect(field("Spend limit a month, in dollars").placeholder).toBe("No limit");
});

test("a limit that did not save says so, with the one the app still uses", async () => {
  const { core, user } = await open();
  core.refusals.set("settings.update", broke);
  const day = field("Spend limit a day, in dollars");
  await user.clear(day);
  await user.type(day, "9{Enter}");
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("Spend limit a day, in dollars did not save");
  expect(alert.textContent).toContain("The app still uses $3.00.");
});

test("a reached limit says so on every screen, and its button opens the limits", async () => {
  const core = spent();
  core.usage.hold(dayLimit);
  core.usage.show({ day: { spend_usd: 3.02, unpriced: 0, resets_at: midnight } });
  const { user } = await launch(core);
  const banner = await screen.findByRole("alert");
  expect(within(banner).getByText(/./, { selector: "p" }).textContent).toBe(
    "Your daily spend limit is reached. Spent today: $3.02 of $3.00. The limit resets: Dec 26, 12:00 AM. Work that waits: 63.",
  );
  await user.click(within(banner).getByRole("button", { name: "Raise the limit" }));
  const day = await vi.waitFor(() => field("Spend limit a day, in dollars"));
  core.usage.hold();
  await user.clear(day);
  await user.type(day, "10{Enter}");
  await vi.waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("a hidden message stays away until another hold opens", async () => {
  const core = spent();
  core.usage.hold(dayLimit);
  const { user } = await launch(core);
  await user.click(await screen.findByRole("button", { name: "Hide this message" }));
  expect(screen.queryByRole("alert")).toBeNull();
  await moved("waiting");
  await user.click(screen.getByRole("button", { name: /^Usage/ }));
  expect(screen.queryByRole("alert")).toBeNull();
  core.usage.hold({ ...dayLimit, until: midnight + 86_400_000 });
  await moved("waiting");
  expect(await screen.findByRole("alert")).toBeTruthy();
});

test.each<[Hold, string]>([
  [{ reason: "credits_out", provider: "openrouter", model: null, detail: "402", until: null, needs_user: true, waiting: 3 }, "Your credits at the AI provider ran out. OpenRouter. Work that waits: 3."],
  [{ reason: "auth_failed", provider: "openrouter", model: null, detail: "401", until: midnight, needs_user: true, waiting: 0 }, "The AI provider refused your key or sign-in. OpenRouter. Next try: Dec 26, 12:00 AM."],
  [{ reason: "model_unavailable", provider: "openrouter", model: "open/small", detail: "404", until: null, needs_user: true, waiting: 1 }, "This AI model is not available. OpenRouter, open/small. Work that waits: 1."],
  [
    { reason: "extra_usage_off", provider: "claude", model: null, detail: "", until: midnight, needs_user: true, waiting: 9 },
    "Your plan at the AI provider is used up for now, and paid extra usage is off. Claude Code. Your plan resets: Dec 26, 12:00 AM. Work that waits: 9.",
  ],
])("a hold that needs the user names the provider and leads to AI models: %#", async (hold, line) => {
  const core = spent();
  core.usage.hold(hold);
  const { user } = await launch(core);
  const banner = await screen.findByRole("alert");
  expect(within(banner).getByText(/./, { selector: "p" }).textContent).toBe(line);
  await user.click(within(banner).getByRole("button", { name: "Open AI models" }));
  expect(await screen.findByRole("heading", { name: "AI models" })).toBeTruthy();
});

test("the moment a plan is used up and calls cost extra, every screen says so with today's spend, until the plan covers them again", async () => {
  const core = spent();
  await core.answer("dispatch", { name: "settings.update", input: { extra_usage_allowed: true } });
  const { user } = await launch(core);
  await screen.findByRole("button", { name: "Usage: $4.12 in 7 days" });
  expect(screen.queryByRole("alert")).toBeNull();

  core.usage.useUp("claude");
  await moved("running");
  const banner = await screen.findByRole("alert");
  expect(within(banner).getByText(/./, { selector: "p" }).textContent).toBe("Your plan is used up, so each AI call now costs extra. Claude Code. Spent today: $0.56 of $3.00.");
  await user.click(within(banner).getByRole("button", { name: "Open AI models" }));
  expect(await screen.findByRole("heading", { name: "AI models" })).toBeTruthy();
  expect(screen.getByRole("alert")).toBeTruthy();

  core.usage.useUp();
  await moved("running");
  await vi.waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("a hidden notice of paid extra usage comes back the next time a plan is used up", async () => {
  const core = spent();
  await core.answer("dispatch", { name: "settings.update", input: { extra_usage_allowed: true } });
  core.usage.useUp("claude");
  const { user } = await launch(core);
  await user.click(await screen.findByRole("button", { name: "Hide this message" }));
  expect(screen.queryByRole("alert")).toBeNull();
  await moved("succeeded");
  expect(screen.queryByRole("alert")).toBeNull();
  core.usage.useUp();
  core.usage.show({ last_7_days_usd: 5 });
  await moved("succeeded");
  await screen.findByRole("button", { name: "Usage: $5.00 in 7 days" });
  core.usage.useUp("claude");
  await moved("running");
  expect(await screen.findByRole("alert")).toBeTruthy();
});

test("a hold that ends by itself raises no banner", async () => {
  const core = spent();
  core.usage.hold({ reason: "rate_limited", provider: "openrouter", model: null, detail: "429", until: midnight, needs_user: false, waiting: 2 });
  await launch(core);
  await screen.findByRole("button", { name: "Usage: $4.12 in 7 days" });
  expect(screen.queryByRole("alert")).toBeNull();
});

test("before the first run Usage says that nothing cost anything, and still sets the limits", async () => {
  const { user } = await open(fakeCore());
  expect(await screen.findByText("Nothing has cost anything yet")).toBeTruthy();
  expect(field("Spend limit a month, in dollars").value).toBe("25.00");
  expect(screen.queryByRole("table")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Open Discover" }));
  expect(await screen.findByRole("heading", { name: "Discover" })).toBeTruthy();
});

test("a ledger the app can't read says why, and Try again reads it", async () => {
  const core = spent();
  core.refusals.set("usage.summary", broke);
  const { user } = await open(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("Usage cannot be read");
  expect(alert.textContent).toContain("store_failed");
  expect(screen.getByRole("button", { name: "Usage" })).toBeTruthy();
  core.refusals.clear();
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  expect(await screen.findByRole("group", { name: "Spend" })).toBeTruthy();
});

test("while the core has not answered, Usage shows a busy screen", async () => {
  const core = spent();
  core.holds.set("usage.summary", new Promise<void>(() => undefined));
  await open(core);
  expect((await screen.findByRole("main")).getAttribute("aria-busy")).toBe("true");
});

test.each([
  ["en", 1280],
  ["ar", 1024],
] as const)("R1.18: axe finds no WCAG 2.2 AA violation on Usage and its banner in %s", async (language, width) => {
  const core = spent();
  core.usage.hold(dayLimit);
  core.answers.set("settings.get", { ...core.settings(), language });
  await open(core, width);
  await screen.findAllByRole("table");
  expect(await violations()).toEqual([]);
});
