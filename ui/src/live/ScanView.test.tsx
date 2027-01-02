/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type Language, type LivePage, type ScannedBoard, type ScanRun } from "../api/types";
import { violations } from "../tests/axe";
import { fakeScreen } from "../tests/fake-live";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { laidOut, pageNow } from "../tests/laid-out";
import { application } from "../tests/tracker";

const at = Date.UTC(2027, 0, 2, 4);
const indeed = "https://in.indeed.com/jobs";
const xing = "https://www.xing.com/jobs";

function board(source: string, more: Partial<ScannedBoard> = {}): ScannedBoard {
  return { url: `https://${source}.example`, source, country: "IN", state: "waiting", at: null, new_jobs: 0, reading: null, failure: null, ...more };
}

const companies = { total: 356, over: 356, failed: 0, at, kinds: [{ source: "greenhouse", new_jobs: 6 }, { source: "lever", new_jobs: 2 }, { source: "ashby", new_jobs: 1 }] };
const reads = board("indeed", { url: indeed, state: "now", new_jobs: 3, reading: { what: "results", title: "AI Engineer" } });
const going: ScanRun = { end: null, companies, boards: [reads, board("naukri"), board("glassdoor")] };
const page: LivePage = { id: 9, application_id: null, board: indeed, url: indeed, frames_a_second: 2, answers: null, is_taken: false, pause: "no" };

type Given = { scan?: ScanRun; pages?: LivePage[]; width?: number; language?: Language };

async function launch({ scan = going, pages = [page], width = 1280, language = "en" }: Given = {}) {
  const filling = application("Backend Engineer", "Brightloop", "queued");
  const working = { ...filling, card: { ...filling.card, form: "filling" as const, origin: "discovered" as const, is_sent: false, applied_at: null } };
  const core = fakeCore({ applications: [working, application("Data Engineer", "Nexwave")], settings: { language } });
  core.live.scans(scan);
  core.live.hold(...pages);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay({ width });
  fakeScreen({ width: 676, height: 540 });
  await openPage();
  return { core, user: userEvent.setup() };
}

async function opened(given: Given = {}) {
  const started = await launch(given);
  await started.user.click(await screen.findByRole("button", { name: /^(Job scan|Jobsuche):/ }));
  await screen.findByRole("heading", { level: 1, name: /^(Job scan|Jobsuche)$/ });
  return started;
}

async function goesOn(core: FakeCore, scan: ScanRun, ...pages: LivePage[]): Promise<void> {
  core.live.scans(scan);
  core.live.hold(...pages);
  await emit(eventChannel, { type: "scan.changed" });
  await emit(eventChannel, { type: "browser.pages_changed" });
}

/** Each step as its title, with its line. */
function steps(): string[] {
  return [...document.querySelectorAll("main ol > li")].map((row) => [...row.querySelectorAll("span.flex-1, p")].map(({ textContent }) => textContent).join(" | "));
}

function rows(): (string | undefined)[] {
  const [sidebar] = screen.getAllByRole("navigation");
  return [...(sidebar as HTMLElement).querySelectorAll("details button:not([aria-haspopup])")].map((row) => row.getAttribute("aria-label")?.split(":")[0]);
}

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

test("a scan is a row in Working, under those at work, with no More, and its ring shows a board open in Chrome", async () => {
  const { core } = await launch();
  const row = await screen.findByRole("button", { name: "Job scan: 356 of 359 sources" });
  expect(rows()).toEqual(["Brightloop", "Job scan", "Nexwave"]);
  expect(row.closest("details")?.querySelector("summary")?.textContent).toBe("Working3");
  expect(row.querySelector(".at-work")).not.toBeNull();
  expect(within(row.parentElement as HTMLElement).getAllByRole("button")).toHaveLength(1);
  await goesOn(core, going);
  await waitFor(() => expect(row.querySelector(".at-work")).toBeNull());
  expect(await violations()).toEqual([]);
});

test("no scan, no row", async () => {
  const core = fakeCore({ applications: [application("Data Engineer", "Nexwave")] });
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay({ width: 1280 });
  await openPage();
  await screen.findByRole("button", { name: /^Nexwave:/ });
  expect(rows()).toEqual(["Nexwave"]);
});

