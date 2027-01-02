/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type CallPrice, type ErrorCode, eventChannel, type Event, type Fit, type Hold, type Job, type JobList, type JobRow, type LastScan, type Operation, type OperationState, type ResumeState, type Scoring, type ScoringRun, type Sources, type UsageSummary } from "../api/types";
import { hintOf } from "../tests/hints";
import { choices } from "../tests/fake-referrals";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";
import { violations } from "../tests/axe";
import { filled } from "../tests/filled";
import { payers, pays } from "../tests/payers";
import { fit, job, jobList as list, key8, row } from "../tests/jobs";
import { application } from "../tests/tracker";

const day = 86_400_000;
const now = Date.now();
const broke = { code: "store_failed", detail: "the disk is full" };
const greenhouse = { url: "https://boards.greenhouse.io/halcyon", source: "greenhouse", company: "Halcyon Labs", last_read: { at: now, jobs: 3, not_wanted: 0, failure: null } };
const lever = { url: "https://jobs.lever.co/kestrel", source: "lever", company: "Kestrel Data", last_read: { at: now, jobs: 0, not_wanted: 0, failure: "board_closed" } };

const lastScan: LastScan = { read: 2, new_jobs: 3, unread: [], read_none: false, not_wanted: 0, is_search_old: false, empty_titles: [] };
const daily = { job_boards: [], company_systems: 0, missing: [], scan_every: "day", next_scan_at: null } satisfies Partial<Sources>;
const unreadBoards = (number: number): LastScan["unread"] => Array.from({ length: number }, (_, at) => ({ url: `https://jobs.lever.co/acme${at}`, source: "lever", company: `Acme ${at}`, failure: "board_unreachable" }));

const named = (number: number, from = "job"): string[] => Array.from({ length: number }, (_, at) => `${from}-${at}`);
const going = (scored: number, total: number, more: Partial<ScoringRun> = {}): ScoringRun => ({ scored, total, most_usd: total * 0.08, waits_for: null, is_resumed: false, ...more });

const rows = [
  row("1", "AI Engineer", { is_new: true, is_duplicate: true, pay: { min: 90_000, max: 120_000, currency: "EUR", text: "€90,000 to €120,000" } }),
  row("2", "Backend Engineer", { company: "Kestrel Data", source: "lever", pay: { min: null, max: null, currency: null, text: "competitive" } }),
  row("3", "Data Engineer", { is_older: true }),
];

function scan(state: Operation["state"], more: Partial<Operation> = {}): Operation {
  return {
    id: "scan-1",
    kind: "scan",
    state,
    requested_by: "user",
    created_at: now,
    started_at: now,
    finished_at: state === "running" ? null : now,
    progress: null,
    progress_note: null,
    error_code: null,
    retried_as: null,
    application_id: null,
    contact_id: null,
    job_id: null,
    ...more,
  };
}

function scans(core: FakeCore, ...operations: Operation[]): void {
  core.answers.set("operations.list", { operations, total: operations.length });
}

function full(kept: Parameters<typeof fakeCore>[0] = {}): FakeCore {
  const core = fakeCore(kept);
  core.answers.set("jobs.list", list(rows));
  core.answers.set("jobs.get", job());
  core.answers.set("sources.list", { sources: [greenhouse, lever], last_scan: lastScan, ...daily });
  scans(core, scan("succeeded"));
  scoring(core, {});
  return core;
}

function scoring(core: FakeCore, more: Partial<Scoring>): void {
  const status: Scoring = { missing: null, run: null, ended: null, ...more };
  for (const name of ["scoring.status", "scoring.run", "scoring.stop"] as const) core.answers.set(name, status);
}

async function launch(core: FakeCore = full(), width = 1280) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay({ width });
  await openPage();
  await screen.findAllByRole("navigation");
  await vi.waitFor(() => expect(screen.getByRole("main").getAttribute("aria-busy")).toBe("false"));
  return { core, user: userEvent.setup() };
}

function moved(state: OperationState, kind = "scan"): Promise<void> {
  const event: Event = { type: "operation.changed", id: "scan-1", kind, state, progress: null, progress_note: null, error_code: null };
  return emit(eventChannel, event);
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function press(name: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

function titles(): string[] {
  const jobs = within(screen.getByRole("list", { name: "Jobs found" }));
  return jobs.getAllByRole("button").map((button) => button.querySelector("span[dir]")?.textContent ?? "");
}

function jobButton(title: string): HTMLButtonElement {
  const jobs = within(screen.getByRole("list", { name: "Jobs found" }));
  return jobs.getByRole<HTMLButtonElement>("button", { name: new RegExp(title) });
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("with no company followed, Scan now starts a scan, and the list shows grey rows until the first job lands", async () => {
  const { core, user } = await launch(fakeCore());
  expect(screen.getByText("No jobs yet")).toBeTruthy();
  expect(screen.getByText("No scan yet.")).toBeTruthy();
  expect(press("Scan now").disabled).toBe(false);

  core.answers.set("scan.run", scan("queued"));
  scans(core, scan("running", { progress_note: "3/360/0" }));
  await user.click(press("Scan now"));
  expect(await screen.findByText("Scanning, 3 of 360 sources. Jobs found: 0")).toBeTruthy();
  expect(press("Scan now").disabled).toBe(true);
  expect(sent(core, "scan.run")).toEqual([{}]);
  expect(screen.queryByText("No jobs yet")).toBeNull();
  expect(document.querySelectorAll("[data-skeleton]")).toHaveLength(2);

  scans(core, scan("running", { progress_note: "60/360/2300" }));
  core.answers.set("jobs.list", list(rows));
  core.answers.set("jobs.get", job());
  await moved("running");
  expect(await screen.findByText("Scanning, 60 of 360 sources. Jobs found: 2,300")).toBeTruthy();
  expect(titles()).toEqual(["AI Engineer", "Backend Engineer"]);
  expect(await screen.findByRole("article", { name: "AI Engineer" })).toBeTruthy();
  expect(document.querySelectorAll("[data-skeleton]")).toHaveLength(0);
});

test("the user follows a company by its name or its link, the app says which one it is, and a scan reads it", async () => {
  const { core, user } = await launch(fakeCore());
  await user.click(press("Companies you follow"));
  const dialog = within(screen.getByRole("dialog", { name: "Companies you follow" }));
  const { className } = dialog.getByRole("heading", { name: "Companies you follow" });
  expect(className, "ui.md section 3.2: a dialog's title has no letter spacing").toBe("text-18 font-extrabold");
  const field = dialog.getByRole<HTMLInputElement>("textbox", { name: "A company's name, or a link to its job board" });
  core.answers.set("sources.follow", { url: greenhouse.url, source: "greenhouse", company: "Halcyon Labs", was_followed: false });
  core.answers.set("scan.run", scan("queued"));
  core.answers.set("sources.list", { sources: [{ ...greenhouse, last_read: null }], last_scan: null, ...daily });
  await user.type(field, " halcyon {Enter}");
  expect(await dialog.findByText("You follow Halcyon Labs now.")).toBeTruthy();
  expect(dialog.getByText("Greenhouse · Not read yet")).toBeTruthy();
  expect(field.value).toBe("");
  expect(sent(core, "scan.run")).toEqual([{}]);

  core.answers.set("sources.follow", { url: greenhouse.url, source: "greenhouse", company: null, was_followed: true });
  await user.type(field, `${greenhouse.url}/jobs/1{Enter}`);
  expect(await dialog.findByText("You already follow boards.greenhouse.io/halcyon.")).toBeTruthy();
  expect(dialog.queryByText("You follow Halcyon Labs now.")).toBeNull();
  expect(sent(core, "sources.follow")).toEqual([{ company: "halcyon" }, { company: `${greenhouse.url}/jobs/1` }]);
  expect(sent(core, "scan.run")).toEqual([{}]);
});

test("when the scan left out every job, Discover says none matches, and its button opens Job search", async () => {
  const core = fakeCore();
  core.answers.set("sources.list", { sources: [{ ...greenhouse, last_read: { ...greenhouse.last_read, not_wanted: 3 } }], last_scan: { ...lastScan, not_wanted: 900 }, ...daily });
  scans(core, scan("succeeded"));
  const { user } = await launch(core);
  expect(screen.getByText("No new job matches your job search")).toBeTruthy();
  await user.click(press("Companies you follow"));
  expect(await screen.findByText("Left out, because they do not match your job search: 3")).toBeTruthy();
  await user.click(press("Close"));
  await user.click(press("Change your job search"));
  expect(await screen.findByRole("heading", { level: 2, name: "Job search" })).toBeTruthy();
  expect(await screen.findByRole("combobox", { name: "Add a title" })).toBeTruthy();
});

test("a name the app does not know stays in the field with what to paste, and no scan starts", async () => {
  const core = fakeCore();
  core.refusals.set("sources.follow", { code: "board_unknown", detail: "example.com" });
  const { user } = await launch(core);
  await user.click(press("Companies you follow"));
  const field = screen.getByRole<HTMLInputElement>("textbox", { name: "A company's name, or a link to its job board" });
  await user.type(field, "https://example.com{Enter}");
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toBe("The app knows no job board by this name or link. Open 1 of the company's job postings and paste its address here.");
  expect(field.value).toBe("https://example.com");
  expect(sent(core, "scan.run")).toEqual([]);
});

test("each row shows the title, the company, the place, the date, the board and the pay, and the first job opens", async () => {
  await launch();
  const first = jobButton("AI Engineer");
  expect(first.textContent).toBe("HAI EngineerHalcyon Labs · Berlin2d ago · Greenhouse · €90K–€120KNewDuplicate–");
  expect(jobButton("Backend Engineer").textContent).toContain("Lever · competitive");
  expect(first.getAttribute("aria-current")).toBe("true");
  const detail = within(await screen.findByRole("article", { name: "AI Engineer" }));
  expect(detail.getByText("Halcyon Labs · Berlin · Hybrid")).toBeTruthy();
  expect(detail.getByText("Posted 2 days ago on Greenhouse")).toBeTruthy();
  expect(detail.getByText("€90K–€120K a year")).toBeTruthy();
  expect(detail.getByText("Build the agents.")).toBeTruthy();
  expect(detail.getAllByRole("listitem").map((item) => item.textContent)).toEqual(["Write Rust", "Ship weekly"]);
  expect(press("Discover").textContent).toBe("Discover3");
});

test.each([
  [{ min: 90_000, max: null, currency: "EUR", text: "" }, "From €90K a year"],
  [{ min: null, max: 90_000, currency: "EUR", text: "" }, "Up to €90K a year"],
  [{ min: 90_000, max: 90_000, currency: "EUR", text: "" }, "€90K a year"],
  [{ min: 90_000, max: null, currency: null, text: "90,000 a year" }, "90,000 a year"],
])("the detail of a job that pays %j says %s", async (pay, words) => {
  const core = full();
  core.answers.set("jobs.get", job({ pay, location: "Remote, India", workplace: "remote" }));
  await launch(core);
  const detail = within(await screen.findByRole("article"));
  expect(detail.getByText(words)).toBeTruthy();
  expect(detail.getByText("Halcyon Labs · Remote, India")).toBeTruthy();
});

test("R5.29: older jobs wait in a fold that is closed at first", async () => {
  const { user } = await launch();
  expect(titles()).toEqual(["AI Engineer", "Backend Engineer"]);
  const fold = screen.getByRole("button", { name: /Show older jobs/ });
  expect(fold.getAttribute("aria-expanded")).toBe("false");
  await user.click(fold);
  expect(titles()).toEqual(["AI Engineer", "Backend Engineer", "Data Engineer"]);
  expect(fold.getAttribute("aria-expanded")).toBe("true");
  expect(fold.textContent).toBe("Hide older jobs1");
});

test("the tab counts the jobs that the list shows, with the older ones once the user opens them", async () => {
  const { core, user } = await launch();
  expect(screen.getByRole("button", { name: /^All/ }).textContent).toBe("All 2");
  core.answers.set("jobs.list", list(rows, { counts: { all: 3, new: 1, closed: 0, trashed: 0, left_out: 0 } }));
  await user.click(screen.getByRole("button", { name: /Show older jobs/ }));
  await vi.waitFor(() => expect(screen.getByRole("button", { name: /^All/ }).textContent).toBe("All 3"));
  expect(titles()).toHaveLength(3);
});

test("R5.29: only the fold at the end of the list names the older jobs", async () => {
  await launch();
  const fold = screen.getByRole("button", { name: /Show older jobs/ });
  expect(fold.textContent).toBe("Show older jobs1");
  expect(screen.getAllByText(/older|14 days/)).toEqual([fold]);
  expect(await violations()).toEqual([]);
});

test("the title and the company of each job are whole in their tooltips", async () => {
  await launch();
  const first = within(screen.getByRole("list", { name: "Jobs found" })).getAllByRole("button")[0] as HTMLElement;
  expect([...first.querySelectorAll("[title]")].slice(0, 2).map((part) => [part.textContent, part.getAttribute("title")])).toEqual(
    [within(first).getByText("AI Engineer"), within(first).getByText(/^Halcyon Labs/)].map(({ textContent }) => [textContent, textContent]),
  );
});

test("Filters shows and hides the older jobs too, and Clear all hides them again", async () => {
  const { user } = await launch();
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  const filters = within(screen.getByRole("dialog", { name: "Filters" }));
  const older = filters.getByRole("switch", { name: "Show older jobs" });
  expect([(older as HTMLInputElement).checked, hintOf(older)]).toEqual([false, "Older jobs: posted more than 14 days ago"]);
  await user.hover(older);
  expect(filters.getByRole("switch", { name: "Show older jobs" })).toBe(older);
  await user.click(older);
  expect(await screen.findByRole("button", { name: /Data Engineer/ })).toBeTruthy();
  await user.click(filters.getByRole("button", { name: "Clear all" }));
  await vi.waitFor(() => expect(screen.queryByRole("button", { name: /Data Engineer/ })).toBeNull());
});

test("Filters offers no older jobs while the list has none", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows.slice(0, 2)));
  const { user } = await launch(core);
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  expect(screen.queryByRole("switch", { name: "Show older jobs" })).toBeNull();
});

