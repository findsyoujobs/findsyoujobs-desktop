/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type ChatMessage, type Language } from "../api/types";
import { violations } from "../tests/axe";
import { change, chat, message, plan, step } from "../tests/fake-chats";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { payers, pays } from "../tests/payers";

const start = Date.UTC(2026, 11, 31, 10);
const running = { turn: { operation_id: "turn-1", state: "running" } } as const;

/** Opens Casey on a chat with these messages, each 1 second after the one before it. */
async function openChat(messages: ChatMessage[], card: Parameters<typeof chat>[1] = {}, core: FakeCore = fakeCore()) {
  core.chats.keep(chat("Today", card, messages.map((one, at) => ({ ...one, created_at: start + at * 1000 }))));
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: /Casey$/ }));
  const log = await screen.findByRole("log");
  await waitFor(() => expect(log.querySelector("[aria-busy]")).toBeNull());
  return { core, user, log: within(log) };
}

function words(...[host]: [HTMLElement]): string[] {
  return [...host.children].map(({ textContent }) => textContent);
}

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

test("a turn that is over folds what Casey did, and says how long it took", async () => {
  const { user, log } = await openChat([
    message("Find jobs."),
    step("scan.run", "Scan the job boards"),
    step("jobs.list", "Read the new jobs", "failed", { step: { tool: "jobs.list", state: "failed", error_code: "store_failed" } }),
    message("I found 2.", { role: "casey", turn_id: "turn-1" }),
    message("Thanks."),
    message("Any time.", { role: "casey", turn_id: "turn-2" }),
  ]);
  const fold = log.getByRole("button", { name: "Worked for 3s · 2 actions" });
  expect(log.queryByRole("list")).toBeNull();
  await user.click(fold);
  expect(words(log.getByRole("list"))).toEqual(["Scan the job boards", "Read the new jobs · The app could not read or save your data."]);
  await user.click(fold);
  expect(log.queryByRole("list")).toBeNull();
  expect(log.queryByText("Stop ends the turn. Nothing is sent.")).toBeNull();
});

test("ui.md section 4.8: a turn that goes on stands open, counts its time, and says that Stop sends nothing", async () => {
  vi.spyOn(Date, "now").mockReturnValue(start + 6000);
  const { core, log } = await openChat([message("Find jobs."), step("scan.run", "Scan the job boards"), step("jobs.list", "Read the new jobs", "running")], running);
  const fold = log.getByRole("button", { name: /^Working for/ });
  expect(fold.textContent).toBe("Working for s · 2 actions");
  expect(fold.querySelector<HTMLElement>(".seconds")?.style.getPropertyValue("--since")).toBe("-6s");
  expect(words(log.getByRole("list"))).toEqual(["Scan the job boards", "Read the new jobs"]);
  expect(log.getByText("Stop ends the turn. Nothing is sent.")).toBeTruthy();
  await emit(eventChannel, core.chats.say("Today", "I found 2.", { turn_id: "turn-1", created_at: start + 9000 }));
  expect(await log.findByRole("button", { name: "Worked for 9s · 2 actions" })).toBeTruthy();
});

test("a new turn does not reopen the work of the turn before it", async () => {
  const { log } = await openChat([message("Find jobs."), step("scan.run", "Scan the job boards", "done", { turn_id: "turn-0" }), message("Go on.")], running);
  expect(log.getByRole("button", { name: "Worked for 1s · 1 action" }).getAttribute("aria-expanded")).toBe("false");
});

test.each(["running", "done"] as const)("once the app started to apply and that is %s, nothing says that Stop sends nothing", async (state) => {
  const { log } = await openChat([message("Apply."), step("apply.start", "Fill the form", state)], running);
  expect(log.getByText("Fill the form")).toBeTruthy();
  expect(log.queryByText("Stop ends the turn. Nothing is sent.")).toBeNull();
});

