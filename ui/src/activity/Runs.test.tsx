/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type Event, eventChannel, type RunLine } from "../api/types";
import { lasted } from "../discover/words";
import { violations } from "../tests/axe";
import { filled, ran, unused } from "../tests/fake-runs";
import { form } from "../tests/fake-sends";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { hintOf } from "../tests/hints";
import { application } from "../tests/tracker";

const broke = { code: "store_failed", detail: "the disk is full" };
const ended: Event = { type: "operation.changed", id: "a form", kind: "apply", state: "failed", progress: null, progress_note: null, error_code: null };

async function launch(core: FakeCore) {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(2026, 11, 15, 12) });
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  const sidebar = within((await screen.findAllByRole("navigation"))[0] as HTMLElement);
  await user.click(sidebar.getByRole("button", { name: "Activity" }));
  return { core, user };
}

async function open(...runs: readonly RunLine[]) {
  const core = fakeCore({ applications: [application("AI Engineer", "Halcyon Labs")] });
  core.runs.hold(...runs);
  const opened = await launch(core);
  await screen.findByRole("table", { name: "What ran" });
  return opened;
}

/** What a cell shows while no hint is open. */
function shown(cell: Element): string {
  const copy = cell.cloneNode(true) as Element;
  for (const hint of copy.querySelectorAll('[role="tooltip"]')) hint.remove();
  return copy.textContent;
}

function lines(): string[][] {
  return within(screen.getByRole("table", { name: "What ran" }))
    .getAllByRole("row")
    .slice(1)
    .map((row) => [...row.children].map(shown));
}

function column(at: number): (string | undefined)[] {
  return lines().map((line) => line[at]);
}

function tab(name: string): HTMLElement {
  return within(screen.getByRole("group", { name: "What to look at" })).getByRole("button", { name: new RegExp(`^${name}`) });
}