test("R5.34: with the older jobs open the core orders them too, and the fold closes again when a page has only older ones", async () => {
  const { core, user } = await launch();
  const [newest, , older] = rows as [JobRow, JobRow, JobRow];
  core.answers.set("jobs.list", list([older], { counts: { all: 300, new: 1, closed: 0, trashed: 0, left_out: 0 }, older: 120 }));
  await user.click(screen.getByRole("button", { name: /Show older jobs/ }));
  await vi.waitFor(() => expect(titles()).toEqual(["Data Engineer"]));
  expect(sent(core, "jobs.list").at(-1)).toMatchObject({ shows_older: true });
  core.answers.set("jobs.list", list([newest, older]));
  await user.click(screen.getByRole("button", { name: /Hide older jobs/ }));
  await vi.waitFor(() => expect(sent(core, "jobs.list").at(-1)).toMatchObject({ shows_older: false }));
  await vi.waitFor(() => expect(titles()).toEqual(["AI Engineer"]));
});

test("the Closed tab lists the jobs their boards took down, each with its mark", async () => {
  const { core, user } = await launch();
  core.answers.set("jobs.list", list([row("4", "Nurse", { is_closed: true })], { counts: { all: 3, new: 1, closed: 1, trashed: 0, left_out: 0 } }));
  await user.click(screen.getByRole("button", { name: /^Closed ?1$/ }));
  await vi.waitFor(() => expect(titles()).toEqual(["Nurse"]));
  expect(within(jobButton("Nurse")).getByText("Closed")).toBeTruthy();
  expect(sent(core, "jobs.list").at(-1)).toMatchObject({ tab: "closed" });
});

test("a tab with only older jobs shows them with no fold, and opens the first", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows.filter((job) => job.is_older)));
  await launch(core);
  expect(titles()).toEqual(["Data Engineer"]);
  expect(jobButton("Data Engineer").getAttribute("aria-current")).toBe("true");
  expect(screen.queryByRole("button", { name: /Show older jobs/ })).toBeNull();
});

test("the list counts the jobs its filters hide, and 1 press shows them and keeps the search", async () => {
  const core = full();
  const { user } = await launch(core);
  expect(screen.queryByText(/^Jobs your filters hide/)).toBeNull();
  await user.type(screen.getByRole("searchbox", { name: "Search jobs" }), "e");
  core.answers.set("jobs.list", list(rows, { hidden: 2067 }));
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  const filters = within(screen.getByRole("dialog", { name: "Filters" }));
  await user.click(filters.getByRole("button", { name: "30 days" }));
  await user.click(filters.getByRole("switch", { name: "Only jobs that list pay" }));
  await user.click(filters.getByRole("button", { name: "Done" }));
  expect(await screen.findByText("Jobs your filters hide: 2,067")).toBeTruthy();
  expect(await violations()).toEqual([]);

  core.answers.set("jobs.list", list(rows));
  await user.click(press("Jobs your filters hide: 2,067 Show them"));
  await vi.waitFor(() => expect(screen.queryByText(/^Jobs your filters hide/)).toBeNull());
  expect(sent(core, "jobs.list").at(-1)).toMatchObject({ search: "e", posted_within_days: null, only_with_pay: false });
});

test("R5.37: a job with an unclear place says so, the list counts them, and Filters or 1 press hides them", async () => {
  const core = full();
  const unclear = row("2", "Backend Engineer", { is_place_unclear: true });
  const counts = { all: 4111, new: 1366, closed: 0, trashed: 0, left_out: 0 };
  core.answers.set("jobs.list", list([rows[0] as JobRow, unclear], { unclear: 1361, unclear_unread: 1178, counts }));
  const { user } = await launch(core);
  expect(jobButton("Backend Engineer").textContent).toContain("Place unclear");
  expect(jobButton("AI Engineer").textContent).not.toContain("Place unclear");
  const unread = "Of these, the app has not read yet: 1,178";
  expect(screen.getByText(`Jobs: 2,750, and 1,361 with an unclear place · ${unread}`)).toBeTruthy();
  expect(await violations()).toEqual([]);

  let answer = (): void => undefined;
  core.holds.set("jobs.list", new Promise((resolve) => (answer = resolve)));
  await user.click(screen.getByRole("button", { name: /^New/ }));
  expect(screen.getByRole("button", { name: /^New/ }).getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByText(`Jobs: 2,750, and 1,361 with an unclear place · ${unread}`), "the list is still the one of All").toBeTruthy();
  answer();
  await screen.findByText(`Jobs: 5, and 1,361 with an unclear place · ${unread}`);

  core.answers.set("jobs.list", list(rows.slice(0, 1), { hidden: 1361, unclear: 1361, unclear_unread: 1178 }));
  await user.click(press(`Jobs: 5, and 1,361 with an unclear place · ${unread} Hide them`));
  await vi.waitFor(() => expect(titles()).toEqual(["AI Engineer"]));
  expect(sent(core, "jobs.list").at(-1)).toMatchObject({ hide_unclear_places: true });
  expect(screen.queryByText(/with an unclear place/)).toBeNull();
  expect(screen.getByText("Jobs your filters hide: 1,361")).toBeTruthy();
  expect(press("Remove filter: No unclear places")).toBeTruthy();

  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  const filters = within(screen.getByRole("dialog", { name: "Filters" }));
  expect(filters.getByText(`Jobs with an unclear place: 1,361 · ${unread}`), "the filter says what it hides").toBeTruthy();
  const show = filters.getByRole("switch", { name: "Show jobs with an unclear place" });
  expect(show).toHaveProperty("checked", false);
  expect(await violations()).toEqual([]);
  await user.click(show);
  await vi.waitFor(() => expect(sent(core, "jobs.list").at(-1)).toMatchObject({ hide_unclear_places: false }));
  expect(show).toHaveProperty("checked", true);
});

test("R5.37: a list with no sure job never says that it has 0 jobs", async () => {
  const core = full();
  core.answers.set("jobs.list", list([row("2", "Backend Engineer", { is_place_unclear: true })], { counts: { all: 506, new: 0, closed: 0, trashed: 0, left_out: 0 }, unclear: 506 }));
  const { user } = await launch(core);
  expect(press("Jobs with an unclear place: 506 Hide them")).toBeTruthy();
  expect(screen.queryByText(/Jobs: 0/)).toBeNull();
  expect(screen.queryByText(/has not read yet/)).toBeNull();
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  expect(within(screen.getByRole("dialog", { name: "Filters" })).getByText("Jobs with an unclear place: 506")).toBeTruthy();
});

test("R5.33: a search, a tab, a filter and the order each ask the core, and the list is what it answers", async () => {
  const { core, user } = await launch();
  const last = () => sent(core, "jobs.list").at(-1);
  expect(last()).toEqual({ tab: "all", search: "", posted_within_days: null, without_workplaces: [], only_with_pay: false, hide_unclear_places: false, min_score: null, sort: "best_match", reversed: false, shows_older: false, limit: 100 });

  core.answers.set("jobs.list", list([rows[1] as JobRow]));
  await user.type(screen.getByRole("searchbox", { name: "Search jobs" }), "back");
  await vi.waitFor(() => expect(titles()).toEqual(["Backend Engineer"]));
  expect(last()).toMatchObject({ search: "back" });

  await user.click(screen.getByRole("button", { name: /^New ?1$/ }));
  await user.click(press("Highest first"));
  await vi.waitFor(() => expect(last()).toMatchObject({ sort: "best_match", reversed: true }));
  await user.selectOptions(screen.getByRole("combobox", { name: "Sort by" }), "Newest");
  await vi.waitFor(() => expect(last()).toMatchObject({ sort: "newest", reversed: false }));
  await user.click(press("Newest first"));
  expect(press("Oldest first")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  const filters = within(screen.getByRole("dialog", { name: "Filters" }));
  expect(filters.getAllByRole("button", { name: "Any", pressed: true })).toHaveLength(2);
  expect(filters.queryByText(/^Jobs with an unclear place/), "the core counts no such job").toBeNull();
  await user.click(filters.getByRole("button", { name: "30 days" }));
  await vi.waitFor(() => expect(last()).toMatchObject({ posted_within_days: 30 }));
  await user.click(press("Remove filter: Posted within: 30 days"));
  await vi.waitFor(() => expect(last()).toMatchObject({ posted_within_days: null }));
  await user.click(filters.getByRole("button", { name: "24 hours" }));
  await user.click(filters.getByRole("button", { name: "75" }));
  await user.click(filters.getByRole("button", { name: "Remote" }));
  await user.click(filters.getByRole("switch", { name: "Only jobs that list pay" }));
  const wanted = { tab: "new", search: "back", posted_within_days: 1, without_workplaces: ["remote"], only_with_pay: true, hide_unclear_places: false, min_score: 75, sort: "newest", reversed: true, shows_older: false, limit: 100 };
  await vi.waitFor(() => expect(last()).toEqual(wanted));
  expect(press("Remove filter: No Remote")).toBeTruthy();
  expect(press("Remove filter: Lists pay")).toBeTruthy();
  expect(press("Remove filter: Score 75+")).toBeTruthy();

  await user.click(filters.getByRole("button", { name: "Clear all" }));
  await vi.waitFor(() => expect(last()).toEqual({ ...wanted, posted_within_days: null, without_workplaces: [], only_with_pay: false, min_score: null }));
  await user.click(filters.getByRole("button", { name: "Done" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  await user.click(screen.getByRole("dialog", { name: "Filters" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("R5.33: the count beside Discover is the whole list, and only the tabs follow the filters and the search", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { counts: { all: 28, new: 5, closed: 0, trashed: 4, left_out: 0 }, hidden: 90, unfiltered: 118 }));
  const { user } = await launch(core);
  expect(press("Discover").textContent).toBe("Discover118");
  expect(screen.getByRole("button", { name: "All 28" })).toBeTruthy();
  expect(screen.getByText("Jobs your filters hide: 90")).toBeTruthy();
  core.answers.set("jobs.list", list(rows, { counts: { all: 3, new: 1, closed: 0, trashed: 0, left_out: 0 }, unfiltered: 118 }));
  await user.type(screen.getByRole("searchbox", { name: "Search jobs" }), "k");
  expect(await screen.findByRole("button", { name: "All 3" })).toBeTruthy();
  expect(press("Discover").textContent).toBe("Discover118");
});

test("the search box leaves the words as the candidate types them", async () => {
  await launch();
  const { autocapitalize, autocorrect, spellcheck } = Object.fromEntries([...screen.getByRole("searchbox", { name: "Search jobs" }).attributes].map(({ name, value }) => [name, value]));
  expect({ autocapitalize, autocorrect, spellcheck }).toEqual({ autocapitalize: "off", autocorrect: "off", spellcheck: "false" });
});

test("the count beside Discover follows a job search that changes in Settings", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { counts: { all: 50, new: 0, closed: 0, trashed: 0, left_out: 142 }, unfiltered: 50 }));
  const { user } = await launch(core);
  await openSettings(user);
  await user.click(press("Job search"));
  core.answers.set("jobs.list", list(rows, { counts: { all: 192, new: 0, closed: 0, trashed: 0, left_out: 0 }, unfiltered: 192 }));
  await user.type(await screen.findByRole("combobox", { name: "Add a title" }), "PM{Enter}");
  await vi.waitFor(() => expect(press("Discover").textContent).toBe("Discover192"));
});

test("the count beside Discover follows a new country in Settings, and a new theme asks for no jobs", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { unfiltered: 50 }));
  const { user } = await launch(core);
  await openSettings(user);
  const asked = (): number => core.sent.filter(({ name }) => name === "jobs.list").length;
  const before = asked();
  await user.click(screen.getByRole("radio", { name: "Dark" }));
  await vi.waitFor(() => expect(document.documentElement.dataset["theme"]).toBe("dark"));
  expect(asked()).toBe(before);
  core.answers.set("jobs.list", list(rows, { unfiltered: 192 }));
  await user.selectOptions(screen.getByRole("combobox", { name: "Your country" }), "Germany");
  await vi.waitFor(() => expect(press("Discover").textContent).toBe("Discover192"));
});

test("a search that finds nothing empties the right side too, and the next one opens its first job", async () => {
  const { core, user } = await launch();
  await screen.findByRole("article");
  core.answers.set("jobs.list", list([], { unfiltered: 3 }));
  await user.type(screen.getByRole("searchbox", { name: "Search jobs" }), "z");
  await vi.waitFor(() => expect(screen.queryByRole("article")).toBeNull());
  core.answers.set("jobs.list", list(rows));
  await user.clear(screen.getByRole("searchbox", { name: "Search jobs" }));
  expect(await screen.findByRole("article", { name: "AI Engineer" })).toBeTruthy();
});