test("R13.5: the plan shows each step, how it stands, what it cost, and the step before which nothing is sent", async () => {
  const messages = [
    message("Plan this application."),
    plan(
      { text: "Tailor the resume", state: "done", usd: 0.02, work: "tailor" },
      { text: "Read the form", state: "done" },
      { text: "Fill the form", state: "running", work: "apply", sends: true, tool: "apply.start" },
      { text: "Tell you", state: "todo" },
    ),
    step("documents.generate", "Tailor the resume"),
  ];
  const { core, user, log } = await openChat(messages, running);
  const card = within(log.getByRole("region", { name: "Here is my plan" }));
  expect(card.getByText("2 of 4 done")).toBeTruthy();
  expect(words(card.getByRole("list"))).toEqual(["Tailor the resume$0.02", "Read the formDone", "Fill the formWorking", "Tell you"]);
  expect(card.getByText(/Nothing is sent until step 3\.$/)).toBeTruthy();
  core.answers.set("operations.cancel", {});
  await user.click(card.getByRole("button", { name: "Stop" }));
  await waitFor(() => expect(core.sent.filter(({ name }) => name === "operations.cancel").map(({ input }) => input)).toEqual([{ id: "turn-1" }]));
});

const costly = [message("Apply."), plan({ text: "Tailor", work: "tailor" }, { text: "Fill", work: "apply", sends: true })];

test.each(payers("$0.18"))("R13.5: with %s, the plan says what its calls likely cost", async (_who, input, cost) => {
  const core = fakeCore();
  await pays(core, input);
  const { log } = await openChat(costly, running, core);
  expect(await log.findByText(`${cost} Nothing is sent until step 2.`)).toBeTruthy();
});

test("a plan whose work 2 providers do says what each one costs", async () => {
  const core = fakeCore();
  await pays(core, { connects: { provider: "claude" } });
  await core.answer("dispatch", { name: "llm.providers.connect", input: { provider: "openai", key: "sk-test-key-WXYZ" } });
  await core.answer("dispatch", { name: "llm.routes.set", input: { kind: "apply", provider: "openai", model: "gpt-6" } });
  const { log } = await openChat(costly, running, core);
  expect(await log.findByText(/^On your plan\. .* Each call likely costs less than \$0\.18\. Nothing is sent until step 2\.$/)).toBeTruthy();
});

test("a plan of a turn that is over has no Stop, and says what broke", async () => {
  const { log } = await openChat([
    message("Score them."),
    plan({ text: "Score 5 jobs", state: "failed" }, { text: "Score 2 more", state: "stopped" }, { text: "Scan", state: "waiting" }),
    message("The key was refused.", { role: "casey", turn_id: "turn-1" }),
  ]);
  const card = within(log.getByRole("region", { name: "Here is my plan" }));
  expect(words(card.getByRole("list"))).toEqual(["Score 5 jobsFailed", "Score 2 moreStopped", "ScanWaiting"]);
  expect(card.getByText("This plan sends nothing.")).toBeTruthy();
  expect(card.queryByRole("button")).toBeNull();
  expect(log.getByText("The key was refused.")).toBeTruthy();
});

const stop = message("", { role: "casey", turn_id: "turn-1", error_code: "turn_stopped" });

/** The rows of a list whose icon is the one that stands for Stop. */
function cutOff(list: HTMLElement): string[] {
  return words(list).filter((_row, at) => list.children[at]?.querySelector("svg > rect") != null);
}