test("a press on the row shows what the scan read, reads now and will read, beside the page that it reads", async () => {
  const { core, user } = await opened();
  expect(screen.getByText("New jobs so far: 12")).toBeTruthy();
  expect(steps()).toEqual(["Company job boards", "Indeed | Reading the AI Engineer results", "Naukri", "Glassdoor"]);
  expect([...document.querySelectorAll("main dl > div")].map(({ textContent }) => textContent)).toEqual(["GreenhouseNew: 6", "LeverNew: 2", "AshbyNew: 1"]);
  await waitFor(() => expect(core.live.shown()?.page).toBe(9));
  for (const name of ["Take control", "Pause here", "Stop this application", "More", "Mark as settled"]) expect(screen.queryByRole("button", { name }), name).toBeNull();
  for (const words of ["Your notes", "Take control to change something"]) expect(screen.queryByText(words), words).toBeNull();
  expect(await violations()).toEqual([]);

  const read = { ...reads, reading: { what: "job", title: "Data Engineer" } } as const;
  await goesOn(core, { ...going, boards: [read, board("naukri"), board("glassdoor")] }, page);
  expect(await screen.findByText("Reading the job: Data Engineer")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Close" }));
  expect(await screen.findByRole("heading", { level: 1, name: "Discover" })).toBeTruthy();
  await waitFor(() => expect(core.live.shown(), "nobody watches the page").toBeUndefined());
});

test("the picture moves on to the board that the app still reads", async () => {
  const second = board("xing", { url: xing, state: "now", reading: { what: "results", title: "AI Engineer" } });
  const other = { ...page, id: 10, board: xing, url: xing };
  const { core } = await opened({ scan: { ...going, boards: [reads, second] }, pages: [page, other] });
  await waitFor(() => expect(core.live.shown()?.page).toBe(9));
  expect(screen.getAllByText("Now")).toHaveLength(2);
  expect(document.querySelectorAll("[aria-current=step]"), "1 step is the one on the screen").toHaveLength(1);
  await goesOn(core, { ...going, boards: [{ ...reads, state: "done", at: at + 1, reading: null }, second] }, other);
  await waitFor(() => expect(core.live.shown()?.page).toBe(10));
  expect(steps()).toEqual(["Company job boards", "Indeed | New: 3", "XING | Reading the AI Engineer results"]);
});

test("a board that still loads its page leaves the view to the next one, and the view waits for the first page", async () => {
  const second = board("xing", { url: xing, state: "now", reading: { what: "results", title: "AI Engineer" } });
  const scan = { ...going, boards: [reads, second] };
  const { core } = await opened({ scan, pages: [] });
  expect(screen.getByRole("region", { name: "The page the app is working on" }).getAttribute("aria-busy")).toBe("true");
  expect(screen.queryByText("Company job boards need no browser.")).toBeNull();
  expect(core.live.shown()).toBeUndefined();
  await goesOn(core, scan, { ...page, id: 10, board: xing, url: xing });
  await waitFor(() => expect(core.live.shown()?.page).toBe(10));
  await goesOn(core, scan, page, { ...page, id: 10, board: xing, url: xing });
  await waitFor(() => expect(core.live.shown()?.page).toBe(9));
});

test("a board that failed is never done, and says why", async () => {
  const failed = board("xing", { state: "failed", at: at + 1, failure: "board_timed_out" });
  await opened({ scan: { ...going, companies: { ...companies, failed: 3 }, boards: [failed, reads] } });
  expect(steps().slice(0, 2)).toEqual(["Company job boards | Sources not fully read: 3. The next scan reads them again.", "XING | This job board took too long to answer."]);
  const [first, second] = document.querySelectorAll("main ol > li");
  expect(first?.querySelector(".bg-goodSoft")).not.toBeNull();
  expect(within(second as HTMLElement).getByRole("img", { name: "Not fully read" })).toBeTruthy();
});

test("a board that failed keeps the new jobs that it gave", async () => {
  await opened({ scan: { ...going, boards: [board("indeed", { state: "failed", at: at + 1, new_jobs: 27, failure: "board_timed_out" })] }, pages: [] });
  expect(steps()[1]).toBe("Indeed | New: 27\nThis job board took too long to answer.");
});

test("company boards that all failed are not done", async () => {
  await opened({ scan: { ...going, companies: { total: 2, over: 2, failed: 2, at, kinds: [] } } });
  expect(document.querySelector("main ol > li:first-child [aria-label='Not fully read']")).not.toBeNull();
});

test("2 boards with 1 name say their country", async () => {
  const german = board("indeed", { url: "https://de.indeed.com/jobs", country: "DE" });
  await opened({ scan: { ...going, boards: [reads, german, board("naukri")] } });
  expect(steps().slice(1).map((step) => step.split(" | ")[0])).toEqual(["Indeed, India", "Indeed, Germany", "Naukri"]);
});

test("while the app reads company boards, the view says why it has no page", async () => {
  await opened({ scan: { ...going, companies: { ...companies, over: 38 }, boards: [board("naukri")] }, pages: [] });
  expect(steps()).toEqual(["Company job boards | 38 of 356 sources", "Naukri"]);
  expect(screen.getByText("Company job boards need no browser.")).toBeTruthy();
});

test("once the company boards are read, the view says no more that they need no browser", async () => {
  await opened({ scan: { ...going, boards: [board("naukri")] }, pages: [] });
  expect(screen.queryByText("Company job boards need no browser.")).toBeNull();
  expect(screen.getByText("Nothing to show.")).toBeTruthy();
});

test("the row of a scan that ended stands in Settled, and its open view stays", async () => {
  const { core } = await opened();
  const done = { ...reads, state: "done", at: at + 1, reading: null } as const;
  await goesOn(core, { end: { at: at + 2, error: null }, companies, boards: [done] });
  const row = await screen.findByRole("button", { name: "Job scan: New jobs: 12" });
  expect(row.closest("details")?.querySelector("summary")?.textContent).toBe("Settled1");
  expect(row.getAttribute("aria-current")).toBe("page");
  expect(screen.getByText("New jobs: 12", { selector: "main p" })).toBeTruthy();
  expect(steps()).toEqual(["Company job boards", "Indeed | New: 3"]);
  expect(screen.getByText("Nothing to show.")).toBeTruthy();
});

test("a scan that ended early keeps what it read and says why, and the boards to come go away", async () => {
  await opened({ scan: { ...going, end: { at: at + 2, error: "network" } }, pages: [] });
  expect(screen.getByRole("button", { name: "Job scan: Scan failed." })).toBeTruthy();
  expect(steps()).toEqual(["Company job boards", "Indeed | New: 3", "The scan ended early | The app could not connect to the network."]);
  expect(document.querySelectorAll("main ol .pulse")).toHaveLength(0);
});

test("a page of a scan is no sign-in page", async () => {
  await launch();
  await screen.findByRole("button", { name: /^Job scan:/ });
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a message goes to a new chat", async () => {
  const { core, user } = await opened();
  const field = screen.getByRole("textbox", { name: "Message Casey" });
  expect(field.getAttribute("placeholder")).toBe("Tell Casey what to look for");
  await user.type(field, "Look for data jobs too{Enter}");
  expect(await screen.findByRole("dialog", { name: "Casey" })).toBeTruthy();
  const of = (action: string) => core.sent.filter(({ name }) => name === action).map(({ input }) => input);
  expect(of("chats.new")).toEqual([{}]);
  expect(of("chats.send")).toMatchObject([{ text: "Look for data jobs too", sees: { screen: "discover", job_id: null, application_id: null } }]);
});

test.each(["en", "de"] as const)("nothing is cut in the narrow window in %s", async (language) => {
  const both = [reads, board("xing", { state: "failed", at: at + 1, failure: "board_timed_out" })];
  await opened({ width: 1024, language, scan: { ...going, companies: { ...companies, failed: 3 }, boards: both } });
  const cut = await laidOut(new Map([[language, { width: 1024, height: 680, html: pageNow() }]]), (page) =>
    [...page.querySelectorAll("main h1, main header p, main li span, main li p, main dd, main dt, nav button")]
      .filter((one) => one.scrollWidth > one.clientWidth + 1 && getComputedStyle(one).display !== "inline")
      .map(({ textContent }) => textContent),
  );
  expect(cut.get(language)).toEqual([]);
});