test("R5.10: after the job search changes, Discover shows the jobs it leaves out with what they miss, and scans", async () => {
  const core = full();
  core.answers.set("sources.list", { sources: [], last_scan: { ...lastScan, is_search_old: true }, ...daily });
  const counts = { all: 1, new: 0, closed: 0, trashed: 0, left_out: 2 };
  core.answers.set("jobs.list", list(rows.slice(0, 1), { counts }));
  const { user } = await launch(core);
  expect(screen.getByText(/^Your job search changed/).textContent).not.toMatch(/\d/);

  const left = [row("2", "Backend Engineer", { misses: "title" }), row("3", "Data Engineer", { misses: "place" })];
  core.answers.set("jobs.list", list(left, { counts }));
  core.answers.set("jobs.get", job({ id: "2", title: "Backend Engineer", misses: "title" }));
  await user.click(screen.getByRole("button", { name: "Left out 2" }));
  await vi.waitFor(() => expect(titles()).toEqual(["Backend Engineer", "Data Engineer"]));
  expect(sent(core, "jobs.list").at(-1)).toMatchObject({ tab: "left_out" });
  const tabs = screen.getByRole("group", { name: "Job state" });
  expect(tabs.classList.contains("flex-wrap"), "5 tabs stay on 1 line").toBe(false);
  expect(tabs.parentElement?.classList.contains("overflow-x-auto"), "a tab that finds no room scrolls into sight").toBe(true);
  const each = within(tabs).getAllByRole("button");
  expect(each.map(({ textContent }) => textContent), "the count is on the line of the name").toEqual(["All 1", "New 0", "Closed 0", "Trashed 0", "Left out 2"]);
  expect(each.filter(({ classList }) => !classList.contains("shrink-0") || classList.contains("flex-col")), "every tab shows its whole name").toEqual([]);
  expect(within(tabs).getByRole("button", { pressed: true }).textContent).toBe("Left out 2");
  await user.click(jobButton("Backend Engineer"));
  expect(await screen.findByRole("article", { name: "Backend Engineer" })).toBeTruthy();
  expect(jobButton("Backend Engineer").textContent).toContain("Misses: Job titles");
  expect(jobButton("Data Engineer").textContent).toContain("Misses: Places");

  const none = { ...counts, left_out: 0 };
  core.answers.set("jobs.list", list([], { counts: none }));
  await user.type(screen.getByRole("searchbox", { name: "Search jobs" }), "z");
  const tab = await screen.findByRole("button", { name: "Left out 0" });
  expect(tab.getAttribute("aria-pressed")).toBe("true");
  core.answers.set("jobs.list", list(left, { counts }));
  await user.clear(screen.getByRole("searchbox", { name: "Search jobs" }));

  core.answers.set("scan.run", scan("queued"));
  scans(core, scan("running", { progress_note: "0/2/0" }));
  await user.click(screen.getByRole("button", { name: "Scan now" }));
  expect(sent(core, "scan.run")).toEqual([{}]);
  await vi.waitFor(() => expect(screen.queryByText(/^Your job search changed/)).toBeNull());
});

const unread = { id: "3", title: "Data Engineer", misses: "place", description: "", is_unread: true } as const;

/** The tab of a core with 1 job left out for its place, whose text the scan left on the board. */
async function launchLeftOut() {
  const core = full();
  const counts = { all: 3, new: 1, closed: 0, trashed: 0, left_out: 1 };
  core.answers.set("jobs.list", list(rows, { counts }));
  core.answers.set("jobs.read", job({ ...unread, description: "Move the data.", is_unread: false }));
  const { user } = await launch(core);
  await screen.findByRole("article");
  core.answers.set("jobs.list", list([row("3", "Data Engineer", { misses: "place" })], { counts }));
  await user.click(press("Left out 1"));
  await vi.waitFor(() => expect(titles()).toEqual(["Data Engineer"]));
  core.answers.set("jobs.get", job(unread));
  return { core, user };
}

test("R5.10: a left-out job says what it misses, gets its text from the board, and comes back to the list", async () => {
  const { core, user } = await launchLeftOut();
  let read = (): void => undefined;
  core.holds.set("jobs.read", new Promise((resolve) => (read = resolve)));
  await user.click(jobButton("Data Engineer"));
  const pane = await screen.findByRole("article", { name: "Data Engineer" });
  expect(within(pane).getByText(/^Left out\./).parentElement?.textContent).toContain("It misses this part of your job search: Places.");
  expect(within(pane).getByText("The app is reading the posting on Greenhouse.").getAttribute("role")).toBe("status");
  expect(within(pane).queryByRole("region", { name: "Fit" }), "nobody read the text yet").toBeNull();
  const asked = sent(core, "jobs.get").length;
  await moved("succeeded");
  await vi.waitFor(() => expect(sent(core, "jobs.get").length).toBeGreaterThan(asked));

  core.answers.set("jobs.get", job({ ...unread, description: "Move the data.", is_unread: false }));
  read();
  expect(await screen.findByText("Move the data.")).toBeTruthy();
  expect(screen.queryByText(/is reading the posting/)).toBeNull();
  expect(sent(core, "jobs.read"), "1 read, whatever asks for the job again").toEqual([{ id: "3" }]);

  core.answers.set("jobs.restore", job({ id: "3", title: "Data Engineer" }));
  core.answers.set("jobs.get", job({ id: "3", title: "Data Engineer" }));
  await user.click(press("Bring it back"));
  await vi.waitFor(() => expect(screen.queryByText(/^Left out\./)).toBeNull());
  expect(sent(core, "jobs.restore")).toEqual([{ id: "3" }]);
});

test("R5.10: a posting that is gone says so, asks again only when the user does, and says nothing on another job", async () => {
  const { core, user } = await launchLeftOut();
  core.refusals.set("jobs.read", { code: "posting_closed", detail: "gone" });
  const row3 = { misses: "place", text_error: "posting_closed" } as const;
  core.answers.set("jobs.list", list([row("3", "Data Engineer", row3)]));
  await user.click(jobButton("Data Engineer"));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The app did not read the posting");
  expect(alert.textContent).toContain("The job board closed this posting.");
  await vi.waitFor(() => expect(jobButton("Data Engineer").textContent).toContain("Posting did not load"));
  expect(screen.getByText("From Greenhouse"), "the app has not read it").toBeTruthy();
  expect(screen.queryByText(/is reading the posting/)).toBeNull();
  await moved("succeeded");
  expect(sent(core, "jobs.read")).toHaveLength(1);
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  await vi.waitFor(() => expect(sent(core, "jobs.read")).toHaveLength(2));
  await screen.findByRole("alert");

  core.answers.set("jobs.list", list(rows));
  core.answers.set("jobs.get", job());
  await user.click(screen.getByRole("button", { name: /^All/ }));
  await vi.waitFor(() => expect(titles()).toContain("AI Engineer"));
  await user.click(jobButton("AI Engineer"));
  await screen.findByRole("article", { name: "AI Engineer" });
  expect(screen.queryByRole("alert")).toBeNull();
});

test("R5.10: a posting that fails after the user opened another job says nothing there", async () => {
  const { core, user } = await launchLeftOut();
  let answer = (): void => undefined;
  core.holds.set("jobs.read", new Promise((resolve) => (answer = resolve)));
  core.refusals.set("jobs.read", { code: "posting_closed", detail: "gone" });
  await user.click(jobButton("Data Engineer"));
  await screen.findByText("The app is reading the posting on Greenhouse.");
  core.answers.set("jobs.list", list(rows));
  core.answers.set("jobs.get", job());
  await user.click(screen.getByRole("button", { name: /^All/ }));
  await vi.waitFor(() => expect(titles()).toContain("AI Engineer"));
  await user.click(jobButton("AI Engineer"));
  await screen.findByRole("article", { name: "AI Engineer" });
  answer();
  const asked = sent(core, "jobs.get").length;
  await moved("succeeded");
  await vi.waitFor(() => expect(sent(core, "jobs.get").length).toBeGreaterThan(asked));
  expect(screen.queryByRole("alert")).toBeNull();
});

test("R5.2: a job whose posting did not load or says too little says so in its row", async () => {
  const core = full();
  const failed = row("2", "Backend Engineer", { text_error: "board_unreadable" });
  const short = row("3", "Data Engineer", { is_text_short: true });
  core.answers.set("jobs.list", list([rows[0] as JobRow, failed, short]));
  await launch(core);
  const [why, little] = ["Posting did not load", "Too little text"];
  expect(within(jobButton("Backend Engineer")).getByText(why).title).toBe("The app could not read what this job board sent.");
  expect(jobButton("Backend Engineer").textContent).not.toContain(little);
  expect(jobButton("Data Engineer").textContent).toContain(little);
  expect(jobButton("Data Engineer").textContent).not.toContain(why);
  expect(jobButton("AI Engineer").textContent).not.toMatch(/did not load|little text/);
  expect(await violations()).toEqual([]);
});