test("ui.md section 4.8: a turn that the user stopped keeps its log open, and says which step was cut off and which never began", async () => {
  const { user, log } = await openChat([
    message("Score the new jobs, and tailor my resume."),
    plan({ text: "Find the new jobs", state: "done" }, { text: "Score the 9 jobs", state: "stopped" }, { text: "Tailor your resume", state: "todo" }),
    step("jobs.list", "Found the 9 new jobs"),
    step("scoring.run", "Score the 9 jobs", "stopped"),
    stop,
  ]);
  const fold = log.getByRole("button", { name: "Worked for 4s · 2 actions" });
  const [done, planned] = log.getAllByRole("list") as [HTMLElement, HTMLElement];
  expect(words(done)).toEqual(["Found the 9 new jobs", "Score the 9 jobs · Stopped"]);
  expect(cutOff(done)).toEqual(["Score the 9 jobs · Stopped"]);
  expect(words(planned)).toEqual(["Find the new jobsDone", "Score the 9 jobsStopped", "Tailor your resumeNot started"]);
  expect(cutOff(planned)).toEqual(["Score the 9 jobsStopped"]);
  await user.click(fold);
  expect(log.getAllByRole("list")).toEqual([planned]);
});

test("ui.md section 4.8: the app says that the user stopped Casey, outside Casey's bubble and after all that Casey did", async () => {
  const { log } = await openChat([message("Look every hour."), step("prefs.save", "Change your search", "done", change({ name: "scan_every", from: ["day"], to: ["hour"] })), stop]);
  const line = log.getByText("You stopped Casey.");
  expect(line.className).not.toMatch(/bg-/);
  expect(line.querySelector("svg > rect")).not.toBeNull();
  const card = log.getByRole("region", { name: "How often" });
  expect(card.compareDocumentPosition(line)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
});

test("a stop opens the work of its own turn alone, also of the part before a message that the user sent meanwhile", async () => {
  const { log } = await openChat([
    message("Find jobs."),
    step("scan.run", "Scan the job boards", "done", { turn_id: "turn-0" }),
    message("I found 2.", { role: "casey", turn_id: "turn-0" }),
    message("Score them."),
    step("jobs.list", "Read the new jobs"),
    message("Only the remote ones."),
    step("scoring.run", "Score 2 jobs", "stopped"),
    stop,
  ]);
  expect(log.getAllByRole("list").map(words)).toEqual([["Read the new jobs"], ["Score 2 jobs · Stopped"]]);
});

test("ui.md section 4.8: a step that never began has no word while the turn goes on, and after a turn that Casey ended", async () => {
  const messages = [message("Score them."), plan({ text: "Score 5 jobs", state: "done" }, { text: "Tell you", state: "todo" })];
  const going = await openChat(messages, running);
  expect(words(going.log.getByRole("list"))).toEqual(["Score 5 jobsDone", "Tell you"]);
  await emit(eventChannel, going.core.chats.say("Today", "", { turn_id: "turn-1", error_code: "too_many_calls" }));
  await going.log.findByText("Casey stopped after 8 actions in 1 turn. Tell it to go on.");
  expect(words(going.log.getByRole("list"))).toEqual(["Score 5 jobsDone", "Tell you"]);
});

test("R13.2: a change is a card with its old and new value, and Undo puts it back once", async () => {
  const { core, user, log } = await openChat([
    message("Look every hour, and skip Acme."),
    step("prefs.save", "Change your search", "done", change({ name: "scan_every", from: ["day"], to: ["hour"] }, { name: "exclude_companies", from: [], to: ["Acme", "Initech"] })),
    message("Done.", { role: "casey", turn_id: "turn-1" }),
  ]);
  const card = log.getByRole("region", { name: "How often · Companies to skip" });
  expect(card.textContent).toMatch(/^Setting changed, .*[AP]M/);
  expect([...card.querySelectorAll(":scope > p")].map(({ textContent }) => textContent)).toEqual([
    "How often. Before: Every day. Now: Every hour.",
    "Companies to skip. Before: none. Now: Acme, Initech.",
  ]);
  await user.click(within(card).getByRole("button", { name: "Undo" }));
  await waitFor(() => expect(core.sent.filter(({ name }) => name === "chats.undo")).toHaveLength(1));
  await emit(eventChannel, { type: "chat.changed", id: "Today" });
  await waitFor(() => expect(within(card).getByText("Undone")).toBeTruthy());
  expect(within(card).queryByRole("button")).toBeNull();
});

test.each<[string, string, string[], string[], string]>([
  ["country", "Your country", ["IN"], ["DE"], "Before: India. Now: Germany."],
  ["language", "The app's language", ["en"], ["de"], "Before: English. Now: Deutsch."],
  ["theme", "How it looks", ["system"], ["dark"], "Before: System. Now: Dark."],
  ["extra_usage_allowed", "Paid extra usage", ["false"], ["true"], "Before: Off. Now: On."],
  ["spend_limit_day_usd", "Spend limit a day, in dollars", ["3.0"], [], "Before: $3.00. Now: none."],
  ["freshness_days", "Posted within", ["1"], ["7"], "Before: 24 hours. Now: 7 days."],
  ["pay_floor", "Lowest pay you would take", [], ["90000 EUR"], "Before: none. Now: €90,000."],
  ["job_types", "Job types", ["full_time", "contract"], ["full_time"], "Before: Full time, Contract. Now: Full time."],
  ["workplaces", "Where you work", ["remote", "onsite"], ["hybrid"], "Before: Remote, On-site. Now: Hybrid."],
  ["note_asks", "What the invite says", ["true"], ["false"], "Before: The invite note carries the ask. Now: A bare invite, then the ask after they accept."],
  ["people_per_job", "People per job", ["2"], ["4"], "Before: 2. Now: 4."],
  ["wait_days", "Wait before applying", ["2"], ["0"], "Before: 2 days. Now: Don't wait."],
  ["membership", "The plan of your referral account", ["free"], ["premium"], "Before: Free account. Now: Premium account."],
  ["risk_pct", "How much of the limits to use", ["60"], ["50"], "Before: 60%. Now: 50%."],
  ["back_off", "Back off after a signal", ["safest"], ["most_aggressive"], "Before: Safest. Now: Most aggressive."],
  ["invites_day", "Invites in 1 day", [], ["5"], "Before: none. Now: 5."],
  ["referrer_name", "Name", [], ["Mira Kaur"], "Before: none. Now: Mira Kaur."],
  ["referrer_contact", "Email or phone", ["mira@example.com"], [""], "Before: mira@example.com. Now: none."],
  ["may_name_referrer", "They said I may use their name", ["false"], ["true"], "Before: Off. Now: On."],
  ["notice", "When you can start", ["30 working"], ["2027-01-31 serving"], "Before: After a notice period: 30 days. Now: I gave notice already: Jan 31, 2027."],
  ["notice", "When you can start", ["working"], ["available"], "Before: After a notice period. Now: At once."],
  ["work_rights", "Where you may work", ["IN unrestricted", "DE"], [], "Before: India: For any employer, with no visa from one, Germany. Now: none."],
  ["current_pay", "Your pay now, a year", [], ["2500000 INR"], "Before: none. Now: ₹2,500,000."],
  ["city", "City", ["Pune"], ["Mumbai"], "Before: Pune. Now: Mumbai."],
  ["score", "Scoring jobs", ["claude", "sonnet"], ["openrouter", "x-ai/grok-5"], "Before: Claude Code, sonnet. Now: OpenRouter, x-ai/grok-5."],
])("a change of %s shows in the app's own words", async (name, label, from, to, line) => {
  const { log } = await openChat([message("Change it."), step("settings.update", "Change it", "done", change({ name, from, to }))]);
  const card = log.getByRole("region", { name: label });
  expect([...card.querySelectorAll(":scope > p")].map(({ textContent }) => textContent)).toEqual([line]);
});

test.each<[Language, string, string]>([
  ["en", "Acme Inc.", "Before: Initech Ltd. Now: Acme Inc."],
  ["zh", "Acme Inc.", "之前：Initech Ltd.。现在：Acme Inc.。"],
  ["zh", "不急。", "之前：Initech Ltd.。现在：不急。"],
])("a value that ends with a full stop gets no second one, in %s with %s", async (language, now, line) => {
  const changed = change({ name: "exclude_companies", from: ["Initech Ltd."], to: [now] });
  const { log } = await openChat([message("Skip it."), step("prefs.save", "Change it", "done", changed)], undefined, fakeCore({ settings: { language } }));
  expect(log.getByText(line)).toBeTruthy();
});

test.each<[string, string[], string, string]>([
  ["jobs.apply", ["AI Engineer", "Halcyon Labs"], "Application started", "AI Engineer at Halcyon Labs"],
  ["applications.set_settled", ["AI Engineer", "Halcyon Labs"], "Application changed", "AI Engineer at Halcyon Labs"],
  ["applications.archive", ["AI Engineer", "Halcyon Labs"], "Archived", "AI Engineer at Halcyon Labs"],
  ["applications.remove", ["AI Engineer", "Halcyon Labs"], "Application removed", "AI Engineer at Halcyon Labs"],
  ["jobs.trash", ["AI Engineer", "Halcyon Labs"], "Trashed", "AI Engineer at Halcyon Labs"],
  ["jobs.restore", ["AI Engineer", "Halcyon Labs"], "Job brought back", "AI Engineer at Halcyon Labs"],
  ["jobs.set_referrer", ["AI Engineer", "Halcyon Labs"], "Referrer changed", "AI Engineer at Halcyon Labs"],
  ["sources.follow", ["https://jobs.lever.co/kestrel"], "Company followed", "jobs.lever.co/kestrel"],
  ["sources.unfollow", ["https://jobs.lever.co/kestrel"], "Company no longer followed", "jobs.lever.co/kestrel"],
])("the card of %s names what it is about", async (tool, about, kind, heading) => {
  const { log } = await openChat([message("Do it."), step(tool, "Do it", "done", { change: { source: tool.startsWith("sources.") ? "company" : null, about, can_undo: true, fields: [] } })]);
  expect(log.getByRole("region", { name: heading }).textContent).toMatch(new RegExp(`^${kind}, `));
});

test("a moved application says from where to where", async () => {
  const fields = [{ name: "stage", from: ["applied"], to: ["interviewing"] }];
  const { log } = await openChat([message("They replied."), step("applications.move", "Move it", "done", { change: { source: null, about: ["AI Engineer", "Halcyon Labs"], can_undo: true, fields } })]);
  expect(within(log.getByRole("region", { name: "AI Engineer at Halcyon Labs" })).getByText("Where it stands. Before: Applied. Now: Interviewing.")).toBeTruthy();
});

test("a settled application says so", async () => {
  const fields = [{ name: "is_settled", from: ["false"], to: ["true"] }];
  const { log } = await openChat([message("Settle it."), step("applications.set_settled", "Settle it", "done", { change: { source: null, about: ["AI Engineer", "Halcyon Labs"], can_undo: true, fields } })]);
  expect(within(log.getByRole("region", { name: "AI Engineer at Halcyon Labs" })).getByText("Settled. Before: Off. Now: On.")).toBeTruthy();
});

test("R1.18: the log and the cards break no accessibility rule, also from right to left", async () => {
  const { user, log } = await openChat(
    [message("Find jobs."), step("scan.run", "Scan the job boards", "stopped", { turn_id: "turn-0" }), { ...stop, turn_id: "turn-0" }, message("Plan it."), plan({ text: "Tailor the resume", state: "running", work: "tailor" }), step("prefs.save", "Change your search", "running", change({ name: "scan_every", from: ["day"], to: ["hour"] }))],
    running,
    fakeCore({ settings: { language: "ar" } }),
  );
  expect(log.getAllByRole("region")).toHaveLength(2);
  expect(await violations()).toEqual([]);
  await user.click(log.getAllByRole("button")[0] as HTMLElement);
  expect(await violations()).toEqual([]);
});
