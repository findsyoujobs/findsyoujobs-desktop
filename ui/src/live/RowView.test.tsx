/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { Input } from "../api/client";
import { eventChannel, type FormRun, type FormState, type Hand, type LivePage, type RunStep, type RunSteps, type RunWants, type StepField } from "../api/types";
import { violations } from "../tests/axe";
import { codeOf, formOf, runOf } from "../tests/fake-applying";
import { fakeScreen } from "../tests/fake-live";
import { mail } from "../tests/fake-mail";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { hintOf } from "../tests/hints";
import { laidOut, pageNow } from "../tests/laid-out";
import { application } from "../tests/tracker";

const id = "Backend Engineer";
const going = { operation_id: "op-1", state: "running", waits_for: null } as const;
const page: LivePage = { id: 7, application_id: id, board: null, url: "https://boards.tideline.example/jobs/7", frames_a_second: 28, answers: { filled: 19, left: 2 }, is_taken: false, pause: "no" };
const run: FormRun = { id: "run-1", status: "submitted", code: null, detail: "", final_url: "", evidence_from: "page", evidence: "Thank you.", folder: "/data/run-1", screenshots: 0, started_at: 1, submitted_at: 2 };

async function launch(...pages: LivePage[]) {
  return launchAt(null, ...pages);
}

function step(kind: RunStep["kind"], state: RunStep["state"] = "done", more: Partial<RunStep> = {}): RunStep {
  return { kind, state, at: state === "planned" ? null : at(9, 38), page: null, fields: [], ...more };
}

function field(label: string, state: StepField["state"], answer = ""): StepField {
  return { section: "", label, answer, source: null, state, filled_at: null };
}

/** A time of day of today. */
function at(hour: number, minute: number): number {
  return new Date().setHours(hour, minute, 0, 0);
}

const written = {
  id: "doc-1", markdown: "# Asha Verma", html: "<h1>Asha Verma</h1>", changes: { added: [], moved_up: [], shortened: [], left_out: [] }, notes: [], guidance: "", model: "claude-haiku-5.5",
  cost_usd: null, created_at: 1, edited_at: null, is_out_of_date: false,
};
const email = field("Email", "filled", "asha@example.com");
const filling = [step("opened"), step("page", "now", { page: 1, fields: [email, field("Why us?", "writing")] }), step("next_page_or_submit", "planned")];

function says(core: FakeCore, steps: readonly RunStep[], more: Partial<RunSteps> = {}): void {
  core.answers.set("apply.steps", { ended_at: null, may_be_out: false, pause: null, steps, ...more });
}

/** Opens the row of an application whose run stands at `step` already. */
async function launchAt(step: string | null, ...pages: LivePage[]) {
  const made = application(id, "Tideline", "queued");
  const core = fakeCore({ applications: [{ ...made, history: [], card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false, resume: "ready" } }, application("Data Engineer", "Nexwave")] });
  core.answers.set("apply.get", formOf(id, { going }));
  core.answers.set("operations.get", runOf("op-1", step));
  says(core, filling);
  core.answers.set("documents.get", { application_id: id, document: null, writing: null, failed: null, refused: null });
  core.live.hold(...pages);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  const window = fakeScreen({ width: 676, height: 540 });
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: /^Tideline:/ }));
  await screen.findByRole("heading", { name: "Backend Engineer" });
  return { core, user, window };
}

/** What each step says, top to bottom: its title, its time and its line. */
function shown(): string[] {
  return [...screen.getByRole("list").children].map((row) => [...row.querySelectorAll(":scope > div > div > span:not(.contents), :scope > div > p")].map((part) => part.textContent).join(" | "));
}

function theFrame(): HTMLElement {
  return screen.getByRole("region", { name: "The page the app is working on" });
}

async function pagesChange(core: FakeCore, ...pages: LivePage[]): Promise<void> {
  core.live.hold(...pages);
  await emit(eventChannel, { type: "browser.pages_changed" });
}

/** The run stands at `step`, or with no step it came to its end. */
async function runGoes(step: string | null): Promise<void> {
  const now = step === null ? { state: "succeeded", progress: null } : { state: "running", progress: 0.3 };
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", ...now, progress_note: step, error_code: null });
}

async function runEnds(core: FakeCore, steps: readonly RunStep[], ...runs: FormRun[]): Promise<void> {
  says(core, steps, { ended_at: at(9, 42) });
  core.answers.set("apply.get", formOf(id, { runs }));
  await pagesChange(core);
  await runGoes(null);
}