test("a left-out job in the trash shows only the way out of the trash", async () => {
  const core = full();
  core.answers.set("jobs.get", job({ misses: "place", trashed_at: now }));
  await launch(core);
  expect(await screen.findByText(/^Trashed\./)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Bring it back" })).toBeNull();
});

test("R5.37: a job whose place nobody read yet says so in its row and its pane, and one with an unclear place says why", async () => {
  const core = full();
  const nowhere = { location: "", names_place: false, is_place_unread: true } as const;
  core.answers.set("jobs.list", list([row("1", "AI Engineer", nowhere), row("2", "Backend Engineer", { ...nowhere, workplace: "remote", is_place_unread: false })]));
  core.answers.set("jobs.get", job(nowhere));
  await launch(core);
  expect(jobButton("AI Engineer").textContent).toContain("Halcyon Labs · Hybrid · Place not read yet");
  expect(jobButton("Backend Engineer").textContent).toContain("Halcyon Labs · Remote · No country stated");
  expect(within(await screen.findByRole("article")).getByText("Halcyon Labs · Hybrid · Place not read yet")).toBeTruthy();
  expect(screen.queryByText("Place unclear.")).toBeNull();

  core.answers.set("jobs.get", job({ location: "Koregaon Heights", is_place_unclear: true }));
  await moved("running");
  const why = await screen.findByText("Place unclear.");
  expect(why.parentElement?.textContent).toContain("The app can't tell if this place is one you want.");
});

test.each([
  ["All", /^All/, "all"],
  ["New", /^New/, "new"],
] as const)("R5.10: a job that the app moves to Left out while it is open in %s stays open and says why", async (_, name, tab) => {
  const core = full();
  const { user } = await launch(core);
  const tabs = within(screen.getByRole("group", { name: "Job state" }));
  await user.click(tabs.getByRole("button", { name }));
  await vi.waitFor(() => expect(sent(core, "jobs.list").at(-1)).toMatchObject({ tab }));
  const unclear = { id: "2", title: "Backend Engineer", description: "", is_unread: true, is_place_unclear: true };
  const read = job({ ...unclear, is_unread: false, is_place_unclear: false, misses: "place", location: "Hanoi, Vietnam" });
  let answer = (): void => undefined;
  core.holds.set("jobs.read", new Promise((resolve) => (answer = resolve)));
  core.answers.set("jobs.get", job(unclear));
  core.answers.set("jobs.read", read);
  await user.click(jobButton("Backend Engineer"));
  await screen.findByRole("article", { name: "Backend Engineer" });
  const before = sent(core, "jobs.get").length;
  const opened = (): unknown[] => [...new Set(sent(core, "jobs.get").slice(before).map((input) => JSON.stringify(input)))];

  core.answers.set("jobs.list", list([rows[0] as JobRow]));
  core.answers.set("jobs.get", read);
  answer();
  const pane = within(await screen.findByRole("article", { name: "Backend Engineer" }));
  const why = await pane.findByText("Moved to “Left out”.");
  expect(why.parentElement?.textContent).toContain("It misses this part of your job search: Places.");
  expect(pane.getByText("Halcyon Labs · Hanoi, Vietnam · Hybrid")).toBeTruthy();
  expect(titles()).toEqual(["AI Engineer"]);
  expect(await violations()).toEqual([]);
  const asked = sent(core, "jobs.get").length;
  await moved("running");
  await moved("succeeded");
  await vi.waitFor(() => expect(sent(core, "jobs.get").length).toBeGreaterThan(asked + 1));
  expect(opened(), "a scan opens no other job").toEqual(['{"id":"2"}']);
  await user.click(tabs.getByRole("button", { name: /^Closed/ }));
  await user.click(tabs.getByRole("button", { name }));
  await vi.waitFor(() => expect(opened(), "another look at the list opens its first job").toContain('{"id":"1"}'));
});

test("with no job left out there is no tab for them", async () => {
  await launch();
  expect(screen.queryByRole("button", { name: /^Left out/ })).toBeNull();
});

test("a title that no job has says so, and 1 click looks for the title nearest to it", async () => {
  const core = fakeCore({ prefs: { titles: ["Cook", "EM"] } });
  const empty = [
    { title: "EM", postings: 0, nearest: ["Engineering Manager", "Event Manager"] },
    { title: "Cook", postings: 7, nearest: [] },
  ];
  core.answers.set("jobs.list", list(rows));
  core.answers.set("jobs.get", job());
  core.answers.set("sources.list", { sources: [], last_scan: { ...lastScan, empty_titles: empty }, ...daily });
  scans(core, scan("succeeded"));
  const { user } = await launch(core);
  expect(screen.getByText("No posting has the title “EM”.")).toBeTruthy();
  expect(screen.getByText("No job for “Cook” matches the rest of your job search. Postings with that title: 7.")).toBeTruthy();

  core.answers.set("scan.run", scan("queued"));
  scans(core, scan("running", { progress_note: "0/2/0" }));
  await user.click(press("Look for Engineering Manager instead"));
  await vi.waitFor(() => expect(sent(core, "scan.run")).toEqual([{}]));
  expect(core.wanted.prefs().titles).toEqual(["Cook", "Engineering Manager"]);
});

test("R5.10: a job that names no place says so in its row and on its page", async () => {
  const core = full();
  const nowhere = { location: "", names_place: false, workplace: "unknown" } as const;
  const remote = { location: "Remote", names_place: false, workplace: "remote" } as const;
  core.answers.set("jobs.list", list([row("1", "AI Engineer", nowhere), row("2", "Backend Engineer", remote)]));
  core.answers.set("jobs.get", job(nowhere));
  await launch(core);
  expect(jobButton("AI Engineer").textContent).toContain("Halcyon Labs · No place stated");
  expect(jobButton("Backend Engineer").textContent).toContain("Halcyon Labs · Remote · No country stated");
  const detail = within(await screen.findByRole("article", { name: "AI Engineer" }));
  expect(detail.getByText("Halcyon Labs · No place stated")).toBeTruthy();
});

test("the filters say which jobs they never hide", async () => {
  const { user } = await launch();
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  const filters = within(screen.getByRole("dialog", { name: "Filters" }));
  expect(filters.getByText("Jobs with no score yet stay in.")).toBeTruthy();
  expect(filters.getByText("Jobs that do not say where you work stay in.")).toBeTruthy();
});

test("SRI-217: a search that leaves the open job out opens its first job, and one that finds the open job keeps it", async () => {
  const { core, user } = await launch();
  const opened = () => sent(core, "jobs.get").at(-1);
  const search = screen.getByRole("searchbox", { name: "Search jobs" });
  await user.click(jobButton("Backend Engineer"));
  await vi.waitFor(() => expect(opened()).toEqual({ id: "2" }));

  core.answers.set("jobs.list", list([rows[0] as JobRow, rows[1] as JobRow]));
  await user.type(search, "e");
  await vi.waitFor(() => expect(titles()).toHaveLength(2));
  await vi.waitFor(() => expect(sent(core, "jobs.get").slice(-2)).toEqual([{ id: "2" }, { id: "2" }]));

  core.answers.set("jobs.list", list([rows[0] as JobRow]));
  await user.type(search, "x");
  await vi.waitFor(() => expect(titles()).toEqual(["AI Engineer"]));
  await vi.waitFor(() => expect(opened()).toEqual({ id: "1" }));
  await user.click(press("Start application"));
  expect(sent(core, "jobs.apply")).toEqual([{ id: "1" }]);
});

test("SRI-217: a job whose application the user just started gives way to what a search finds", async () => {
  const { core, user } = await launch();
  tracks(core);
  await user.click(press("Start application"));
  await screen.findByText("The app is writing a resume for it. Nothing is sent.");
  core.answers.set("jobs.list", list([rows[1] as JobRow]));
  core.answers.set("jobs.get", job({ id: "2", title: "Backend Engineer" }));
  await user.type(screen.getByRole("searchbox", { name: "Search jobs" }), "b");
  await vi.waitFor(() => expect(sent(core, "jobs.get").at(-1)).toEqual({ id: "2" }));
  await vi.waitFor(() => expect(press("Start application").disabled).toBe(false));
});

test("SRI-217: an open job that goes back in the closed fold of the older jobs leaves the right side", async () => {
  const { core, user } = await launch();
  await user.click(screen.getByRole("button", { name: /Show older jobs/ }));
  await user.click(await screen.findByRole("button", { name: /Data Engineer/ }));
  await vi.waitFor(() => expect(sent(core, "jobs.get").at(-1)).toEqual({ id: "3" }));
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  await user.click(within(screen.getByRole("dialog", { name: "Filters" })).getByRole("switch", { name: "Show older jobs" }));
  await vi.waitFor(() => expect(sent(core, "jobs.get").at(-1)).toEqual({ id: "1" }));
});

test("a slow answer to an old search never replaces the answer to the new one", async () => {
  const { core, user } = await launch();
  let release = (): void => undefined;
  core.holds.set("jobs.list", new Promise((resolve) => (release = resolve)));
  const search = screen.getByRole("searchbox", { name: "Search jobs" });
  await user.type(search, "a");
  await user.type(search, "b");
  core.answers.set("jobs.list", list([rows[1] as JobRow]));
  release();
  await vi.waitFor(() => expect(titles()).toEqual(["Backend Engineer"]));
  expect(sent(core, "jobs.list").at(-1)).toMatchObject({ search: "ab" });
});

test("filters that hide every job say so, and Clear all takes the search and the filters off", async () => {
  const core = full();
  const { user } = await launch(core);
  core.answers.set("jobs.list", list([], { unfiltered: 3, hidden: 3 }));
  await user.click(screen.getByRole("button", { name: /^Filters/ }));
  const filters = within(screen.getByRole("dialog", { name: "Filters" }));
  await user.click(filters.getByRole("button", { name: "24 hours" }));
  await user.click(filters.getByRole("button", { name: "Done" }));
  expect(await screen.findByText("No job passes your search and filters")).toBeTruthy();
  core.answers.set("jobs.list", list(rows));
  await user.click(press("Clear all"));
  await vi.waitFor(() => expect(titles()).toEqual(["AI Engineer", "Backend Engineer"]));
  expect(sent(core, "jobs.list").at(-1)).toMatchObject({ search: "", posted_within_days: null });
});

test("a running scan shows its progress, its jobs land as it goes, and its end shows the time", async () => {
  const core = full();
  core.answers.set("jobs.list", list([]));
  scans(core, scan("running", { progress_note: "0/2/0" }));
  await launch(core);
  expect(screen.getByText("Scanning, 0 of 2 sources. Jobs found: 0")).toBeTruthy();
  expect(press("Scan now").disabled).toBe(true);

  scans(core, scan("running", { progress_note: "1/2/3" }));
  core.answers.set("jobs.list", list(rows));
  await moved("running");
  expect(await screen.findByText("Scanning, 1 of 2 sources. Jobs found: 3")).toBeTruthy();
  expect(titles()).toEqual(["AI Engineer", "Backend Engineer"]);

  scans(core, scan("succeeded"));
  await moved("succeeded");
  expect(await screen.findByText(/^Last scan: /)).toBeTruthy();
  expect(press("Scan now").disabled).toBe(false);
});

test("on the first scan Casey says what it looks for, until the list has a job", async () => {
  const core = full();
  core.answers.set("jobs.list", list([]));
  scans(core, scan("running", { progress_note: "0/356/0" }), scan("interrupted", { id: "scan-0" }));
  await launch(core);
  expect(screen.getByText("I'm looking for your first jobs.")).toBeTruthy();

  expect(await violations()).toEqual([]);

  core.answers.set("jobs.list", list(rows));
  await moved("running");
  await vi.waitFor(() => expect(screen.queryByText("I'm looking for your first jobs.")).toBeNull());
});

test("the user closes Casey's line, and it stays closed on the way back to Discover", async () => {
  const core = full();
  core.answers.set("jobs.list", list([]));
  scans(core, scan("running", { progress_note: "1/356/0" }));
  const { user } = await launch(core);
  await user.click(press("Close"));
  expect(screen.queryByText("I'm looking for your first jobs.")).toBeNull();
  await user.click(press("Applications"));
  await user.click(screen.getByRole("button", { name: /^Discover/ }));
  await screen.findByText("Scanning, 1 of 356 sources. Jobs found: 0");
  expect(screen.queryByText("I'm looking for your first jobs.")).toBeNull();
});

test("a later scan has no line from Casey", async () => {
  const core = full();
  core.answers.set("jobs.list", list([]));
  scans(core, scan("running", { progress_note: "1/356/0" }), scan("succeeded", { id: "scan-0" }));
  await launch(core);
  expect(screen.getByText("Scanning, 1 of 356 sources. Jobs found: 0")).toBeTruthy();
  expect(screen.queryByText("I'm looking for your first jobs.")).toBeNull();
});

test("other work that moves asks the core for no jobs", async () => {
  const { core } = await launch();
  await screen.findByRole("article");
  const before = sent(core, "jobs.list").length;
  await moved("succeeded", "data_export");
  await moved("succeeded");
  await vi.waitFor(() => expect(sent(core, "jobs.list")).toHaveLength(before + 1));
});

test.each([
  ["failed", { error_code: "network" }, "The app could not reach any job board. Check your network."],
  ["interrupted", {}, "The app closed during the scan."],
] as const)("a scan that %s says why above the jobs of the last good scan, and Try again runs another", async (state, more, why) => {
  const core = full();
  scans(core, scan(state, more), scan("succeeded", { id: "scan-0" }));
  const { user } = await launch(core);
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain(why);
  expect(alert.textContent).toMatch(/The jobs below are from the scan of /);
  expect(screen.getByText("Scan failed.")).toBeTruthy();
  expect(titles()).toEqual(["AI Engineer", "Backend Engineer"]);

  core.answers.set("scan.run", scan("queued"));
  scans(core, scan("queued"));
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  expect(await screen.findByText("Scanning")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});

test.each([
  ["reached no board", scan("failed", { error_code: "network" }), null, "The app could not reach any job board. Check your network."],
  ["read no board", scan("succeeded"), { ...lastScan, unread: unreadBoards(356), read_none: true }, "The app could not read any of the 356 job boards."],
])("a first scan that %s says so in place of an empty list, and Try again runs another", async (_, ended, last_scan, why) => {
  const core = fakeCore();
  core.answers.set("sources.list", { sources: [], last_scan, ...daily });
  scans(core, ended);
  const { user } = await launch(core);
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain(why);
  expect(alert.textContent).not.toContain("The jobs below");
  expect(screen.getByText("Scan failed.")).toBeTruthy();
  expect(screen.queryByText("No jobs yet")).toBeNull();
  expect(screen.queryByText(/^Not fully read/)).toBeNull();
  expect(await violations()).toEqual([]);

  core.answers.set("scan.run", scan("queued"));
  scans(core, scan("queued", { id: "scan-2" }), ended);
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  expect(await screen.findByText("Scanning")).toBeTruthy();
  expect(sent(core, "scan.run")).toEqual([{}]);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("the end of a scan counts the sources it could not read, and its list says that the next scan reads them again", async () => {
  const core = full();
  core.answers.set("sources.list", { sources: [greenhouse, lever], last_scan: { ...lastScan, unread: unreadBoards(1200) }, ...daily });
  const { user } = await launch(core);
  const words = "Not fully read: 1,200";
  await user.click(press(words));
  const dialog = within(screen.getByRole("dialog", { name: "Not fully read" }));
  const names = within(dialog.getByRole("list", { name: "The next scan reads these sources again" })).getAllByRole("listitem");
  expect(names).toHaveLength(1200);
  expect(names[0]?.textContent).toContain("Acme 0");
  expect(names[0]?.textContent).toContain("The app could not reach this job board.");
  await user.click(dialog.getByRole("button", { name: "Close" }));
  scans(core, scan("running", { progress_note: "0/2/0" }), scan("succeeded", { id: "scan-0" }));
  await moved("running");
  await vi.waitFor(() => expect(screen.queryByText(words)).toBeNull());
});

test("the count of the sources not read opens the list of them, each with its reason", async () => {
  const core = full();
  const boards = [
    { url: "https://autodesk.wd1.myworkdayjobs.com/Ext", source: "workday", company: "Autodesk", failure: "board_timed_out" },
    { url: "https://boards.greenhouse.io/stripe", source: "greenhouse", company: "Stripe", failure: "board_busy" },
    { url: "https://jobs.lever.co/kestrel", source: "lever", company: null, failure: "board_refused" },
    { url: "https://jobs.ashbyhq.com/halcyon", source: "ashby", company: "Halcyon", failure: "board_unreadable" },
    { url: "https://salesforce.wd12.myworkdayjobs.com/External", source: "workday", company: "Salesforce", failure: "board_incomplete" },
  ];
  core.answers.set("sources.list", { sources: [], last_scan: { ...lastScan, unread: boards }, ...daily });
  const { user } = await launch(core);
  expect(screen.queryByRole("dialog")).toBeNull();
  await user.click(press("Not fully read: 5"));
  const dialog = within(screen.getByRole("dialog", { name: "Not fully read" }));
  const rows = within(dialog.getByRole("list")).getAllByRole("listitem");
  expect(rows.map((item) => [...item.querySelectorAll("p")].map((line) => line.textContent))).toEqual([
    ["Autodesk", "Workday", "This job board took too long to answer."],
    ["Stripe", "Greenhouse", "This job board asked the app to wait."],
    ["jobs.lever.co/kestrel", "Lever", "This job board refused the app."],
    ["Halcyon", "Ashby", "The app could not read what this job board sent."],
    ["Salesforce", "Workday", "This job board has more jobs than it showed the app."],
  ]);
  expect(await violations()).toEqual([]);
  await user.click(dialog.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

const unreadable = "Job boards the app can't read yet";

test("R5.39: after a scan 1 line counts the sources and the job boards not read, and a press opens both lists in 1 window", async () => {
  const core = full();
  const missing = [{ country: "IN", boards: ["linkedin"] }, { country: "DE", boards: ["linkedin", "stepstone"] }];
  core.answers.set("sources.list", { sources: [], last_scan: { ...lastScan, unread: unreadBoards(3) }, ...daily, missing });
  const { user } = await launch(core);
  const line = press("Not fully read: 5");
  expect(document.getElementById(line.getAttribute("aria-describedby") ?? "")?.textContent).toBe("3 sources and 2 job boards");
  expect(line.className).toContain("text-warnInk");
  expect(screen.queryByText(/LinkedIn/)).toBeNull();
  await user.click(line);
  const dialog = within(screen.getByRole("dialog", { name: "Not fully read" }));
  const rows = (name: string) => within(dialog.getByRole("list", { name })).getAllByRole("listitem").map(({ textContent }) => textContent);
  expect(rows(unreadable)).toEqual(["India: LinkedIn", "Germany: LinkedIn and StepStone"]);
  expect(rows("The next scan reads these sources again")).toHaveLength(3);
  expect(await violations()).toEqual([]);
});

test("R5.39: with only a job board that the app can't read yet, the line does not warn, and its window has 1 list", async () => {
  const core = full();
  core.answers.set("sources.list", { sources: [], last_scan: lastScan, ...daily, missing: [{ country: "IN", boards: ["linkedin"] }] });
  const { user } = await launch(core);
  const line = press("Not fully read: 1");
  expect(line.className).not.toContain("warn");
  await user.click(line);
  const dialog = within(screen.getByRole("dialog", { name: "Not fully read" }));
  expect(dialog.getAllByRole("list")).toHaveLength(1);
  expect(dialog.getByRole("list", { name: unreadable }).textContent).toBe("India: LinkedIn");
  expect(await violations()).toEqual([]);
});

test("R5.39: when the app reads each job board of the wanted countries, Discover says nothing of them", async () => {
  const core = full();
  core.answers.set("sources.list", { sources: [], last_scan: lastScan, ...daily, missing: [] });
  await launch(core);
  expect(screen.getByText(/^Last scan: /)).toBeTruthy();
  expect(screen.queryByText(/^Not fully read/)).toBeNull();
});

test("R5.39: while a scan runs Discover says nothing of what the last one did not read", async () => {
  const core = full();
  core.answers.set("sources.list", { sources: [], last_scan: lastScan, ...daily, missing: [{ country: "IN", boards: ["linkedin"] }] });
  await launch(core);
  expect(press("Not fully read: 1")).toBeTruthy();
  scans(core, scan("running", { progress_note: "0/2/0" }), scan("succeeded", { id: "scan-0" }));
  await moved("running");
  await vi.waitFor(() => expect(screen.queryByText(/^Not fully read/)).toBeNull());
});

test("a followed company whose board is closed says so in the companies, and the user stops following it", async () => {
  const { core, user } = await launch();
  await user.click(press("Companies you follow"));
  const dialog = within(screen.getByRole("dialog", { name: "Companies you follow" }));
  expect(dialog.getByText("This job board is closed, or it does not exist. The next scan reads it again.")).toBeTruthy();
  expect(dialog.getAllByText(/reads it again/), "a board the app read has no such line").toHaveLength(1);
  core.answers.set("sources.list", { sources: [greenhouse], last_scan: null, ...daily });
  await user.click(dialog.getByRole("button", { name: "Stop following Kestrel Data" }));
  await vi.waitFor(() => expect(dialog.queryByText("Kestrel Data")).toBeNull());
  expect(await dialog.findByText("You no longer follow Kestrel Data. Its jobs stay in your list.")).toBeTruthy();
  expect(sent(core, "sources.unfollow")).toEqual([{ url: lever.url }]);
  await user.click(dialog.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a click opens a job, Up and Down move to the next one, and the detail follows", async () => {
  const { core, user } = await launch();
  core.answers.set("jobs.get", job({ id: "2", title: "Backend Engineer", posted_at: null, pay: null }));
  await user.click(jobButton("Backend Engineer"));
  expect(await screen.findByRole("article", { name: "Backend Engineer" })).toBeTruthy();
  expect(sent(core, "jobs.get").at(-1)).toEqual({ id: "2" });
  expect(screen.getByText("From Greenhouse")).toBeTruthy();

  await user.keyboard("{ArrowDown}");
  expect(document.activeElement).toBe(jobButton("Backend Engineer"));
  core.answers.set("jobs.get", job());
  await user.keyboard("{ArrowUp}");
  expect(document.activeElement).toBe(jobButton("AI Engineer"));
  expect(await screen.findByRole("article", { name: "AI Engineer" })).toBeTruthy();
});

test("Open posting opens the job's own link, and a refusal shows with its reason", async () => {
  const { core, user } = await launch();
  await screen.findByRole("article");
  core.refusals.set("app.open_external", { code: "link_not_opened", detail: "no browser" });
  await user.click(press("Open posting"));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The posting did not open");
  expect(sent(core, "app.open_external")).toEqual([{ url: "https://boards.greenhouse.io/halcyon/jobs/1" }]);
});

test("a trashed job stays open with the way back", async () => {
  const { core, user } = await launch();
  await screen.findByRole("article");
  core.answers.set("jobs.trash", job({ trashed_at: now }));
  core.answers.set("jobs.get", job({ trashed_at: now }));
  core.answers.set("jobs.list", list(rows.slice(1)));
  await user.click(press("Move to Trash"));
  expect(await screen.findByText(/^Trashed\./)).toBeTruthy();
  expect(titles()).toEqual(["Backend Engineer"]);
  expect(screen.queryByRole("button", { name: "Move to Trash" })).toBeNull();

  core.answers.set("jobs.restore", job());
  core.answers.set("jobs.get", job());
  await user.click(press("Restore this job"));
  await vi.waitFor(() => expect(screen.queryByText(/^Trashed\./)).toBeNull());
  expect([sent(core, "jobs.trash"), sent(core, "jobs.restore")]).toEqual([[{ id: "1" }], [{ id: "1" }]]);
});

test("a closed job says when its board dropped it, and a duplicate names the other posting", async () => {
  const core = full();
  const twin = { id: "2", company: "Kestrel Data", source: "lever", found_at: now - 12 * day, is_tracked: false, same_percent: 93 };
  core.answers.set("jobs.get", job({ closed_at: now, duplicates: [twin] }));
  const { user } = await launch(core);
  expect(await screen.findByText(/no longer found this job on Greenhouse\.$/)).toBeTruthy();
  expect(screen.getByText(/The app found the same role at Kestrel Data on Lever 12 days ago\. 93% of the text is the same\./)).toBeTruthy();

  core.answers.set("jobs.get", job());
  await user.click(press("They're different"));
  await vi.waitFor(() => expect(screen.queryByText(/93%/)).toBeNull());
  expect(sent(core, "jobs.dismiss_duplicate")).toEqual([{ id: "1", other_id: "2" }]);
});

test("a job whose twin the user already tracks says so, and offers no other posting", async () => {
  const core = full();
  core.answers.set("jobs.get", job({ duplicates: [{ id: "2", company: "Kestrel Data", source: "manual", found_at: now, is_tracked: true, same_percent: 93 }] }));
  await launch(core);
  expect(await screen.findByText(/You track an application for the same role at Kestrel Data\. 93% of the text is the same\./)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Show the other one" })).toBeNull();
  expect(press("They're different")).toBeTruthy();
});

test("coming back to Discover asks for the list again, so a job the user now tracks is gone", async () => {
  const { core, user } = await launch();
  core.answers.set("jobs.list", list([rows[1] as JobRow]));
  await user.click(press("Applications"));
  await user.click(screen.getByRole("button", { name: /^Discover/ }));
  await vi.waitFor(() => expect(titles()).toEqual(["Backend Engineer"]));
});

test("Show the other one opens the other posting", async () => {
  const core = full();
  core.answers.set("jobs.get", job({ duplicates: [{ id: "2", company: "Kestrel Data", source: "lever", found_at: now, is_tracked: false, same_percent: 93 }] }));
  const { user } = await launch(core);
  await user.click(await screen.findByRole("button", { name: "Show the other one" }));
  await vi.waitFor(() => expect(sent(core, "jobs.get").at(-1)).toEqual({ id: "2" }));
});

test("the end of the list asks for 100 more jobs, and a list that is whole asks for none", async () => {
  const core = full();
  const many = Array.from({ length: 100 }, (_, at) => row(String(at), `Engineer ${at}`));
  core.answers.set("jobs.list", list(many, { counts: { all: 130, new: 0, closed: 0, trashed: 0, left_out: 0 } }));
  await launch(core);
  const box = screen.getByRole("list", { name: "Jobs found" }).parentElement as HTMLElement;
  core.answers.set("jobs.list", list([...many, ...Array.from({ length: 30 }, (_, at) => row(`x${at}`, `Late ${at}`))]));
  box.dispatchEvent(new Event("scroll", { bubbles: true }));
  await vi.waitFor(() => expect(titles()).toHaveLength(130));
  expect(sent(core, "jobs.list").at(-1)).toMatchObject({ limit: 200 });
  const before = sent(core, "jobs.list").length;
  box.dispatchEvent(new Event("scroll", { bubbles: true }));
  await moved("succeeded");
  await vi.waitFor(() => expect(sent(core, "jobs.list")).toHaveLength(before + 1));
});

test("jobs that do not open say why, and Try again opens them", async () => {
  const core = full();
  core.refusals.set("jobs.list", broke);
  const { user } = await launch(core);
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain("Your jobs did not open");
  expect(alert.textContent).toContain("store_failed");
  core.refusals.clear();
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  await vi.waitFor(() => expect(titles()).toEqual(["AI Engineer", "Backend Engineer"]));
});

test("a job that does not open leaves the list, and Try again opens it", async () => {
  const core = full();
  core.refusals.set("jobs.get", broke);
  const { user } = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("This job did not open");
  expect(titles()).toEqual(["AI Engineer", "Backend Engineer"]);
  core.refusals.clear();
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  expect(await screen.findByRole("article", { name: "AI Engineer" })).toBeTruthy();
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on any state of Discover in %s", async (language) => {
  const core = full();
  core.answers.set("settings.get", { ...core.settings(), language });
  core.answers.set("jobs.get", job({ closed_at: now, trashed_at: now, fit: { ...fit, out_of_date: "posting" }, duplicates: [{ id: "2", company: "Kestrel", source: "lever", found_at: now, is_tracked: false, same_percent: 93 }] }));
  scans(core, scan("failed", { error_code: "network" }), scan("succeeded", { id: "scan-0" }));
  core.answers.set("jobs.list", list([row("1", "AI Engineer", { score: 86 }), row("2", "Designer", { score: 40, is_score_old: true }), row("3", "Cook", { has_score_failed: true })], { to_score: named(2) }));
  scoring(core, { ended: { scored: 1, left: 2, error: "key_missing" } });
  const { user } = await launch(core, language === "ar" ? 1024 : 1280);
  await screen.findByRole("article");
  expect(await violations()).toEqual([]);

  const [companies] = within(screen.getByRole("main")).getAllByRole("button");
  const filters = screen.getAllByRole("button").find((button) => button.getAttribute("aria-haspopup") === "dialog");
  await user.click(companies as HTMLElement);
  await screen.findByRole("dialog");
  expect(await violations()).toEqual([]);
  await user.click(within(screen.getByRole("dialog")).getAllByRole("button")[0] as HTMLElement);
  await user.click(filters as HTMLElement);
  await screen.findAllByRole("switch");
  expect(await violations()).toEqual([]);
});

test.each([
  [{ score: 86 }, "86", "Score 86 of 100, Great fit"],
  [{ score: 85 }, "85", "Score 85 of 100, Great fit"],
  [{ score: 84 }, "84", "Score 84 of 100, Good fit"],
  [{ score: 70 }, "70", "Score 70 of 100, Good fit"],
  [{ score: 69 }, "69", "Score 69 of 100, Weak fit"],
  [{ score: 0 }, "0", "Score 0 of 100, Weak fit"],
  [{ score: 86, is_score_old: true }, "86", "Score 86 of 100, Great fit. The posting or your resume changed after this score"],
  [{ score: 86, is_scoring: true }, "", "Waiting for its score"],
  [{ has_score_failed: true }, "!", "The last try to score this job failed"],
  [{}, "–", "No score yet"],
] satisfies [Partial<JobRow>, string, string][])("a row with %j shows %s, named %s", async (more, shown, name) => {
  const core = full();
  core.answers.set("jobs.list", list([row("1", "AI Engineer", more)]));
  await launch(core);
  expect(within(jobButton("AI Engineer")).getByRole("img", { name }).textContent).toBe(shown);
});

test("the list says how many jobs a run scores, a press names exactly those, and Stop ends it", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { to_score: named(40) }));
  const { user } = await launch(core);
  const bar = screen.getByText("Jobs to score: 40, at most about $3.20").closest("section") as HTMLElement;
  expect(sent(core, "scoring.run")).toEqual([]);

  scoring(core, { run: going(0, 40) });
  core.answers.set("jobs.list", list(rows));
  await user.click(press("Score now"));
  expect(await screen.findByText("Scoring, 0 of 40 jobs, at most about $3.20")).toBeTruthy();
  expect(sent(core, "scoring.run")).toEqual([{ jobs: named(40), price: key8 }]);
  expect(screen.queryByRole("button", { name: "Score now" })).toBeNull();

  scoring(core, { run: going(12, 40) });
  core.answers.set("jobs.list", list([row("1", "AI Engineer", { score: 91 })]));
  await moved("succeeded", "score");
  expect(await screen.findByText("Scoring, 12 of 40 jobs, at most about $3.20")).toBeTruthy();
  expect(screen.getByRole("img", { name: "Score 91 of 100, Great fit" })).toBeTruthy();

  scoring(core, {});
  core.answers.set("jobs.list", list(rows, { to_score: named(28) }));
  await user.click(press("Stop"));
  expect(await screen.findByText("Jobs to score: 28, at most about $2.24")).toBeTruthy();
  expect(sent(core, "scoring.stop")).toEqual([{}]);

  core.answers.set("jobs.list", list(rows));
  await moved("succeeded", "score");
  expect(await screen.findByText("Jobs to score: 0")).toBeTruthy();
  expect(bar.isConnected && bar.contains(press("Sort the list again"))).toBe(true);
});

test("a run that does not start says why", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { to_score: named(2) }));
  core.refusals.set("scoring.run", broke);
  const { user } = await launch(core);
  await user.click(press("Score now"));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("Scoring did not start");
  expect(alert.textContent).toContain("store_failed");
});

test("the list stops asking for an AI model once the user connected their plan with 1 click", async () => {
  const core = full({ resume: { markdown: "# Asha Raman", version: 1, source_format: "md", source_filename: null, updated_at: 0, warnings: [] } });
  core.answers.set("jobs.list", list(rows, { to_score: named(2) }));
  core.answers.delete("scoring.status");
  core.models.plans.set("claude", { state: "signed_in" });
  const { user } = await launch(core);
  await user.click(await screen.findByRole("button", { name: "Open AI models" }));
  await user.click(await screen.findByRole("button", { name: "Connect, Claude Code" }));
  await screen.findByRole("button", { name: "Test, Claude Code" });
  await user.click(within(screen.getAllByRole("navigation")[0] as HTMLElement).getAllByRole("button")[0] as HTMLElement);
  await screen.findByRole("button", { name: "Score now" });
  expect(screen.queryByText("To score jobs, the app needs an AI model.")).toBeNull();
});

test.each([
  ["resume", "To score jobs, the app needs your resume.", "Open My resume", "My resume"],
  ["model", "To score jobs, the app needs an AI model.", "Open AI models", "AI models"],
] as const)("with no %s, the list says what is missing, 1 time, and its button opens the place to set it", async (missing, line, name, title) => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { to_score: named(2) }));
  scoring(core, { missing });
  const { user } = await launch(core);
  await screen.findByRole("article");
  expect(screen.getAllByText(line)).toHaveLength(1);
  expect(screen.queryByRole("region", { name: "Fit" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Score now" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Score this job" })).toBeNull();
  await user.click(press(name));
  expect((await screen.findAllByRole("heading", { name: title })).length).toBeGreaterThan(0);
});