function pick(user: UserEvent, filter: string, option: string): Promise<void> {
  return user.selectOptions(screen.getByRole("combobox", { name: new RegExp(`^${filter}`) }), option);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

test("each run says what it was about, who started it, how long it took, what it cost and how it ended", async () => {
  await open(
    filled("Halcyon Labs", { took_ms: 9_140_000, used: { ...unused, calls: 3, paid: 3, spend_usd: 0.07 } }),
    ran("score", { runs: 1570, ended: "stopped", took_ms: null }),
    ran("score", { id: "1 score", company: "Oakridge", title: "Cook", used: { ...unused, calls: 1, plan: 1 } }),
    ran("chat", { chat: "Why is it stuck?", started_by: "user", ended: "working", took_ms: null }),
    ran("people_send", { person: "Rhea N.", company: "Northwind", title: "Pilot" }),
    ran("mail_check", { runs: 12_809, started_by: "schedule" }),
    ran("scan", { started_by: "agent", ended: "interrupted", took_ms: null }),
    ran("people_sign_in", { started_by: "user", ended: "failed", code: "form_stuck" }),
  );
  const when = "Dec 14, 9:42 AM";
  expect(lines()).toEqual([
    ["Fill and submit a formHalcyon Labs · AI Engineer", "Autopilot", when, "2h 32m", "$0.07", "Done"],
    ["Score jobsJobs: 1,570", "Autopilot", when, "", "", "Stopped"],
    ["Score jobsOakridge · Cook", "Autopilot", when, "38s", "On your plan", "Done"],
    ["Casey's answerWhy is it stuck?", "You", when, "", "", "Working"],
    ["Ask for a referralRhea N. · Northwind · Pilot", "Autopilot", when, "38s", "", "Done"],
    ["Check the mailboxChecks: 12,809", "A schedule", when, "38s", "", "Done"],
    ["Find jobs", "Casey", when, "", "", "Interrupted"],
    ["Sign in to LinkedInThe form did not go on to its next page.", "You", when, "38s", "", "Failed"],
  ]);
  expect(await violations()).toEqual([]);
});

test("how long a run took and what it cost stand at the end of their columns", async () => {
  await open(filled("Halcyon Labs"));
  const ending = within(screen.getByRole("table", { name: "What ran" }))
    .getAllByRole("row")
    .map((row) => [...row.children].flatMap(({ classList }, at) => (classList.contains("text-end!") ? [at] : [])));
  expect(ending).toEqual([
    [3, 4],
    [3, 4],
  ]);
});

test("a form says what it waits for, and only a failed one shows an error", async () => {
  await open(
    filled("Vellum", { ended: "needs_you", code: "captcha_shown" }),
    filled("Quokka", { ended: "not_confirmed", code: "submit_unconfirmed" }),
    filled("Tessera", { ended: "tested", code: "stopped_before_submit" }),
  );
  expect(lines().map(([what, , , , , end]) => [what, end])).toEqual([
    ["Fill and submit a formVellum · AI Engineer", "Needs you"],
    ["Fill and submit a formQuokka · AI Engineer", "Not confirmed"],
    ["Fill and submit a formTessera · AI Engineer", "Test run ended"],
  ]);
  expect(hintOf(screen.getByText("Not confirmed", { selector: "td span" }))).toBe("The app never sends it twice.");
});

test("a cost that nobody knows never reads $0.00, and a call on its way has no cost yet", async () => {
  await open(
    ran("tailor", { id: "1", used: { ...unused, calls: 2, unpriced: 2 } }),
    ran("tailor", { id: "2", used: { ...unused, calls: 2, unpriced: 1, plan: 1 } }),
    ran("tailor", { id: "3", used: { ...unused, calls: 1 } }),
    ran("tailor", { id: "4", used: { ...unused, calls: 1, local: 1 } }),
    ran("tailor", { id: "5", used: { ...unused, calls: 2, paid: 1, plan: 1, spend_usd: 0.006 } }),
  );
  expect(column(4)).toEqual(["Not known", "Not known", "", "$0.00", "$0.006"]);
});

test("a line opens its application or Referrals, and a run about neither opens nothing", async () => {
  const { user } = await open(filled("Halcyon Labs", { application_id: "AI Engineer" }), ran("people_find", { company: "Halcyon Labs" }), ran("scan"), filled("Gone", { application_id: null }));
  const table = within(screen.getByRole("table", { name: "What ran" }));
  const [ofForm, ofPeople, ...others] = table.getAllByRole("button");
  expect([hintOf(ofForm as HTMLElement), hintOf(ofPeople as HTMLElement), others.length]).toEqual(["Opens the application", "Opens Referrals", 0]);
  await user.click(ofPeople as HTMLElement);
  expect((await screen.findByRole("heading", { level: 1 })).textContent).toBe("Referrals");
  await user.click(screen.getByRole("button", { name: "Activity" }));
  await user.click(within(await screen.findByRole("table", { name: "What ran" })).getAllByRole("button")[0] as HTMLElement);
  expect(await screen.findByRole("heading", { name: "AI Engineer" })).toBeTruthy();
});

test("the 2 filters narrow the list by groups of kinds and of ends", async () => {
  const { core, user } = await open(filled("Halcyon Labs"), ran("tailor", { ended: "failed" }), ran("scan", { ended: "interrupted" }), filled("Vellum", { ended: "needs_you" }));
  await pick(user, "Kind", "Applications");
  await vi.waitFor(() => expect(lines()).toHaveLength(3));
  expect(tab("Runs").textContent).toBe("Runs ");
  await pick(user, "How it ended", "Did not finish");
  await vi.waitFor(() => expect(column(5)).toEqual(["Failed", "Needs you"]));
  await pick(user, "How it ended", "Working");
  expect(await screen.findByText("Nothing matches these filters.")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Clear all" }));
  await vi.waitFor(() => expect(lines()).toHaveLength(4));
  const asked = core.sent.filter(({ name }) => name === "runs.list").map(({ input }) => input);
  expect(asked.slice(-4)).toEqual([
    { kinds: ["tailor", "apply"], ended: null, offset: 0, limit: 10 },
    { kinds: ["tailor", "apply"], ended: ["needs_you", "not_confirmed", "tested", "stopped", "interrupted", "failed"], offset: 0, limit: 10 },
    { kinds: ["tailor", "apply"], ended: ["working"], offset: 0, limit: 10 },
    { kinds: null, ended: null, offset: 0, limit: 10 },
  ]);
});

test("the tabs count both lists, and each keeps its filters while the other shows", async () => {
  const core = fakeCore();
  core.runs.hold(...Array.from({ length: 1203 }, (_, at) => ran("scan", { id: String(at) })));
  core.sends.hold(form("Halcyon Labs"), form("Quokka"));
  const { user } = await launch(core);
  await vi.waitFor(() => expect([tab("Runs").textContent, tab("Sends").textContent]).toEqual(["Runs 1,203", "Sends 2"]));
  expect([tab("Runs"), tab("Sends")].map((one) => one.getAttribute("aria-pressed"))).toEqual(["true", "false"]);
  await pick(user, "Kind", "Discover");
  await user.click(tab("Sends"));
  expect(await screen.findByRole("table", { name: "What went out" })).toBeTruthy();
  expect(screen.queryByRole("table", { name: "What ran" })).toBeNull();
  await user.click(tab("Runs"));
  expect(screen.getByRole<HTMLSelectElement>("combobox", { name: /^Kind/ }).value).toBe("discover");
});

test("10 lines make a page, and a list that shrank shows its last page", async () => {
  const runs = Array.from({ length: 21 }, (_, at) => filled(`Company ${at + 1}`));
  const { core, user } = await open(...runs);
  expect(screen.getByText("1 to 10 of 21")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Older" }));
  await user.click(screen.getByRole("button", { name: "Older" }));
  expect(await screen.findByText("21 to 21 of 21")).toBeTruthy();
  core.runs.hold(...runs.slice(0, 20));
  await emit(eventChannel, ended);
  expect(await screen.findByText("11 to 20 of 20")).toBeTruthy();
});

test("a run that ends changes its line on the open screen, with no press", async () => {
  const { core } = await open(filled("Quokka", { ended: "working", took_ms: null }));
  core.runs.hold(filled("Quokka", { ended: "failed", code: "form_stuck" }));
  await emit(eventChannel, ended);
  await vi.waitFor(() => expect(column(5)).toEqual(["Failed"]));
});

test("before the first run the screen says so and starts a scan", async () => {
  const { core, user } = await launch(fakeCore());
  expect(await screen.findByRole("heading", { name: "Nothing has run yet" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Scan now" }));
  expect(core.sent.some(({ name }) => name === "scan.run")).toBe(true);
});

test("a list that the app cannot read says so, and the lines on the screen stay", async () => {
  const { core, user } = await open(filled("Halcyon Labs"));
  core.refusals.set("runs.list", broke);
  await emit(eventChannel, ended);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The app could not read what ran");
  expect(lines()).toHaveLength(1);
  core.refusals.delete("runs.list");
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  await vi.waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("a time is given in its 2 largest units", () => {
  expect([400, 59_000, 444_000, 3_600_000, 9_140_000].map((ms) => lasted("en", ms, "narrow"))).toEqual(["1s", "59s", "7m 24s", "1h", "2h 32m"]);
  expect(lasted("en", 3_660_000)).toBe("1 hour 1 minute");
});