/** Holds each call of an action until the function it returns runs. */
function holdsBack(core: FakeCore, action: string): () => void {
  let free = () => {};
  core.holds.set(action, new Promise((resolve) => (free = resolve)));
  return () => free();
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

/** Says what the run wants from the candidate, or null once it goes on. */
async function runWants(core: FakeCore, run_wants: RunWants | null): Promise<void> {
  const { card, ...made } = application(id, "Tideline", "queued");
  core.answers.set("applications.get", { ...made, history: [], card: { ...card, origin: "discovered", is_sent: false, resume: "ready", run_wants, needs_user: run_wants !== null } });
  await emit(eventChannel, { type: "applications.changed" });
}

/** The steps that the list marks as the current one. */
function current(): string[] {
  return [...screen.getByRole("list").querySelectorAll("[aria-current='step']")].map((row) => row.querySelector("span.flex-1")?.textContent ?? "");
}

/** Gives the window a picture of the page, and the candidate the page. */
async function takesControl({ core, user }: Awaited<ReturnType<typeof launch>>): Promise<HTMLElement> {
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.send(7, "the form");
  const take = await screen.findByRole("button", { name: "Take control" });
  expect(hintOf(take)).toBe("Type into the page yourself. Autopilot waits.");
  await user.click(take);
  return screen.findByRole("application", { name: "Your keys and clicks go to this page" });
}

function hands(core: FakeCore): Hand[] {
  return (sent(core, "browser.input") as Input<"browser.input">[]).flatMap(({ events }) => events);
}

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

test("the form that the app fills shows in the window, at the size of its room, until the candidate goes elsewhere", async () => {
  const { core, user, window } = await launch(page);
  await waitFor(() => expect(core.live.shown()).toEqual({ page: 7, width: 1352, height: 1080 }));
  expect(theFrame().getAttribute("aria-busy")).toBe("true");
  core.live.send(7, "the empty form");
  await waitFor(() => expect(theFrame().getAttribute("aria-busy")).toBe("false"));
  core.live.send(7, "the first name");
  await waitFor(() => expect(window.drawn).toEqual(["the empty form", "the first name"]));
  expect(within(screen.getByRole("navigation")).getAllByRole("button", { current: "page" }).map((one) => one.getAttribute("aria-label"))).toEqual(["Tideline: Resume ready"]);
  expect(await violations()).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Discover" }));
  await waitFor(() => expect(core.live.shown()).toBeUndefined());
  expect(core.reported).toEqual([]);
});

test("over a row, Casey sees the application whose form it shows", async () => {
  const { user } = await launch(page);
  await user.click(screen.getByRole("button", { name: "Open Casey" }));
  expect(await screen.findByText("Casey sees: Applications, Backend Engineer at Tideline")).toBeTruthy();
});

test("a view that opens before the form does shows the page as soon as there is 1", async () => {
  const { core } = await launch();
  expect(theFrame().getAttribute("aria-busy")).toBe("true");
  expect(sent(core, "browser.show")).toEqual([]);
  await pagesChange(core, { ...page, id: 8, application_id: "another" }, page);
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
});

test("a window that changes its size asks for pictures of the new size, and a hidden one asks for none", async () => {
  const { core, window } = await launch(page);
  await waitFor(() => expect(core.live.shown()?.width).toBe(1352));
  window.resize({ width: 500, height: 400.4 });
  await waitFor(() => expect(core.live.shown()).toEqual({ page: 7, width: 1000, height: 801 }));
  window.hide(true);
  await waitFor(() => expect(core.live.shown()).toBeUndefined());
  window.hide(false);
  await waitFor(() => expect(core.live.shown()).toEqual({ page: 7, width: 1000, height: 801 }));
});

test("a window that falls behind draws the newest picture and skips the ones before it", async () => {
  const { core, window } = await launch(page);
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  for (const picture of ["1", "2", "3", "4"]) core.live.send(7, picture);
  await waitFor(() => expect(window.drawn).toEqual(["1", "4"]));
});

test("a picture of the page before never shows as the page of now", async () => {
  const { core, window } = await launch(page);
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
  await pagesChange(core, { ...page, id: 9 });
  await waitFor(() => expect(core.live.shown()?.page).toBe(9));
  core.live.send(7, "late");
  core.live.send(9, "now");
  await waitFor(() => expect(window.drawn).toEqual(["now"]));
});

test("a page that does not show says why, and Try again asks for it anew", async () => {
  const { core, user } = await launch();
  core.refusals.set("browser.show", { code: "browser_timed_out", detail: "no answer" });
  await pagesChange(core, page);
  const failure = within(await within(theFrame()).findByRole("alert"));
  expect(failure.getByText("The page did not show")).toBeTruthy();
  expect(await violations()).toEqual([]);
  core.refusals.clear();
  await user.click(failure.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
  expect(within(theFrame()).queryByRole("alert")).toBeNull();
});

test("a picture that the window can't draw says so", async () => {
  const { core } = await launch(page);
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.send(7, "broken");
  expect(await within(theFrame()).findByRole("alert")).toBeTruthy();
  expect(core.reported).toHaveLength(1);
});

test("a candidate with no mailbox gets from the code to the Mailbox section of Settings", async () => {
  const { core, user } = await launch(page);
  says(core, [step("opened"), step("code_asked", "waiting")]);
  core.answers.set("apply.get", formOf(id, { going, code: codeOf() }));
  await runGoes("code");
  await user.click(await screen.findByRole("button", { name: "Connect your mailbox" }));
  expect(await screen.findByRole("heading", { name: "Mailbox", level: 2 })).toBeTruthy();
});

test("a shortcut of the window stays with the window, and Shift and Tab lead out of the page", async () => {
  const app = await launch(page);
  const canvas = await takesControl(app);
  for (const press of [{ key: "v", metaKey: true }, { key: "v", ctrlKey: true }, { key: "Tab", shiftKey: true }]) {
    expect(fireEvent.keyDown(canvas, press)).toBe(true);
  }
  fireEvent.keyDown(canvas, { key: "@", code: "KeyQ", keyCode: 81, ctrlKey: true, altKey: true });
  await waitFor(() => expect(hands(app.core)).toEqual([{ type: "key", down: true, key: "@", code: "KeyQ", key_code: 81 }]));
});

test("the page takes no click, no wheel, no key and no paste while the app works on it, and says what to do first", async () => {
  const { core, user } = await launch(page);
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  expect(screen.queryByText("Take control to change something"), "nobody can take a page that does not show yet").toBeNull();
  core.live.send(7, "the form");
  await screen.findByRole("button", { name: "Take control" });
  expect(theFrame().querySelector(".at-page")).toBeTruthy();
  const canvas = theFrame().querySelector("canvas") as HTMLCanvasElement;
  await user.click(canvas);
  await user.keyboard("60 days");
  fireEvent.wheel(canvas, { deltaY: 100 });
  fireEvent.keyDown(canvas, { key: "a", code: "KeyA", keyCode: 65 });
  fireEvent.paste(canvas, { clipboardData: { getData: () => "60 days" } });
  expect([canvas.tabIndex, sent(core, "browser.input"), sent(core, "browser.take_control")]).toEqual([-1, [], []]);
  expect(canvas.parentElement?.contains(screen.getByText("Take control to change something")), "the words stand on the page").toBe(true);
  await user.click(screen.getByRole("button", { name: "Take control" }));
  await user.click(await screen.findByRole("application", { name: "Your keys and clicks go to this page" }));
  await waitFor(() => expect(hands(core).length, "the same click goes to the page once the candidate has it").toBeGreaterThan(0));
  expect(screen.queryByText("Take control to change something")).toBeNull();
});

test("the candidate who leaves the row hands the page back", async () => {
  const app = await launch(page);
  await takesControl(app);
  await app.user.click(screen.getByRole("button", { name: "Discover" }));
  await waitFor(() => expect(sent(app.core, "browser.hand_back")).toEqual([{ page: 7 }]));
});

test("a page that the app does not give says why", async () => {
  const { core, user } = await launch(page);
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.send(7, "the form");
  core.refusals.set("browser.take_control", { code: "browser_timed_out", detail: "no answer" });
  await user.click(await screen.findByRole("button", { name: "Take control" }));
  const failure = within(await within(theFrame()).findByRole("alert"));
  expect(screen.queryByText("You have control")).toBeNull();
  core.refusals.clear();
  await user.click(failure.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(within(theFrame()).queryByRole("alert")).toBeNull());
});

test("a test run keeps its page, and the browser says so while the picture goes on", async () => {
  const { core, user } = await launch(page);
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.send(7, "the form");
  core.refusals.set("browser.take_control", { code: "stopped_before_submit", detail: "" });
  await user.click(await screen.findByRole("button", { name: "Take control" }));
  const words = "This is a test run. You can't take control, because a click of yours could send the application.";
  expect(await within(theFrame()).findByText(words)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Take control" })).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
  core.live.send(7, "the next frame");
  await runGoes("filling");
  expect(screen.getByText(words)).toBeTruthy();
  expect(core.reported).toEqual([]);
  expect(await violations()).toEqual([]);
});

test("what the candidate pastes on the page they have goes to that page, as text", async () => {
  const launched = await launch(page);
  const canvas = await takesControl(launched);
  fireEvent.paste(canvas, { clipboardData: { getData: (kind: string) => (kind === "text/plain" ? "correct Horse 9" : "") } });
  await waitFor(() => expect(hands(launched.core)).toEqual([{ type: "text", text: "correct Horse 9" }]));
});
test("the candidate takes the page, their mouse and keys go to it, and they hand it back", async () => {
  const app = await launch(page);
  const { core, user } = app;
  const canvas = await takesControl(app);
  expect(sent(core, "browser.take_control")).toEqual([{ page: 7 }]);
  expect(screen.getByRole("button", { name: "Tideline: You have control" })).toBeTruthy();
  expect(screen.getByText("You are typing")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Take control" })).toBeNull();
  expect(screen.getByRole("button", { name: "Stop this application" })).toBeTruthy();
  expect(await violations()).toEqual([]);

  fireEvent.pointerDown(canvas, { button: 0, buttons: 1, clientX: 0, clientY: 0 });
  fireEvent.pointerMove(canvas, { buttons: 1, clientX: 200, clientY: 100 });
  fireEvent.pointerMove(canvas, { buttons: 1, clientX: 338, clientY: 270 });
  fireEvent.pointerUp(canvas, { button: 0, buttons: 0, clientX: 2000, clientY: 540 });
  fireEvent.pointerDown(canvas, { button: 2, buttons: 2 });
  fireEvent.pointerUp(canvas, { button: 2, buttons: 0 });
  fireEvent.wheel(canvas, { deltaY: 120, clientX: 338, clientY: 540 });
  await waitFor(() => expect(hands(core)).toHaveLength(4));
  expect(hands(core)).toEqual([
    { type: "mouse", action: "mousePressed", x: 0, y: 0, held: true, wheel: 0 },
    { type: "mouse", action: "mouseMoved", x: 0.5, y: 0.5, held: true, wheel: 0 },
    { type: "mouse", action: "mouseReleased", x: 1, y: 1, held: false, wheel: 0 },
    { type: "mouse", action: "mouseWheel", x: 0.5, y: 1, held: false, wheel: 120 },
  ]);

  expect(fireEvent.keyDown(canvas, { key: "a", code: "KeyA", keyCode: 65 })).toBe(false);
  fireEvent.keyUp(canvas, { key: "a", code: "KeyA", keyCode: 65 });
  await waitFor(() => expect(hands(core).slice(4)).toEqual([true, false].map((down) => ({ type: "key", down, key: "a", code: "KeyA", key_code: 65 }))));

  const handBack = screen.getByRole("button", { name: "Hand back" });
  expect(hintOf(handBack)).toBe("Give the page back to autopilot");
  fireEvent.click(handBack);
  fireEvent.keyDown(canvas, { key: "c", code: "KeyC", keyCode: 67 });
  expect(await screen.findByText("Writing the answer to: Why us?")).toBeTruthy();
  expect(sent(core, "browser.hand_back")).toEqual([{ page: 7 }]);
  fireEvent.pointerMove(canvas, { clientX: 300, clientY: 100 });
  fireEvent.keyDown(canvas, { key: "b", code: "KeyB", keyCode: 66 });
  expect(screen.queryByRole("application")).toBeNull();
  app.window.resize({ width: 500, height: 400 });
  await waitFor(() => expect(core.live.shown()).toEqual({ page: 7, width: 1000, height: 800 }));
  expect(hands(core)).toHaveLength(6);
  expect(core.reported).toEqual([]);
});


test("the steps grow as the run does: what it did, what it does now, and the press on Submit behind a dotted line", async () => {
  const { core } = await launch(page);
  await waitFor(() => expect(shown()).toEqual(["Opened the form | 9:38 AM", "Page 1 | Now | Writing the answer to: Why us?", "Press Submit"]));
  const rows = screen.getByRole("list").children;
  expect(rows[1]?.getAttribute("aria-current")).toBe("step");
  expect(rows[1]?.querySelector(".border-dotted")).toBeTruthy();
  expect(rows[0]?.querySelector(".border-dotted")).toBeNull();
  expect(await violations()).toEqual([]);

  says(core, [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("page", "now", { page: 2, fields: [field("Notice period", "typing", "60 days")] }), step("submit", "planned")]);
  await pagesChange(core, page);
  await waitFor(() => expect(shown()).toEqual(["Opened the form | 9:38 AM", "Page 1 | 9:38 AM", "Page 2 | Now | Typing the answer to: Notice period", "Press Submit"]));
  expect(rows[2]?.querySelector(".border-dotted")).toBeTruthy();
  expect(rows[1]?.querySelector(".border-dotted")).toBeNull();
});

test("while the run goes on, the app asks for no last picture", async () => {
  const { core } = await launch(page);
  await waitFor(() => expect(shown()).toHaveLength(3));
  const reads = sent(core, "apply.steps").length;
  await pagesChange(core, page);
  await waitFor(() => expect(sent(core, "apply.steps")).toHaveLength(reads + 1));
  expect(sent(core, "apply.picture")).toEqual([]);
});

test("changes that come while the app reads the steps bring 1 more read", async () => {
  const { core } = await launch(page);
  await waitFor(() => expect(shown()).toHaveLength(3));
  const reads = sent(core, "apply.steps").length;
  const free = holdsBack(core, "apply.steps");
  for (const note of ["filling", "filling", "filling"]) await runGoes(note);
  await waitFor(() => expect(sent(core, "apply.steps")).toHaveLength(reads + 1));
  free();
  await waitFor(() => expect(sent(core, "apply.steps")).toHaveLength(reads + 2));
});

test("another row never shows the steps, the stop or the failure of the row before it", async () => {
  const { core, user } = await launch(page);
  await waitFor(() => expect(shown()).toHaveLength(3));
  await screen.findByRole("button", { name: "Stop this application" });
  const first = holdsBack(core, "apply.steps");
  await runGoes("filling");
  const second = holdsBack(core, "apply.steps");
  await user.click(screen.getByRole("button", { name: /^Nexwave:/ }));
  await screen.findByRole("heading", { name: "Data Engineer" });
  await waitFor(() => expect(shown()).toEqual(["You logged this application | Nov 30"]));
  expect(screen.queryByRole("button", { name: "Stop this application" })).toBeNull();
  first();
  await waitFor(() => expect(sent(core, "apply.steps").at(-1)).toEqual({ id: "Data Engineer" }));
  expect(shown()).toEqual(["You logged this application | Nov 30"]);
  says(core, []);
  second();
  core.refusals.set("applications.set_settled", { code: "store_busy", detail: "" });
  await user.click(screen.getByRole("button", { name: "More: Tideline" }));
  await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Mark as settled" }));
  await screen.findByRole("alert");
  expect(within(screen.getByRole("main")).queryByRole("alert")).toBeNull();
});

test("no step is read for a row that the candidate left", async () => {
  const { core, user } = await launch(page);
  await waitFor(() => expect(shown()).toHaveLength(3));
  await user.click(screen.getByRole("button", { name: "Discover" }));
  await waitFor(() => expect(core.live.shown()).toBeUndefined());
  const reads = sent(core, "apply.steps").length;
  await pagesChange(core, page);
  await waitFor(() => expect(sent(core, "browser.pages").length).toBeGreaterThan(1));
  expect(sent(core, "apply.steps")).toHaveLength(reads);
});

test("the step that runs comes into view, except while the pointer rests on the list", async () => {
  const { core } = await launch(page);
  await waitFor(() => expect(shown()).toHaveLength(3));
  const scrolled = vi.spyOn(HTMLElement.prototype, "scrollIntoView");
  const done = [step("opened"), step("page", "done", { page: 1, fields: [email] })];
  says(core, [...done, step("page", "now", { page: 2 })]);
  await pagesChange(core, page);
  await waitFor(() => expect(shown()).toHaveLength(3));
  await waitFor(() => expect(scrolled).toHaveBeenCalledWith({ block: "nearest" }));
  const list = screen.getByRole("list");
  const matches = list.matches.bind(list);
  list.matches = (what: string) => what === ":hover" || matches(what);
  scrolled.mockClear();
  says(core, [...done, step("page", "done", { page: 2 }), step("page", "now", { page: 3 })]);
  await pagesChange(core, page);
  await waitFor(() => expect(shown()).toHaveLength(4));
  expect(scrolled).not.toHaveBeenCalled();
});

test("nobody takes a page before its form is there", async () => {
  const { core } = await launch({ ...page, answers: null });
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.send(7, "the posting");
  await waitFor(() => expect(theFrame().getAttribute("aria-busy")).toBe("false"));
  expect(screen.queryByRole("button", { name: "Take control" })).toBeNull();
});

test("a resume that the app just wrote takes the place of nothing", async () => {
  const { core } = await launch();
  core.answers.set("apply.get", formOf(id));
  says(core, []);
  await runGoes(null);
  expect(await screen.findByText("Nothing to show.")).toBeTruthy();
  core.answers.set("documents.get", { application_id: id, writing: null, failed: null, refused: null, document: written });
  await emit(eventChannel, { type: "operation.changed", id: "op-2", kind: "tailor", state: "succeeded", progress: null, progress_note: null, error_code: null });
  expect(await screen.findByRole("heading", { name: "Asha Verma" })).toBeTruthy();
});

test("See them opens what went in the form, and closes it again", async () => {
  const { core, user } = await launch(page);
  says(core, [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("page", "now", { page: 2 }), step("submit", "planned")]);
  await pagesChange(core, page);
  const see = await screen.findByRole("button", { name: "See them" });
  expect(screen.queryByText("asha@example.com")).toBeNull();
  await user.click(see);
  expect(screen.getByText("Email").nextElementSibling?.textContent).toBe("asha@example.com");
  expect(see.getAttribute("aria-expanded")).toBe("true");
  expect(await violations()).toEqual([]);
  await user.click(see);
  expect(screen.queryByText("asha@example.com")).toBeNull();
});

test("a run that sends nothing ends at a stop before Submit", async () => {
  const { core } = await launch(page);
  says(core, [step("opened"), step("page", "now", { page: 1 }), step("next_page_or_stop", "planned")]);
  await pagesChange(core, page);
  await waitFor(() => expect(shown().at(-1)).toBe("Stop before Submit"));
});

test("the bar names the address, and says Live only while the app has the page", async () => {
  const app = await launch(page);
  const { user } = app;
  const browser = within(theFrame());
  expect(browser.getByText("https://boards.tideline.example/jobs/7").closest("div")?.querySelector("svg")).toBeTruthy();
  expect(browser.getByText("Live")).toBeTruthy();
  expect(theFrame().querySelector(".at-page")).toBeTruthy();
  await takesControl(app);
  expect(browser.queryByText("Live")).toBeNull();
  expect(browser.getByText("You are typing")).toBeTruthy();
  expect(theFrame().querySelector(".at-page")).toBeNull();
  expect(screen.getByText("Paused while you have control")).toBeTruthy();
  expect(screen.queryByText(/Writing the answer/)).toBeNull();
  await user.click(browser.getByRole("button", { name: "Hand back" }));
  expect(await screen.findByText("Writing the answer to: Why us?")).toBeTruthy();
});

test("an application that waits behind another form says so, and nothing says that it opens", async () => {
  const { core, user } = await launch({ ...page, application_id: "another" });
  says(core, []);
  await runGoes("chrome");
  await waitFor(() => expect(shown()).toEqual(["Open the form | Now | Google Chrome is starting. The first start can take a minute.", "Press Submit"]));
  core.answers.set("apply.get", formOf(id, { going: { ...going, state: "queued" } }));
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", progress: null, progress_note: null, error_code: null, state: "queued" });
  await waitFor(() => expect(shown()).toEqual(["Open the form | Queued for autopilot. Autopilot fills 1 form at a time.", "Press Submit"]));
  expect(screen.getByRole("region", { name: "Nothing to show." }).getAttribute("aria-busy")).toBe("false");
  expect(await violations()).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Stop this application" }));
  await waitFor(() => expect(sent(core, "operations.cancel")).toEqual([{ id: "op-1" }]));
});

test("Stop this application cancels the run, a stop that fails says so, and the last step then says that nothing went out", async () => {
  const { core, user } = await launch(page);
  core.refusals.set("operations.cancel", { code: "store_busy", detail: "" });
  const stop = await screen.findByRole("button", { name: "Stop this application" });
  expect(hintOf(stop)).toBe("Close the form and leave it unsent");
  await user.click(stop);
  const failure = within(await screen.findByRole("alert"));
  expect(failure.getByText("The app did not stop")).toBeTruthy();
  core.refusals.clear();
  await user.click(failure.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(sent(core, "operations.cancel")).toHaveLength(2));
  const { card } = application(id, "Tideline", "queued");
  const stopped = { ...card, origin: "discovered", applied_at: null, is_sent: false, resume: "ready", form: "stopped" };
  core.answers.set("applications.get", { ...application(id, "Tideline", "queued"), card: stopped });
  await runEnds(core, [step("opened"), step("page", "done", { page: 1, fields: [email] })], { ...run, status: "cancelled", code: "cancelled" });
  await waitFor(() => expect(shown().slice(-3)).toEqual(["Answers in the form: 1 | 9:38 AM", "Stopped", "Press Submit"]));
  expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Stop this application" })).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("once the candidate may have sent the form, the hint of Stop no longer says that it stays unsent", async () => {
  const { core } = await launch({ ...page, is_taken: true });
  const stop = await screen.findByRole("button", { name: "Stop this application" });
  expect(hintOf(stop)).toBe("Close the form and leave it unsent");
  says(core, [step("opened"), step("page", "waiting", { page: 1, fields: [email] }), step("taken", "waiting")], { may_be_out: true });
  await pagesChange(core, { ...page, is_taken: true });
  await waitFor(() => expect(hintOf(stop)).toBe("Close the form. It may have gone out."));
});

test("after the press on Submit nothing stops or takes the form any more", async () => {
  const { core } = await launch(page);
  core.live.send(7, "the form");
  await screen.findByRole("button", { name: "Take control" });
  says(core, [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("pressed", "now")]);
  await runGoes("sending");
  await waitFor(() => expect(shown().at(-1)).toBe("Pressed Submit | Now | The app checks if the form went out."));
  expect(screen.queryByRole("button", { name: "Stop this application" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Take control" })).toBeNull();
});

test("a sent application keeps its steps and the last picture of its form", async () => {
  const { core, window } = await launch(page);
  const made = application(id, "Tideline");
  const receipt = mail({ id: "m-1", kind: "confirmation", sender: "no-reply@tideline.example", sender_name: "", subject: "We got it", received_at: at(9, 44), moved_to: null, beside: [] });
  core.answers.set("applications.get", { ...made, card: { ...made.card, origin: "discovered", is_settled: true, settled_at: at(9, 55) }, mails: [receipt, { ...receipt, id: "m-2", kind: "unknown" }, { ...receipt, id: "m-3", kind: "interview", subject: "Can we talk?", received_at: at(9, 46) }, { ...receipt, id: "m-4", kind: "assessment", subject: "Your test", due_on: "2027-01-09", received_at: at(9, 47) }], history: [
    { kind: "stage_change", from_stage: "queued", to_stage: "applied", made_by: "app", at: at(9, 42), mail: null, form: null, reply: null, answer: null },
    { kind: "stage_change", from_stage: "applied", to_stage: "interviewing", made_by: "user", at: at(9, 50), mail: { sender: receipt.sender, sender_name: "", subject: "Can we talk?", received_at: at(9, 46) }, form: null, reply: null, answer: null },
    { kind: "resume_written", from_stage: null, to_stage: null, made_by: "app", at: at(9, 30), mail: null, form: null, reply: null, answer: null },
  ] });
  core.answers.set("apply.picture", { picture: { png: btoa("the form as the app left it"), at: at(9, 42) } });
  await runEnds(core, [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("page", "done", { page: 2, fields: [field("Notice period", "filled", "60 days"), field("Fax", "empty")] }), step("pressed", "done", { at: at(9, 41) })], run);
  await waitFor(() => expect(shown()).toEqual(["Wrote your resume for this job | 9:30 AM", "Opened the form | 9:38 AM", "Answers in the form: 2 | 9:38 AM", "Pressed Submit | 9:41 AM", "Found the receipt | 9:44 AM", "Interview | 9:46 AM | Can we talk?", "Coding test or task | 9:47 AM | Your test · Due Jan 9, 2027", "Settled | 9:55 AM"]));
  const picture = await screen.findByRole("img", { name: "Picture of the page, 9:42 AM" });
  await pagesChange(core);
  await waitFor(() => expect(sent(core, "apply.steps").length).toBeGreaterThan(2));
  expect(sent(core, "apply.picture")).toHaveLength(1);
  expect(picture.tagName, "the window's policy blocks an image from a data address").toBe("CANVAS");
  expect(window.drawn.at(-1)).toBe("the form as the app left it");
  expect(screen.queryByText("Live")).toBeNull();
  expect(await violations()).toEqual([]);
});

/** The run ended, and its application now stands at `form`. */
async function leaves({ core }: Awaited<ReturnType<typeof launch>>, form: FormState, code: FormRun["code"], steps: readonly RunStep[], more: Partial<FormRun> = {}): Promise<void> {
  const made = application(id, "Tideline", "queued");
  const needs_user = form !== "stopped" && form !== "tested";
  core.answers.set("applications.get", { ...made, history: [], card: { ...made.card, origin: "discovered", is_sent: false, resume: "ready", form, needs_user, open_questions: form === "questions" ? 2 : 0 } });
  await runEnds(core, steps, { ...run, status: "failed", code, ...more });
}

test("a run that stops to ask shows what it decided, and says of no answer that it is in the form", async () => {
  const view = await launch(page);
  const fields = [field("Email", "planned", "asha@example.com"), field("Fax", "empty"), field("Notice period", "planned")].map((one) => ({ ...one, source: one.label === "Notice period" ? null : "applicant" }) as const);
  await leaves(view, "questions", "needs_answer", [step("opened"), step("page", "waiting", { page: 1, fields })], { status: "waiting_for_user" });
  await waitFor(() => expect(shown()).toEqual(["Opened the form | 9:38 AM", "Answers ready: 1 | 9:38 AM", "Only you know these: 2", "Press Submit"]));
  await view.user.click(screen.getByRole("button", { name: "See them" }));
  expect(screen.getAllByRole("term").map((one) => one.textContent)).toEqual(["Email"]);
  expect(await violations()).toEqual([]);
});

test.each([
  ["a stop on a page", "stopped", "cancelled", [step("opened"), step("page", "stopped", { page: 1, fields: [email] })], ["Opened the form | 9:38 AM", "Answers in the form: 1 | 9:38 AM", "Stopped", "Press Submit"], "Stopped"],
  ["a page that could not go on with no answer in it", "not_sent", "form_stuck", [step("opened"), step("page", "failed", { page: 1, fields: [field("Email", "failed", "asha@example.com")] })], ["Opened the form | 9:38 AM", "Page 1 | 9:38 AM", expect.stringMatching(/^Not sent \| /), "Press Submit"], "Not sent"],
  ["a form that never opened", "not_sent", "form_not_found", [step("opening", "failed")], ["Open the form | 9:38 AM", expect.stringMatching(/^Not sent \| /), "Press Submit"], "Not sent"],
  ["a press that the form refused", "not_sent", "submit_refused", [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("pressed", "failed")], ["Opened the form | 9:38 AM", "Answers in the form: 1 | 9:38 AM", "Pressed Submit | 9:38 AM", expect.stringMatching(/^Not sent \| /), "Press Submit"], "Not sent"],
] as const)("%s is no step that is done, and nothing says that it goes on", async (_what, form, code, steps, says, mark) => {
  const view = await launch(page);
  await leaves(view, form, code, steps);
  await waitFor(() => expect(shown()).toEqual(says));
  expect(within(screen.getByRole("list")).getByRole("img", { name: mark })).toBeTruthy();
  expect(screen.queryByText("Now")).toBeNull();
  expect(await violations()).toEqual([]);
});

test("a test run that filled the form marks no step as failed", async () => {
  const view = await launch(page);
  await leaves(view, "tested", "stopped_before_submit", [step("opened"), step("page", "done", { page: 1, fields: [email] })]);
  await waitFor(() => expect(shown().slice(0, 2)).toEqual(["Opened the form | 9:38 AM", "Answers in the form: 1 | 9:38 AM"]));
  expect(within(screen.getByRole("list")).queryByRole("img")).toBeNull();
});

test("the app is at page 1 as soon as the form is open", async () => {
  const { core } = await launch(page);
  says(core, [step("opened"), step("page", "now", { page: 1 }), step("next_page_or_submit", "planned")]);
  await pagesChange(core);
  await waitFor(() => expect(shown()).toEqual(["Opened the form | 9:38 AM", "Page 1 | Now | The app fills the form.", "Press Submit"]));
});

test.each([
  ["a CAPTCHA after the press", "captcha", [step("pressed"), step("puzzle", "waiting")], false],
  ["the read of the page after the press", null, [step("pressed", "now")], false],
  ["a code that the form wants before it goes out", "code", [step("pressed"), step("code_asked", "waiting"), step("submit", "planned")], true],
  ["a form that refused the press", "filling", [step("pressed"), step("refused"), step("page", "now", { page: 1 }), step("submit", "planned")], true],
  ["a press of the candidate on the form that refused the app", "yours", [step("pressed"), step("refused"), step("page", "done", { page: 1 }), step("taken"), step("handed_back", "waiting")], true],
] as const)("a run can stop until the press of the app may have sent the form: %s", async (_what, now, steps, canStop) => {
  const { core } = await launchAt(now, page);
  says(core, [step("opened"), ...steps]);
  await pagesChange(core, page);
  await waitFor(() => expect(shown().some((says) => says.startsWith("Pressed Submit"))).toBe(true));
  expect(screen.queryByRole("button", { name: "Stop this application" }) !== null).toBe(canStop);
});

test("a run that ended opens no form again while the app still reads how it ended", async () => {
  const { core } = await launchAt("code", page);
  says(core, [step("opened"), step("pressed"), step("code_asked"), step("code_typed"), step("pressed")], { ended_at: at(9, 42) });
  await pagesChange(core);
  await waitFor(() => expect(screen.queryByText("Live")).toBeNull());
  await waitFor(() => expect(shown()).toEqual(["Opened the form | 9:38 AM", "Pressed Submit | 9:38 AM", "It wants an email code | 9:38 AM", "Pressed Submit | 9:38 AM"]));
  expect(screen.queryByRole("button", { name: "Stop this application" })).toBeNull();
  says(core, [step("opened"), step("page", "failed", { page: 1, fields: [email] })], { ended_at: at(9, 42) });
  await pagesChange(core);
  await waitFor(() => expect(shown()).toEqual(["Opened the form | 9:38 AM", "Answers in the form: 1 | 9:38 AM"]));
  expect(screen.queryByRole("button", { name: "Stop this application" })).toBeNull();
});

test("a form that the end of the app cut off says so", async () => {
  const view = await launch(page);
  await leaves(view, "not_sent", null, [step("opened"), step("page", "failed", { page: 1, fields: [email] })], { status: "interrupted" });
  await waitFor(() => expect(shown()).toContain("Not sent | The app closed before it pressed submit."));
});

test("an application that went out before the app kept steps says when", async () => {
  const view = await launch(page);
  await leaves(view, "unconfirmed", "submit_unconfirmed", [], { status: "unconfirmed", submitted_at: at(9, 40) });
  await waitFor(() => expect(shown()[0]).toBe("Pressed Submit | 9:40 AM"));
});

test("the picture of the row before never comes in the next row", async () => {
  const { core, user } = await launch();
  core.answers.set("apply.picture", { picture: { png: btoa("the form of Tideline"), at: at(9, 42) } });
  const late = holdsBack(core, "apply.picture");
  await runEnds(core, [step("opened"), step("pressed")], run);
  await waitFor(() => expect(sent(core, "apply.picture")).toEqual([{ id }]));
  await user.click(screen.getByRole("button", { name: /^Nexwave:/ }));
  await screen.findByRole("heading", { name: "Data Engineer" });
  const next = holdsBack(core, "apply.picture");
  late();
  await waitFor(() => expect(sent(core, "apply.picture").at(-1)).toEqual({ id: "Data Engineer" }));
  expect(screen.queryByRole("img", { name: /^Picture of the page/ })).toBeNull();
  next();
  expect(await screen.findByRole("img", { name: /^Picture of the page/ })).toBeTruthy();
});

test("a CAPTCHA that ended the run is 1 step", async () => {
  const view = await launch(page);
  await leaves(view, "captcha", "captcha_shown", [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("puzzle", "failed")]);
  await waitFor(() => expect(shown()).toEqual(["Opened the form | 9:38 AM", "Answers in the form: 1 | 9:38 AM", expect.stringMatching(/^Stopped at a CAPTCHA \| /), "Press Submit"]));
});

test("an application whose form nothing opened shows its resume, and the next step says what goes out before it sends", async () => {
  const { core, user } = await launch();
  core.answers.set("documents.get", { application_id: id, writing: null, failed: null, refused: null, document: written });
  core.answers.set("apply.get", formOf(id));
  says(core, []);
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "succeeded", progress: null, progress_note: null, error_code: null });
  expect(await screen.findByRole("heading", { name: "Asha Verma" })).toBeTruthy();
  await waitFor(() => expect(shown().slice(-2)).toEqual(["Open the form", "Press Submit"]));
  await user.click(screen.getByRole("button", { name: "Review and send" }));
  const review = within(screen.getByRole("region", { name: "Send this application?" }));
  expect([screen.queryByRole("dialog"), sent(core, "apply.start")]).toEqual([null, []]);
  await user.click(review.getByRole("button", { name: "Send to Tideline" }));
  await waitFor(() => expect(sent(core, "apply.start")).toEqual([{ id }]));
});

test.each(["filling", "captcha", "sending"])("a form that just closed at the step %s does not look like one that opens, while the app writes down how the run ended", async (step) => {
  const { core } = await launch(page);
  await runGoes(step);
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
  await pagesChange(core);
  await waitFor(() => expect(screen.queryByRole("region", { name: "The page the app is working on" })).toBeNull());
  expect(screen.getByRole("region", { name: "Nothing to show." }).getAttribute("aria-busy")).toBe("false");
});

test("the steps that the core does not give say why, and Try again brings them", async () => {
  const { core, user } = await launch(page);
  core.refusals.set("apply.steps", { code: "store_busy", detail: "" });
  await pagesChange(core, page);
  const failure = within(await screen.findByRole("alert"));
  expect(failure.getByText("The state of the form did not open")).toBeTruthy();
  core.refusals.clear();
  await user.click(failure.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("the header settles the application, brings it back, and holds the way to its card and off the board", async () => {
  const { core, user } = await launch();
  await user.click(screen.getByRole("button", { name: "Mark as settled" }));
  await user.click(await screen.findByRole("button", { name: "Move back to Working" }));
  await waitFor(() => expect(sent(core, "applications.set_settled")).toEqual([{ id, is_settled: true }, { id, is_settled: false }]));
  const header = within(screen.getByRole("banner"));
  await user.click(header.getByRole("button", { name: "More" }));
  const menu = within(screen.getByRole("dialog", { name: "More" }));
  expect(menu.getAllByRole("button").map(({ textContent }) => textContent)).toEqual(["Open the application", "Remove"]);
  await user.click(menu.getByRole("button", { name: "Remove" }));
  expect(await screen.findByRole("heading", { name: "Applications" })).toBeTruthy();
  expect(sent(core, "applications.remove")).toEqual([{ id }]);
});

test("the way out of Settled names the group that the row comes back to", async () => {
  const view = await launch(page);
  await leaves(view, "captcha", "captcha_shown", [step("opened"), step("puzzle", "failed")]);
  const made = application(id, "Tideline", "queued");
  view.core.answers.set("applications.get", { ...made, card: { ...made.card, origin: "discovered", is_sent: false, form: "captcha", needs_user: true, is_settled: true, settled_at: Date.UTC(2026, 11, 25, 12) } });
  await runGoes(null);
  await waitFor(() => expect(shown().slice(-3)).toEqual([expect.stringMatching(/^Stopped at a CAPTCHA \| /), "Press Submit", "Settled | Dec 25"]));
  expect(await screen.findByRole("button", { name: "Move back to Needs you" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Move back to Working" })).toBeNull();
});

test("the frame of the live page ends where the page ends, and it fills its room until the first picture", async () => {
  const { core } = await launch(page);
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  const before = pageNow();
  core.live.send(7, "the form");
  await screen.findByRole("button", { name: "Take control" });
  const after = pageNow();
  const frames = await laidOut(new Map([["empty", { width: 1280, height: 800, html: before }], ["1280", { width: 1280, height: 800, html: after }], ["1024", { width: 1024, height: 680, html: after }], ["flat", { width: 1500, height: 480, html: after }]]), (page) => {
    const box = (one: Element | null | undefined) => {
      const { x, y, width, height } = (one as Element).getBoundingClientRect();
      return { x, y, width, height };
    };
    const canvas = page.querySelector("main canvas");
    return { canvas: box(canvas), frame: box(canvas?.parentElement), room: box(canvas?.parentElement?.parentElement) };
  });
  const { frame: whole, room: all } = frames.get("empty") ?? {};
  expect(whole).toEqual(all);
  for (const name of ["1280", "1024", "flat"]) {
    const { canvas, frame, room } = frames.get(name) as { canvas: DOMRect; frame: DOMRect; room: DOMRect };
    for (const side of ["x", "y", "width", "height"] as const) expect(frame[side]).toBeCloseTo(canvas[side], 1);
    expect(frame.width / frame.height).toBeCloseTo(756 / 469, 1);
    expect(frame.y).toBe(room.y);
    expect(name === "flat" ? frame.height : frame.width).toBeCloseTo(name === "flat" ? room.height : room.width, 0);
    expect(frame.x - room.x).toBeCloseTo((room.width - frame.width) / 2, 0);
  }
});

test("in Arabic a Latin title and the company start beside the avatar", async () => {
  await launch(page);
  document.documentElement.dir = "rtl";
  const starts = await laidOut(new Map([["ar", { width: 1280, height: 800, html: pageNow() }]]), (page) => {
    const avatar = page.querySelector("main header .avatar") as Element;
    return [...page.querySelectorAll("main header bdi")].map((one) => avatar.getBoundingClientRect().x - one.getBoundingClientRect().x - one.getBoundingClientRect().width);
  });
  document.documentElement.dir = "ltr";
  expect(starts.get("ar")).toHaveLength(2);
  for (const gap of starts.get("ar") ?? []) expect(gap).toBe(12);
});

test("Close leads to the board with no window over it", async () => {
  const { user } = await launch(page);
  await user.click(within(screen.getByRole("banner")).getByRole("button", { name: "Close" }));
  expect(await screen.findByRole("heading", { name: "Applications" })).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a row that was open does not stand over Applications after another screen", async () => {
  const { user } = await launch(page);
  const nav = within(screen.getByRole("navigation"));
  await user.click(nav.getByRole("button", { name: "Discover" }));
  await user.click(nav.getByRole("button", { name: "Applications" }));
  expect(await screen.findByRole("heading", { name: "Applications" })).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a form that shows a CAPTCHA asks the candidate to solve it, and goes on after they hand it back", async () => {
  const { core, user } = await launch(page);
  core.live.send(7, "the form");
  await screen.findByRole("button", { name: "Take control" });
  says(core, [step("opened"), step("page", "waiting", { page: 1, fields: [email] }), step("puzzle", "waiting"), step("submit", "planned")]);
  await runGoes("captcha");
  await runWants(core, "captcha");
  await waitFor(() => expect(shown()).toContain("Stopped at a CAPTCHA | 9:38 AM | The app could not pass this one.\nSolve it here and hand back. Nothing has been sent."));
  expect(current()).toEqual(["Stopped at a CAPTCHA"]);
  await waitFor(() => expect(within(theFrame()).queryByText("Live")).toBeNull());
  expect(theFrame().querySelector(".at-page")).toBeNull();
  expect(await violations()).toEqual([]);
  const steps = within(screen.getByRole("list"));
  says(core, [step("opened"), step("page", "waiting", { page: 1, fields: [email] }), step("puzzle"), step("taken", "waiting"), step("submit", "planned")]);
  await user.click(steps.getByRole("button", { name: "Take control" }));
  await pagesChange(core, { ...page, is_taken: true });
  expect(await screen.findByText("Paused while you have control")).toBeTruthy();
  expect(steps.queryByRole("button", { name: "Take control" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Hand back" }));
  await waitFor(() => expect(sent(core, "browser.hand_back")).toEqual([{ page: 7 }]));
});

test("a CAPTCHA after the press on Submit never says that nothing was sent", async () => {
  const { core } = await launch(page);
  says(core, [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("pressed"), step("puzzle", "waiting")], { may_be_out: true });
  await runGoes("captcha");
  await waitFor(() => expect(shown().at(-1)).toBe("Stopped at a CAPTCHA | 9:38 AM | The app can't tell if the application went out."));
  expect(screen.queryByText(/Nothing has been sent/)).toBeNull();
});

test("a form that the candidate may have sent leaves the press on Submit to them, also while they have the page", async () => {
  const { core, user } = await launchAt("yours", page);
  core.live.send(7, "the form with an error");
  says(core, [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("taken"), step("handed_back", "waiting")]);
  await runGoes("yours");
  await runWants(core, "submit");
  const asks = "Press Submit yourself | The form may have gone out. Press Submit if it has not.";
  await waitFor(() => expect(shown()).toEqual([expect.stringMatching(/^Opened the form/), expect.stringMatching(/^Page 1/), asks]));
  await waitFor(() => expect(within(theFrame()).queryByText("Live")).toBeNull());
  expect(theFrame().querySelector(".at-page")).toBeNull();
  const steps = within(screen.getByRole("list"));
  says(core, [step("opened"), step("page", "waiting", { page: 1, fields: [email] }), step("taken", "waiting")], { may_be_out: true });
  await user.click(await steps.findByRole("button", { name: "Take control" }));
  const back = await within(theFrame()).findByRole("button", { name: "Hand back" });
  expect(steps.queryByRole("button", { name: "Take control" })).toBeNull();
  expect(steps.queryByRole("button", { name: "It was not sent" })).toBeNull();
  await pagesChange(core, { ...page, is_taken: true });
  await waitFor(() => expect(steps.getByRole("button", { name: "See them" })).toBeTruthy());
  expect(shown().at(-1)).toBe(asks);
  expect(current()).toEqual(["Press Submit yourself"]);
  expect(await violations()).toEqual([]);
  await user.click(back);
  await waitFor(() => expect(sent(core, "browser.hand_back")).toEqual([{ page: 7 }]));
  says(core, [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("taken"), step("handed_back", "now")]);
  await runGoes("sending");
  await runWants(core, null);
  await pagesChange(core, page);
  await waitFor(() => expect(shown().at(-1)).toBe("Page 1 | Now | The app checks if the form went out."));
  expect(current()).toEqual(["Page 1"]);
  expect(await within(theFrame()).findByText("Live")).toBeTruthy();
  await runGoes("filling");
  await waitFor(() => expect(shown().at(-1)).toBe("Page 1 | Now | The app fills the form."));
});

test("a form that the candidate sent by hand says that it went out", async () => {
  const { core } = await launch(page);
  await runEnds(core, [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("taken"), step("handed_back"), step("sent", "done", { at: at(9, 41) })], run);
  await waitFor(() => expect(shown()).toContain("The form went out | 9:41 AM"));
});

test("the candidate who says that the form was not sent gives its press back to the app", async () => {
  const { core, user } = await launchAt("yours", page);
  core.answers.set("apply.get", formOf(id, { going, runs: [{ ...run, status: "filling" }] }));
  await runGoes("yours");
  const unsent = await screen.findByRole("button", { name: "It was not sent" });
  expect(unsent.title).toBe("The app then presses Submit");
  await user.click(unsent);
  await waitFor(() => expect(sent(core, "apply.settle")).toEqual([{ run_id: run.id, sent: false }]));
});

test("a page that waits for the AI provider says so, and a page that runs does not offer its answers yet", async () => {
  const { core } = await launch(page);
  core.answers.set("apply.get", formOf(id, { going: { ...going, waits_for: { reason: "rate_limited", provider: "openrouter", model: null, detail: "429", until: null, needs_user: false, waiting: 1 } } }));
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "waiting", progress: null, progress_note: null, error_code: null });
  await waitFor(() => expect(shown()[1]).toMatch(/^Page 1 \| Now \| The AI provider got too many requests at once\./));
  expect(screen.queryByRole("button", { name: "See them" })).toBeNull();
});

test("an application with no resume asks for it before the form, and says nothing of the run before", async () => {
  const { core } = await launch();
  const made = application(id, "Tideline", "queued");
  core.answers.set("applications.get", { ...made, history: [], card: { ...made.card, origin: "discovered", is_sent: false, needs_user: true, resume: "not_written", form: "not_sent" } });
  core.answers.set("apply.get", formOf(id, { runs: [{ ...run, status: "failed", code: "form_not_found" }] }));
  says(core, []);
  await runGoes(null);
  await waitFor(() => expect(shown()).toEqual(["No resume", "Open the form", "Press Submit"]));
  expect(screen.getByRole("button", { name: "Write it" })).toBeTruthy();
});

test("a resume that waits for the AI provider says why under its step", async () => {
  const { core } = await launchAt(null);
  const made = application(id, "Tideline", "queued");
  const waits_for = { reason: "credits_out", provider: "openrouter", model: null, detail: "", until: null, needs_user: true, waiting: 1 } as const;
  core.answers.set("applications.get", { ...made, history: [], card: { ...made.card, origin: "discovered", is_sent: false, resume: "writing", waits_for, needs_user: true } });
  core.answers.set("apply.get", formOf(id));
  says(core, []);
  await runGoes(null);
  await waitFor(() => expect(shown()).toEqual([expect.stringMatching(/^Writing the resume \| Your credits at the AI provider ran out/), "Open the form", "Press Submit"]));
});

test("an application off the board has no form to open", async () => {
  const { core } = await launch();
  const made = application(id, "Tideline", "queued");
  core.answers.set("applications.get", { ...made, card: { ...made.card, origin: "discovered", is_sent: false, is_archived: true, resume: "ready" } });
  core.answers.set("apply.get", formOf(id));
  says(core, []);
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "succeeded", progress: null, progress_note: null, error_code: null });
  await waitFor(() => expect(shown()).toEqual(["You logged this application | Nov 30"]));
});

test("a page that closes in the candidate's hands is not handed back", async () => {
  const app = await launch(page);
  await takesControl(app);
  await runEnds(app.core, [step("opened")], { ...run, status: "cancelled", code: "cancelled" });
  await waitFor(() => expect(screen.queryByText("You are typing")).toBeNull());
  expect(sent(app.core, "browser.hand_back")).toEqual([]);
  expect(app.core.reported).toEqual([]);
});

test("while the form waits for a mailed code, its step takes the code, except while the candidate has the page", async () => {
  const app = await launch(page);
  const { core, user } = app;
  const asks = { name: "Type the code from Tideline" };
  const waits = [step("opened"), step("page", "done", { page: 1, fields: [email] }), step("pressed"), step("code_asked", "waiting")];
  core.answers.set("apply.get", formOf(id, { going, code: codeOf() }));
  says(core, waits);
  await runGoes("code");
  expect(await screen.findByRole("textbox", asks)).toBeTruthy();
  expect(await violations()).toEqual([]);
  await takesControl(app);
  expect(screen.queryByRole("textbox", asks)).toBeNull();
  await user.click(screen.getByRole("button", { name: "Hand back" }));
  await user.type(await screen.findByRole("textbox", asks), "hQ7rTz2M");
  core.answers.set("apply.get", formOf(id, { going }));
  await user.click(screen.getByRole("button", { name: "Send the code" }));
  expect(sent(core, "apply.code")).toEqual([{ id, code: "hQ7rTz2M" }]);
  await waitFor(() => expect(screen.queryByRole("textbox", asks)).toBeNull());
  expect(core.live.shown()?.page).toBe(7);
});