const refusedKey = "The AI provider refused your key or sign-in.";

test("only Start application is filled, beside jobs and an open job that wait for a score", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { to_score: named(2) }));
  core.answers.set("jobs.get", job({ can_score: true, price: key8 }));
  await launch(core);
  await screen.findByRole("button", { name: "Score this job" });
  expect(screen.getByRole("button", { name: "Score now" })).toBeTruthy();
  expect(filled(screen.getByRole("main"))).toEqual(["Start application"]);
});

test.each([
  ["key_missing", "There is no key for this AI provider. Paste one.", "Open AI models"],
  ["auth_failed", refusedKey, "Open AI models"],
  ["no_resume", "The app does not have your resume yet.", "Open My resume"],
  ["provider_changed", "The work moved to another AI provider or model, which can cost more or less, so the app stopped it.", undefined],
  ["price_reached", "The next call could cost more than the price you agreed to, so the app stopped.", undefined],
  ["cancelled", "Stopped.", undefined],
  ["network", "The app could not connect to the network.", undefined],
] satisfies [ErrorCode, string, string | undefined][])("a run whose calls failed by %s says so and how far it got, and the rest can be scored again", async (error, words, fix) => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { to_score: named(2) }));
  scoring(core, { ended: { scored: 1234, left: 2, error } });
  await launch(core);
  const line = screen.getByText(`${words} Scored: 1,234. Left: 2.`);
  expect(line.classList.contains("text-warnInk")).toBe(error !== "cancelled");
  const buttons = within(line.closest("section") as HTMLElement).getAllByRole("button");
  expect(buttons.map((button) => button.textContent)).toEqual(["Score now", ...(fix === undefined ? [] : [fix])]);
});

test("the button beside a refused key opens the AI models, and the reason stays when no job in sight needs a score", async () => {
  const core = full();
  scoring(core, { ended: { scored: 0, left: 3, error: "auth_failed" } });
  const { user } = await launch(core);
  expect(screen.getByText(`${refusedKey} Scored: 0. Left: 3.`)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Score now" })).toBeNull();
  await user.click(press("Open AI models"));
  expect((await screen.findAllByRole("heading", { name: "AI models" })).length).toBeGreaterThan(0);
});

test("after 3 failed tries for each job the bar stays, and says what failed and what the user can do", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { gave_up: 3, gave_up_by: "score_unparseable" }));
  await launch(core);
  const line = screen.getByText(/^Jobs with no score after 3 tries/);
  expect(line.textContent).toBe("Jobs with no score after 3 tries: 3. Open a job to try it again, with another AI model if you like. The AI model's answer held no score the app can read.");
  const buttons = within(line.closest("section") as HTMLElement).getAllByRole("button");
  expect(buttons.map((button) => button.textContent)).toEqual(["Open AI models"]);
});

test("while a run goes on, the bar does not say which jobs failed 3 tries, and it says so again after the run", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { gave_up: 3, gave_up_by: "score_unparseable" }));
  scoring(core, { run: going(1, 3) });
  await launch(core);
  expect(screen.getByText("Scoring, 1 of 3 jobs, at most about $0.24")).toBeTruthy();
  expect(screen.queryByText(/^Jobs with no score after 3 tries/)).toBeNull();
  scoring(core, {});
  await moved("succeeded", "score");
  expect(await screen.findByText(/^Jobs with no score after 3 tries: 3\./)).toBeTruthy();
});

const hold = { reason: "spend_limit_day", provider: null, model: null, detail: "$3.02 of $3.00", until: new Date(2026, 11, 26).getTime(), needs_user: true, waiting: 63 } as const;

test("a run that waits for a hold says why and when it goes on, and Stop still ends it", async () => {
  const core = full();
  scoring(core, { run: going(37, 100, { waits_for: hold }) });
  await launch(core);
  expect(screen.getByText("Scoring waits, 37 of 100 jobs, at most about $8.00")).toBeTruthy();
  expect(screen.getByText("Your daily spend limit is reached. The limit resets: Dec 26, 12:00 AM.")).toBeTruthy();
  expect(press("Stop")).toBeTruthy();
});

test.each([
  ["a daily limit", hold, "Raise the limit", "Usage"],
  ["a used-up plan", { ...hold, reason: "quota_exceeded", provider: "claude", needs_user: false }, "Open AI models", "AI models"],
  ["a plan that would cost extra", { ...hold, reason: "extra_usage_off", provider: "claude" }, "Open AI models", "AI models"],
  ["a refused key", { ...hold, reason: "auth_failed", provider: "openrouter", until: null }, "Open AI models", "AI models"],
] satisfies [string, Hold, string, string][])("a run that waits for %s has the 1 button that lets it go on", async (_, waits_for, name, title) => {
  const core = full();
  scoring(core, { run: going(37, 100, { waits_for }) });
  const { user } = await launch(core);
  await user.click(press(name));
  expect((await screen.findAllByRole("heading", { name: title })).length).toBeGreaterThan(0);
});

test("a run that goes on by itself after a pause has only Stop", async () => {
  const core = full();
  scoring(core, { run: going(1, 2, { waits_for: { ...hold, reason: "rate_limited", provider: "openrouter", needs_user: false } }) });
  await launch(core);
  const bar = screen.getByText(/^Scoring waits/).closest("section") as HTMLElement;
  expect(within(bar).getAllByRole("button").map((button) => button.textContent)).toEqual(["Stop"]);
});

test("after a run that a quit cut short, the list says how many are left and why, and Score now takes them", async () => {
  const core = full();
  core.answers.set("jobs.list", list(rows, { to_score: named(7) }));
  scoring(core, { ended: { scored: 3, left: 7, error: null } });
  await launch(core);
  const line = screen.getByText("The app closed during the call, so the answer is lost. Scored: 3. Left: 7.");
  const bar = within(line.closest("section") as HTMLElement);
  expect(bar.getByText("Jobs to score: 7, at most about $0.56")).toBeTruthy();
  expect(bar.getAllByRole("button").map((button) => button.textContent)).toEqual(["Score now"]);
});

const eachIs = "Each job is 1 call to your AI model.";
const stopsAt = (total: string): string => `The app can repeat a failed call. After ${total} in all, it starts no more. A running call can end above that.`;
const over = (spent: string, limit: string, number: number): string => `${spent} of your ${limit} limit is spent. Scoring pauses after about ${number} of these jobs, and can go over the limit.`;
const offer = (): HTMLElement => screen.getByText(/^Jobs to score: /);
const bar = (): string => offer().closest("section")?.textContent ?? "";
const cost = (): string => hintOf(press("Score now"));
const spends = (core: FakeCore, today: number, month = today): void => {
  const period = { unpriced: 0, resets_at: now };
  core.usage.show({ day: { ...period, spend_usd: today }, month: { ...period, spend_usd: month } } satisfies Partial<Record<keyof UsageSummary, unknown>>);
};

test.each([
  ["1 job", 1, 0.08, 0, "$0.08", ""],
  ["10 jobs", 10, 0.08, 0, "$0.80", ""],
  ["37 jobs, under the daily limit", 37, 0.08, 0, "$2.96", ""],
  ["38 jobs, over the daily limit", 38, 0.08, 0, "$3.04", over("$0.00", "$3.00", 38)],
  ["2,000 jobs", 2000, 0.08, 0, "$160.00", over("$0.00", "$3.00", 38)],
  ["50 jobs with a cheap model", 50, 0.0009, 0, "$0.05", ""],
  ["3 jobs with a dear model near the limit", 3, 0.5, 2.5, "$1.50", over("$2.50", "$3.00", 1)],
  ["1 job for less than a cent", 1, 0.0031, 0, "$0.01", ""],
])("before the press the bar says what %s cost with a key, and the hint says how the run stops there", async (_, jobs, each_usd, today, total, warning) => {
  const core = full();
  await pays(core, { connects: { provider: "openai", key: "sk-test-key-WXYZ" } });
  spends(core, today);
  core.answers.set("jobs.list", list(rows, { to_score: named(jobs), price: { ...key8, each_usd } }));
  await launch(core);
  await vi.waitFor(() => expect(bar()).toBe(`Jobs to score: ${jobs.toLocaleString("en")}, at most about ${total}Score now${eachIs} ${stopsAt(total)}${warning}`));
  expect(cost()).toBe(`${eachIs} ${stopsAt(total)}`);
});

test("with a model that no price list has, the bar says before the press that the cost is not known", async () => {
  const core = full();
  await pays(core, { connects: { provider: "openai", key: "sk-test-key-WXYZ" } });
  core.answers.set("jobs.list", list(rows, { to_score: named(50), price: { ...key8, each_usd: null } }));
  await launch(core);
  expect(await screen.findByText("Jobs to score: 50, cost not known")).toBeTruthy();
  expect(cost()).toBe(`${eachIs} The cost of the call is not known.`);
});

test("ui.md section 3.2: on the grey box of the scoring, the line is in ink2", async () => {
  const core = full();
  scoring(core, { run: going(1, 3, { is_resumed: true }) });
  await launch(core);
  expect((await screen.findByText(/^The app closed during this run/)).classList.contains("text-ink2")).toBe(true);
});

test.each([
  ["under the limit", 3, null, 2.7, 2.7, 3, ""],
  ["exactly at the limit", 3, null, 2.2, 2.2, 10, ""],
  ["over the daily limit", 3, null, 2.9, 2.9, 3, over("$2.90", "$3.00", 2)],
  ["with less left than 1 call costs", 3, null, 2.95, 2.95, 1, over("$2.95", "$3.00", 1)],
  ["with the daily limit just used up", 3, null, 3, 3, 1, "$3.00 of your $3.00 limit is spent. Scoring pauses before these jobs."],
  ["with more spent than the daily limit", 3, null, 3.2, 3.2, 1, "$3.20 of your $3.00 limit is spent. Scoring pauses before these jobs."],
  ["over the monthly limit", null, 20, 0, 19.8, 10, over("$19.80", "$20.00", 3)],
  ["over both, the month first", 3, 20, 2, 19.9, 20, over("$19.90", "$20.00", 2)],
  ["over both, the day first", 3, 20, 2.9, 19, 20, over("$2.90", "$3.00", 2)],
] as const)("%s, the bar warns before the press only if it goes over, and says what is spent and after how many jobs the scoring pauses", async (_, day, month, today, thisMonth, jobs, warning) => {
  const core = full({ settings: { spend_limit_day_usd: day, spend_limit_month_usd: month } });
  await pays(core, { connects: { provider: "openai", key: "sk-test-key-WXYZ" } });
  spends(core, today, thisMonth);
  core.answers.set("jobs.list", list(rows, { to_score: named(jobs) }));
  await launch(core);
  const total = `$${(jobs * 0.08).toFixed(2)}`;
  await vi.waitFor(() => expect(bar()).toBe(`Jobs to score: ${jobs}, at most about ${total}Score now${eachIs} ${stopsAt(total)}${warning}`));
});

test("the price and the limit stay the same at the press, and the limit counts what the run still needs", async () => {
  const core = full();
  await pays(core, { connects: { provider: "openai", key: "sk-test-key-WXYZ" } });
  spends(core, 2.5);
  core.answers.set("jobs.list", list(rows, { to_score: named(10) }));
  const { user } = await launch(core);
  expect(await screen.findByText(over("$2.50", "$3.00", 7))).toBeTruthy();
  expect(offer().textContent).toBe("Jobs to score: 10, at most about $0.80");
  scoring(core, { run: going(0, 10) });
  core.answers.set("jobs.list", list(rows, { price: { ...key8, each_usd: 0.03 } }));
  await user.click(press("Score now"));
  await screen.findByText("Scoring, 0 of 10 jobs, at most about $0.80");
  expect(screen.getByText(over("$2.50", "$3.00", 7))).toBeTruthy();

  scoring(core, { run: going(8, 10) });
  core.answers.set("jobs.list", list(rows, { to_score: named(5, "older") }));
  await moved("succeeded", "score");
  await screen.findByText("Scoring, 8 of 10 jobs, at most about $0.80");
  expect(offer().textContent).toBe("Jobs to score: 5, at most about $0.40");
  expect(screen.getByText(over("$2.50", "$3.00", 5))).toBeTruthy();
});

test("while a run goes on, the jobs in sight that it does not hold have their own count, price and press", async () => {
  const core = full();
  await pays(core, { connects: { provider: "openai", key: "sk-test-key-WXYZ" } });
  scoring(core, { run: going(1, 3) });
  core.answers.set("jobs.list", list(rows, { to_score: named(5, "older") }));
  const { user } = await launch(core);
  expect(screen.getByText("Scoring, 1 of 3 jobs, at most about $0.24")).toBeTruthy();
  expect(offer().textContent).toBe("Jobs to score: 5, at most about $0.40");
  expect(cost()).toBe(`${eachIs} ${stopsAt("$0.40")}`);
  expect(press("Stop")).toBeTruthy();

  scoring(core, { run: going(1, 8) });
  core.answers.set("jobs.list", list(rows));
  await user.click(press("Score now"));
  expect(await screen.findByText("Scoring, 1 of 8 jobs, at most about $0.64")).toBeTruthy();
  expect(sent(core, "scoring.run")).toEqual([{ jobs: named(5, "older"), price: key8 }]);
  expect(screen.queryByText(/^Jobs to score/)).toBeNull();
});

test("a run that goes on after a quit says that it holds only the jobs the user asked for", async () => {
  const core = full();
  scoring(core, { run: going(1, 3, { is_resumed: true }) });
  await launch(core);
  expect(screen.getByText("The app closed during this run. It goes on with the jobs that you asked for, and no others.")).toBeTruthy();
  scoring(core, { run: going(1, 3) });
  await moved("succeeded", "score");
  await vi.waitFor(() => expect(screen.queryByText(/^The app closed/)).toBeNull());
});

test("with no limit the bar names none", async () => {
  const core = full({ settings: { spend_limit_day_usd: null, spend_limit_month_usd: null } });
  await pays(core, { connects: { provider: "openai", key: "sk-test-key-WXYZ" } });
  core.answers.set("jobs.list", list(rows, { to_score: named(2000) }));
  await launch(core);
  await vi.waitFor(() => expect(bar()).toBe(`Jobs to score: 2,000, at most about $160.00Score now${eachIs} ${stopsAt("$160.00")}`));
});

test("on a plan the bar names no dollars, and the hint says when the run costs extra", async () => {
  const core = full();
  await pays(core, { connects: { provider: "claude" }, allowsExtra: true });
  const onPlan = { provider: "claude", model: "haiku", each_usd: null };
  core.answers.set("jobs.list", list(rows, { to_score: named(2000), price: onPlan }));
  await launch(core);
  await vi.waitFor(() => expect(cost()).toBe(`${eachIs} On your plan. Costs extra once the plan is used up.`));
  expect(offer().textContent).toBe("Jobs to score: 2,000");
});

test("the number of jobs and the price follow the filters, and the press names the jobs that the list named last", async () => {
  const core = full();
  await pays(core, { connects: { provider: "openai", key: "sk-test-key-WXYZ" } });
  core.answers.set("jobs.list", list(rows, { to_score: named(10) }));
  const { user } = await launch(core);
  expect(screen.getByText("Jobs to score: 10, at most about $0.80")).toBeTruthy();
  for (const [name, jobs, total] of [["24 hours", 3, "$0.24"], ["75", 2, "$0.16"]] as const) {
    core.answers.set("jobs.list", list(rows, { to_score: named(jobs, name) }));
    await user.click(screen.getByRole("button", { name: /^Filters/ }));
    await user.click(within(await screen.findByRole("dialog")).getByRole("button", { name }));
    await user.click(press("Done"));
    expect(await screen.findByText(`Jobs to score: ${jobs}, at most about ${total}`)).toBeTruthy();
  }
  await user.click(press("Score now"));
  await vi.waitFor(() => expect(sent(core, "scoring.run")).toHaveLength(1));
  expect(sent(core, "scoring.run")).toEqual([{ jobs: named(2, "75"), price: key8 }]);
});

test("with no job in sight that needs a score, no bar and no price show", async () => {
  await launch();
  expect(screen.queryByText(/^Jobs to score/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Score now" })).toBeNull();
});

test("the jobs that a scan adds during a run stay out of it, and wait in the bar for their own press", async () => {
  const core = full();
  scans(core, scan("running", { progress_note: "1/2/10" }), scan("succeeded", { id: "scan-0" }));
  core.answers.set("jobs.list", list(rows, { to_score: named(3) }));
  const { user } = await launch(core);
  scoring(core, { run: going(0, 3) });
  core.answers.set("jobs.list", list(rows));
  await user.click(press("Score now"));
  await screen.findByText("Scoring, 0 of 3 jobs, at most about $0.24");
  scans(core, scan("succeeded"));
  core.answers.set("jobs.list", list(rows, { to_score: named(33, "new") }));
  await moved("succeeded");
  expect(await screen.findByText("Jobs to score: 33, at most about $2.64")).toBeTruthy();
  expect(screen.getByText("Scoring, 0 of 3 jobs, at most about $0.24")).toBeTruthy();
  expect(sent(core, "scoring.run")).toEqual([{ jobs: named(3), price: key8 }]);
});

const heldRows = (core: FakeCore): unknown => (sent(core, "jobs.list").at(-1) as { shown?: unknown }).shown;

test("while scores arrive the rows keep their places, and 1 press sorts the list again", async () => {
  const core = full();
  const unscored = [row("1", "AI Engineer"), row("2", "Backend Engineer"), row("3", "Data Engineer", { is_older: true })];
  core.answers.set("jobs.list", list(unscored, { to_score: named(2) }));
  const { user } = await launch(core);
  expect(heldRows(core)).toBeUndefined();
  expect(screen.queryByRole("button", { name: "Sort the list again" })).toBeNull();

  scoring(core, { run: going(0, 2) });
  await user.click(press("Score now"));
  await screen.findByText("Scoring, 0 of 2 jobs, at most about $0.16");
  expect(heldRows(core)).toEqual(["1", "2"]);
  expect(screen.queryByRole("button", { name: "Sort the list again" })).toBeNull();

  scoring(core, {});
  await moved("succeeded", "score");
  await user.click(await screen.findByRole("button", { name: "Sort the list again" }));
  await vi.waitFor(() => expect(heldRows(core)).toBeUndefined());
  await vi.waitFor(() => expect(screen.queryByRole("button", { name: "Sort the list again" })).toBeNull());
});

test("a run that goes on when the app starts keeps the rows in place too, and a new filter sorts them again", async () => {
  const core = full();
  scoring(core, { run: going(1, 3) });
  const { user } = await launch(core);
  await moved("succeeded", "score");
  await vi.waitFor(() => expect(heldRows(core)).toEqual(["1", "2"]));
  await user.click(press("Highest first"));
  await vi.waitFor(() => expect(sent(core, "jobs.list").at(-1)).toMatchObject({ reversed: true }));
  expect(heldRows(core)).toBeUndefined();
});

test("the list opened again after a run is in order", async () => {
  const core = full();
  scoring(core, { run: going(1, 3) });
  const { user } = await launch(core);
  await moved("succeeded", "score");
  await vi.waitFor(() => expect(heldRows(core)).toEqual(["1", "2"]));
  scoring(core, {});
  await moved("succeeded", "score");
  await screen.findByRole("button", { name: "Sort the list again" });
  const [discover, applications] = within(screen.getAllByRole("navigation")[0] as HTMLElement).getAllByRole("button");
  await user.click(applications as HTMLElement);
  await user.click(discover as HTMLElement);
  await vi.waitFor(() => expect(heldRows(core)).toBeUndefined());
  expect(screen.queryByRole("button", { name: "Sort the list again" })).toBeNull();
});

test("the Fit card shows the score, each reason with the posting's words, the factors and what was not judged", async () => {
  const core = full();
  core.answers.set("jobs.get", job({ fit }));
  const { user } = await launch(core);
  const detail = within(await screen.findByRole("article"));
  expect(detail.getByRole("img", { name: "Score 86 of 100, Great fit" }).textContent).toBe("86Great fit");
  const card = within(detail.getByRole("region", { name: "Fit" }));
  expect(card.getByText(/^Scored by claude-haiku-5\.5, /)).toBeTruthy();
  const items = (name: string) => within(card.getByRole("list", { name })).getAllByRole("listitem").map((item) => item.textContent);
  expect(items("What fits")).toEqual(["You ran a billing serviceown the billing service"]);
  expect(items("What is missing")).toEqual(["!Your resume names no Goand Go"]);
  expect(card.getByText("Skills").parentElement?.textContent).toBe("SkillsPython and SQLMatch");
  expect(card.getByText("Years").parentElement?.textContent).toBe("Years3 of 5 years~Partly");
  expect(card.getByText("Nice-to-haves").parentElement?.textContent).toBe("Nice-to-havesNo Kafka!Miss");
  expect(card.getByText("Not judged: Location, Main tools, Level, Visa and move")).toBeTruthy();
  expect(card.queryByRole("button", { name: "Score it again" })).toBeNull();

  expect(card.queryByText("Go")).toBeNull();
  await user.click(card.getByRole("button", { name: "Show the whole breakdown" }));
  expect(card.getByText("Go").tagName).toBe("STRONG");
  expect(card.getByText(/Apply here/)).toBeTruthy();
  expect(card.queryByRole("link")).toBeNull();
});

test("a job with no score can be scored by itself, and the card follows it", async () => {
  const core = full();
  const { user } = await launch(core);
  const card = within(await screen.findByRole("region", { name: "Fit" }));
  expect(card.getByText("This job has no score yet.")).toBeTruthy();
  core.answers.set("scoring.rescore", job({ scoring: "queued" }));
  core.answers.set("jobs.get", job({ scoring: "queued" }));
  await user.click(card.getByRole("button", { name: "Score this job" }));
  expect(await card.findByText("Waiting for its score")).toBeTruthy();
  expect(sent(core, "scoring.rescore")).toEqual([{ id: "1", price: key8 }]);
  core.answers.set("jobs.get", job({ scoring: "running" }));
  await moved("running", "score");
  expect(await card.findByText("The model reads this job now.")).toBeTruthy();
  core.answers.set("jobs.get", job({ fit }));
  await moved("succeeded", "score");
  expect(await screen.findByText("You ran a billing service")).toBeTruthy();
  expect(card.queryByRole("status")).toBeNull();
});

test.each([
  ["posting", "The posting changed after this score."],
  ["resume", "Your resume changed after this score."],
] as const)("a score that the %s outdated stays and says so", async (out_of_date, line) => {
  const core = full();
  core.answers.set("jobs.get", job({ fit: { ...fit, out_of_date } }));
  await launch(core);
  expect(await screen.findByText(line)).toBeTruthy();
  expect(press("Score it again")).toBeTruthy();
  expect(screen.getByText("You ran a billing service")).toBeTruthy();
});

test("a job the model could not score names the error, and Try again scores it", async () => {
  const core = full();
  core.answers.set("jobs.get", job({ score_error: "score_unparseable" }));
  const { user } = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("This job got no new score");
  expect(alert.textContent).toContain("score_unparseable");
  core.refusals.set("scoring.rescore", broke);
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  expect(await screen.findByText("store_failed")).toBeTruthy();
  core.refusals.clear();
  core.answers.set("scoring.rescore", job());
  core.answers.set("jobs.get", job({ scoring: "queued" }));
  await user.click(press("Try again"));
  expect(await screen.findByText("Waiting for its score")).toBeTruthy();
});

test("a posting that says too little offers no score, and a closed job with no score has no Fit card", async () => {
  const core = full();
  core.answers.set("jobs.get", job({ can_score: false }));
  await launch(core);
  expect(await screen.findByText("The posting says too little to judge the job by.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Score this job" })).toBeNull();
  core.answers.set("jobs.get", job({ can_score: false, closed_at: now }));
  await moved("succeeded");
  await vi.waitFor(() => expect(screen.queryByRole("region", { name: "Fit" })).toBeNull());
});

test.each([
  ["the user tracks it", { is_tracked: true, can_score: false }],
  ["the new job search misses it", { misses: "title" }],
] as const)("a job left open leaves the pane once %s, and the first job of the list opens", async (_, change) => {
  const core = full();
  const { user } = await launch(core);
  await screen.findByRole("article", { name: "AI Engineer" });
  await user.click(press("Applications"));
  const answer = core.answer;
  core.answers.set("jobs.list", list([rows[1] as JobRow]));
  mockIPC((command, payload) => {
    const { name, input } = payload as { name: string; input: { id?: string } };
    if (name !== "jobs.get") return answer(command, payload);
    return input.id === "1" ? job(change) : job({ id: "2", title: "Backend Engineer" });
  }, { shouldMockEvents: true });
  await user.click(screen.getByRole("button", { name: /^Discover/ }));
  expect(await screen.findByRole("article", { name: "Backend Engineer" })).toBeTruthy();
  expect(screen.queryByRole("article", { name: "AI Engineer" })).toBeNull();
  expect(jobButton("Backend Engineer").getAttribute("aria-current")).toBe("true");
});

function started(resume: ResumeState = "writing") {
  const made = application("AI Engineer", "Halcyon Labs", "queued");
  return { ...made, card: { ...made.card, job_id: "1", origin: "discovered" as const, applied_at: null, is_sent: false, resume } };
}

/** The core after it started an application for the job in the pane. */
function tracks(core: FakeCore, resume?: ResumeState): void {
  const made = started(resume);
  core.answers.set("jobs.apply", made);
  core.answers.set("applications.get", made);
  core.answers.set("applications.list", { applications: [made.card] });
  core.answers.set("jobs.list", list(rows.slice(1)));
  core.answers.set("jobs.get", job({ is_tracked: true, can_score: false }));
}

test("Start application says that it sends nothing, follows the resume until it is ready, and Open it shows it in Applications", async () => {
  const { core, user } = await launch();
  expect(sent(core, "jobs.apply")).toEqual([]);
  expect(screen.queryByRole("button", { name: "Apply now" })).toBeNull();
  tracks(core);
  await user.click(press("Start application"));
  expect(await screen.findByText("The app is writing a resume for it. Nothing is sent.")).toBeTruthy();
  expect(sent(core, "jobs.apply")).toEqual([{ id: "1" }]);
  expect(await violations()).toEqual([]);
  tracks(core, "ready");
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "tailor", state: "succeeded", progress: null, progress_note: null, error_code: null } satisfies Event);
  expect(await screen.findByText("Its resume is ready. Nothing is sent.")).toBeTruthy();
  await user.click(press("Open it"));
  const dialog = within(await screen.findByRole("dialog", { name: "Application" }));
  expect(await dialog.findByRole("region", { name: "Tailored resume" })).toBeTruthy();
});

const atOnce = "“Apply with referral” sends the application at once.";

test("Apply with referral stands beside Start application once an account is connected, says what it does, and then says when the job applies", async () => {
  const core = full();
  core.referrals.hold({});
  const { user } = await launch(core);
  const button = press("Apply with referral");
  expect(hintOf(button)).toMatch(/^Asks 2 people for a referral, then sends the application within 2 days\. 1 to 3 AI calls\.$/);
  expect(screen.queryByText(atOnce)).toBeNull();
  expect(await violations()).toEqual([]);
  tracks(core);
  await user.click(button);
  expect(sent(core, "referrals.start")).toEqual([{ id: "1" }]);
  expect(sent(core, "jobs.apply")).toEqual([]);
  expect(await screen.findByText(/^Applies .*2 days after you chose a referral\.$/)).toBeTruthy();
});

test("a job offers no referral while no account is connected or the user asks nobody, and says why when it did not start", async () => {
  const core = full();
  const { user } = await launch(core);
  expect(screen.queryByRole("button", { name: "Apply with referral" })).toBeNull();
  core.referrals.hold({ settings: { ...choices, asks_first: false } });
  await emit(eventChannel, { type: "people.changed" } satisfies Event);
  await vi.waitFor(() => expect(sent(core, "referrals.list")).toHaveLength(2));
  expect(screen.queryByRole("button", { name: "Apply with referral" })).toBeNull();
  core.referrals.hold({ settings: { ...choices, wait_days: 0, people_per_job: 1 } });
  await emit(eventChannel, { type: "people.changed" } satisfies Event);
  const button = await screen.findByRole<HTMLButtonElement>("button", { name: "Apply with referral" });
  expect(hintOf(button)).toMatch(/^Asks 1 person for a referral and sends the application at once\. /);
  expect(screen.getByText(atOnce)).toBeTruthy();
  core.answers.set("jobs.get", job({ closed_at: now }));
  await user.click(jobButton("Backend Engineer"));
  await vi.waitFor(() => expect(screen.queryByRole("button", { name: "Apply with referral" })).toBeNull());
  expect(screen.queryByText(atOnce), "a closed job has no such button").toBeNull();
  core.answers.set("jobs.get", job());
  await user.click(jobButton("AI Engineer"));
  await screen.findByText(atOnce);
  core.refusals.set("referrals.start", { code: "no_resume", detail: "no resume" });
  await user.click(press("Apply with referral"));
  expect(await screen.findByText("The application did not start")).toBeTruthy();
});

test("R12.26: Add a referrer keeps a name, a contact and whether a form may name them, and the job says what a form gets", async () => {
  const { core, user } = await launch();
  await user.click(press("Add a referrer"));
  const dialog = within(await screen.findByRole("dialog", { name: "Add a referrer" }));
  const save = dialog.getByRole<HTMLButtonElement>("button", { name: "Save" });
  expect(save.disabled).toBe(true);
  expect(dialog.queryByRole("button", { name: "Remove" })).toBeNull();
  await user.type(dialog.getByRole("textbox", { name: "Name" }), "Mira K.");
  await user.type(dialog.getByRole("textbox", { name: "Email or phone" }), "mira@");
  expect(await violations()).toEqual([]);
  core.refusals.set("jobs.set_referrer", { code: "email_invalid", detail: "the email is not 1 address" });
  await user.click(save);
  expect((await dialog.findByRole("alert")).textContent).toContain("The referrer is not saved");
  expect(dialog.getByRole<HTMLInputElement>("textbox", { name: "Name" }).value).toBe("Mira K.");

  core.refusals.delete("jobs.set_referrer");
  const mira = { name: "Mira K.", contact: "mira@example.com", may_name: false };
  core.answers.set("jobs.set_referrer", job({ referrer: mira }));
  core.answers.set("jobs.get", job({ referrer: mira }));
  await user.type(dialog.getByRole("textbox", { name: "Email or phone" }), "example.com");
  await user.click(save);
  expect(await screen.findByText("Mira K. refers you.")).toBeTruthy();
  expect(screen.queryByRole("dialog", { name: "Add a referrer" })).toBeNull();
  expect(sent(core, "jobs.set_referrer").at(-1)).toEqual({ id: "1", referrer: mira });
  expect(screen.getByText(/gets No, because they have not said/)).toBeTruthy();

  await user.click(press("Change"));
  const again = within(await screen.findByRole("dialog", { name: "Add a referrer" }));
  expect(again.getByRole<HTMLInputElement>("textbox", { name: "Name" }).value).toBe("Mira K.");
  const allowed = { ...mira, may_name: true };
  core.answers.set("jobs.set_referrer", job({ referrer: allowed }));
  core.answers.set("jobs.get", job({ referrer: allowed }));
  await user.click(again.getByRole("checkbox", { name: "They said I may use their name" }));
  await user.click(again.getByRole("button", { name: "Save" }));
  expect(await screen.findByText(/A form for this job that asks gets this name\./)).toBeTruthy();
  expect(sent(core, "jobs.set_referrer").at(-1)).toEqual({ id: "1", referrer: allowed });

  await user.click(press("Change"));
  core.answers.set("jobs.set_referrer", job());
  core.answers.set("jobs.get", job());
  await user.click(within(await screen.findByRole("dialog", { name: "Add a referrer" })).getByRole("button", { name: "Remove" }));
  expect(await screen.findByRole("button", { name: "Add a referrer" })).toBeTruthy();
  expect(sent(core, "jobs.set_referrer").at(-1)).toEqual({ id: "1", referrer: null });
});

test("a job keeps its referrer while its application waits, and offers none once the form went out or the job closed", async () => {
  const { core, user } = await launch();
  const made = started("ready");
  tracks(core, "ready");
  await user.click(press("Start application"));
  expect(await screen.findByRole("button", { name: "Add a referrer" })).toBeTruthy();
  core.answers.set("applications.list", { applications: [{ ...made.card, is_sent: true }] });
  await emit(eventChannel, { type: "operation.changed", id: "op-2", kind: "apply", state: "succeeded", progress: null, progress_note: null, error_code: null } satisfies Event);
  await vi.waitFor(() => expect(screen.queryByRole("button", { name: "Add a referrer" })).toBeNull());
  core.answers.set("jobs.get", job({ closed_at: now }));
  await user.click(screen.getByRole("button", { name: /^Backend Engineer/ }));
  expect(screen.queryByRole("button", { name: "Add a referrer" })).toBeNull();
});

test("a job whose application just started does not say that its posting is too short to score", async () => {
  const { core, user } = await launch();
  tracks(core);
  core.answers.set("jobs.get", job({ is_tracked: true, can_score: false }));
  await user.click(press("Start application"));
  await screen.findByText("Application started.");
  await vi.waitFor(() => expect(screen.queryByRole("region", { name: "Fit" })).toBeNull());
  expect(screen.queryByText("The posting says too little to judge the job by.")).toBeNull();
});

test("SRI-81: 3 fast clicks and a double click start 1 application, because the same job stays under the pointer", async () => {
  const { core, user } = await launch();
  tracks(core);
  const button = press("Start application");
  await user.tripleClick(button);
  await screen.findByText("The app is writing a resume for it. Nothing is sent.");
  await user.dblClick(press("Start application"));
  expect(press("Start application")).toBe(button);
  expect(button.disabled).toBe(true);
  expect(screen.getByRole("article", { name: "AI Engineer" })).toBeTruthy();
  expect(sent(core, "jobs.apply")).toEqual([{ id: "1" }]);
});

test("SRI-81: Undo beside the started application takes it back, and the job can start again", async () => {
  const { core, user } = await launch();
  tracks(core);
  await user.click(press("Start application"));
  await screen.findByText("The app is writing a resume for it. Nothing is sent.");
  core.answers.set("applications.remove", {});
  core.answers.set("applications.list", { applications: [] });
  core.answers.set("jobs.list", list(rows));
  core.answers.set("jobs.get", job());
  await user.click(press("Undo"));
  await vi.waitFor(() => expect(press("Start application").disabled).toBe(false));
  expect(sent(core, "applications.remove")).toEqual([{ id: "AI Engineer" }]);
  expect(screen.queryByText("Application started.")).toBeNull();
  await user.click(press("Start application"));
  expect(sent(core, "jobs.apply")).toHaveLength(2);
});

test("SRI-81: a role that has an application through another posting can't start a second one", async () => {
  const core = full();
  core.answers.set("jobs.get", job({ duplicates: [{ id: "9", company: "Halcyon Labs", source: "lever", found_at: now, same_percent: 98, is_tracked: true }] }));
  await launch(core);
  await screen.findByRole("article", { name: "AI Engineer" });
  expect(press("Start application").disabled).toBe(true);
  expect(screen.getByRole("button", { name: "They're different" })).toBeTruthy();
});

test.each([
  ["no_resume", "Open My resume", "My resume"],
  ["resume_flat", "Open My resume", "My resume"],
  ["no_model", "Open AI models", "AI models"],
] as const)("Start application with %s says why, and its button goes where the user can fix it", async (code, button, place) => {
  const { core, user } = await launch();
  core.refusals.set("jobs.apply", { code, detail: "" });
  await user.click(press("Start application"));
  const alert = within(await screen.findByRole("alert"));
  expect(alert.getByRole("heading", { name: "The application did not start" })).toBeTruthy();
  await user.click(alert.getByRole("button", { name: button }));
  expect(await screen.findByRole("heading", { name: place })).toBeTruthy();
});

test.each([
  ["closed", { closed_at: now }],
  ["trashed", { trashed_at: now }],
] as const)("a %s job has no Start application", async (_, more) => {
  const core = full();
  core.answers.set("jobs.get", job(more));
  await launch(core);
  await screen.findByRole("heading", { name: "AI Engineer" });
  expect(screen.queryByRole("button", { name: "Start application" })).toBeNull();
});

test.each(payers("").map(([who, input, words]) => [who, input, words.includes("less than") ? stopsAt("$0.08") : words, words.includes("less than") ? "Each call likely costs less than $0.08." : words] as const))("before a press that scores, with %s, the list and the Fit card say how many calls it is and what it costs", async (_, input, words, each) => {
  const core = full();
  const provider = input.connects?.provider ?? "openai";
  const its = provider === "openai" ? key8 : { provider, model: "a-model", each_usd: null };
  core.answers.set("jobs.list", list(rows, { to_score: named(1), price: its }));
  core.answers.set("jobs.get", job({ price: its }));
  await pays(core, input);
  await launch(core);
  await vi.waitFor(() => expect(cost()).toBe(`${eachIs} ${words}`));
  expect(await screen.findByText("This job has no score yet.")).toBeTruthy();
  expect(hintOf(press("Score this job"))).toBe(`1 AI call. ${each}`);
});

test.each(payers("$0.17"))("before Start application, with %s, the job says how many calls it is and what each one costs", async (_, input, words) => {
  const core = full();
  await pays(core, input);
  await launch(core);
  await vi.waitFor(() => expect(hintOf(press("Start application"))).toBe(`Writes a resume for this job. Sends nothing. 1 to 3 AI calls. ${words}`));
});

test.each([{ is_tracked: true }, { closed_at: now }, { trashed_at: now }] satisfies Partial<Job>[])("a job with %j that can't start names no call", async (more) => {
  const core = full();
  core.answers.set("jobs.get", job(more));
  await launch(core);
  await screen.findByRole("article", { name: "AI Engineer" });
  expect(screen.queryByText(/1 to 3 AI calls/)).toBeNull();
});

test("a score that failed names the call and its cost beside Try again, and also after a press the core refused", async () => {
  const core = full();
  await pays(core, { connects: { provider: "openai", key: "sk-test-key-WXYZ" } });
  core.answers.set("jobs.get", job({ score_error: "score_unparseable" }));
  const { user } = await launch(core);
  const cost = "1 AI call. Each call likely costs less than $0.08.";
  await vi.waitFor(() => expect(hintOf(press("Try again"))).toBe(cost));
  core.refusals.set("scoring.rescore", broke);
  await user.click(press("Try again"));
  await screen.findByText("store_failed");
  expect(hintOf(press("Try again"))).toBe(cost);
});

test("Discover and Applications ask again who pays each time they open, because a plan can be used up since the start", async () => {
  const core = full();
  const made = started("ready");
  core.answers.set("applications.list", { applications: [made.card] });
  core.answers.set("applications.get", made);
  await pays(core, { connects: { provider: "claude" } });
  const { user } = await launch(core);
  await screen.findByText(/Sends nothing\. 1 to 3 AI calls\. On your plan\./);
  await user.click(press("Applications"));
  core.models.usedUp.add("claude");
  await user.click(screen.getByRole("button", { name: /^Discover/ }));
  await screen.findByText(/Sends nothing\. 1 to 3 AI calls\. Each call likely costs less than \$0\.17\./);
  core.models.usedUp.delete("claude");
  await user.click(press("Applications"));
  await user.click(await screen.findByRole("button", { name: /^AI Engineer/ }));
  await user.click(await screen.findByRole("button", { name: "Review and send" }));
  expect(await screen.findByText(/The app can call your AI model for some answers\. On your plan\./)).toBeTruthy();
});

const ended = new Date(2026, 11, 30, 17, 0).getTime();
const today = (hour: number): number => new Date().setHours(hour, 0, 0, 0);

test.each([
  ["both with their dates, on other days", ended, { scan_every: "day", next_scan_at: ended + 48 * 3_600_000 }, "Last scan: Dec 30, 5:00 PM. Next: Jan 1, 5:00 PM."],
  ["each time of today alone", today(7), { scan_every: "hour", next_scan_at: today(23) }, "Last scan: 7:00 AM. Next: 11:00 PM."],
  ["nothing of a next one that the next start brings", ended, { scan_every: "app_open", next_scan_at: null }, "Last scan: Dec 30, 5:00 PM."],
  ["nothing of a next one that only a press starts", ended, { scan_every: "off", next_scan_at: null }, "Last scan: Dec 30, 5:00 PM."],
] as const)("R5.20: the header names the last scan and the next one in 1 line: %s", async (_, finished_at, schedule, words) => {
  const core = full();
  scans(core, scan("succeeded", { finished_at, requested_by: "schedule" }));
  core.answers.set("sources.list", { sources: [greenhouse], last_scan: lastScan, ...daily, ...schedule });
  await launch(core);
  expect(screen.getByText(words).closest("[role=status]")?.textContent).toBe(words);
});

test("R5.20: the header shows a scan that runs alone, and keeps a scan that failed beside the next one", async () => {
  const core = full();
  const schedule = { sources: [], last_scan: lastScan, ...daily, next_scan_at: ended + 48 * 3_600_000 };
  core.answers.set("sources.list", schedule);
  scans(core, scan("running", { progress_note: "0/2/0" }));
  await launch(core);
  expect(screen.getByText("Scanning, 0 of 2 sources. Jobs found: 0").closest("[role=status]")?.textContent).toBe("Scanning, 0 of 2 sources. Jobs found: 0");

  scans(core, scan("failed", { finished_at: ended, error_code: "network" }));
  await moved("failed");
  expect((await screen.findByRole("alert")).textContent).toContain("The app could not reach any job board.");
  expect(screen.getByText("Scan failed.").parentElement?.textContent).toBe("Scan failed. Next: Jan 1, 5:00 PM.");
});
