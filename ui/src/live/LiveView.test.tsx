/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { Input } from "../api/client";
import { eventChannel, type FormRun, type Hand, type LivePage } from "../api/types";
import { violations } from "../tests/axe";
import { codeOf, formOf, runOf } from "../tests/fake-applying";
import { fakeScreen } from "../tests/fake-live";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { application } from "../tests/tracker";

const id = "Backend Engineer";
const going = { operation_id: "op-1", state: "running", waits_for: null } as const;
const page: LivePage = { id: 7, application_id: id, url: "https://boards.tideline.example/jobs/7", frames_a_second: 28, answers: { filled: 19, left: 2 }, is_taken: false };
const run: FormRun = { id: "run-1", status: "submitted", code: null, detail: "", final_url: "", evidence_from: "page", evidence: "Thank you.", folder: "/data/run-1", screenshots: 0, started_at: 1, submitted_at: 2 };

async function launch(...pages: LivePage[]) {
  return launchAt(null, ...pages);
}

/** Opens the live view of a run that stands at `step` already. */
async function launchAt(step: string | null, ...pages: LivePage[]) {
  const made = application(id, "Tideline", "queued");
  const core = fakeCore({ applications: [{ ...made, card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false } }] });
  core.answers.set("apply.get", formOf(id, { going }));
  core.answers.set("operations.get", runOf("op-1", step));
  core.live.hold(...pages);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  const window = fakeScreen({ width: 676, height: 540 });
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  await user.click(await screen.findByRole("button", { name: /Backend Engineer/ }));
  await user.click(await screen.findByRole("button", { name: "Open live view" }));
  await screen.findByRole("heading", { name: "Backend Engineer, Tideline" });
  return { core, user, window };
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

async function runEnds(core: FakeCore, ...runs: FormRun[]): Promise<void> {
  core.answers.set("apply.get", formOf(id, { runs }));
  await pagesChange(core);
  await runGoes(null);
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

/** Gives the window a picture of the page, and the candidate the page. */
async function takesControl({ core, user }: Awaited<ReturnType<typeof launch>>): Promise<HTMLElement> {
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.send(7, "the form");
  const take = await screen.findByRole("button", { name: "Take control" });
  expect(take.title).toBe("Type into the page yourself. Autopilot waits.");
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
  expect(within(screen.getByRole("navigation")).queryByRole("button", { current: "page" })).toBeNull();
  expect(await violations()).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Discover" }));
  await waitFor(() => expect(core.live.shown()).toBeUndefined());
  expect(core.reported).toEqual([]);
});

test("over the live view, Casey sees the application whose form it shows", async () => {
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

test("the bar names the address and the pictures of the last second, and the strip counts the answers", async () => {
  const { core } = await launch({ ...page, answers: null, frames_a_second: 0 });
  expect(await screen.findByText("https://boards.tideline.example/jobs/7")).toBeTruthy();
  expect(screen.getByText("Live, 0 frames a second")).toBeTruthy();
  core.live.send(7, "the empty form");
  await waitFor(() => expect(theFrame().getAttribute("aria-busy")).toBe("false"));
  expect(screen.getByText("Opening the page")).toBeTruthy();
  expect(screen.getByText("Opening the form.")).toBeTruthy();

  await pagesChange(core, page);
  expect(await screen.findByText("Watching")).toBeTruthy();
  expect(screen.getByText("Live, 28 frames a second")).toBeTruthy();
  expect(screen.getByText("Autopilot is typing.").parentElement?.textContent).toBe("Autopilot is typing. 19 answers in, 2 to go on this page.");
  expect(await violations()).toEqual([]);

  await pagesChange(core, { ...page, url: "http://boards.tideline.example/next", frames_a_second: 1, answers: { filled: 1, left: 1200 } });
  expect((await screen.findByText("http://boards.tideline.example/next")).parentElement?.querySelector("svg")).toBeNull();
  expect(screen.getByText("Live, 1 frame a second")).toBeTruthy();
  expect(screen.getByText(/1 answer in, 1,200 to go on this page\./)).toBeTruthy();
});

test("a view with no page yet names the posting it opens", async () => {
  await launch();
  const address = await screen.findByText("https://tideline.example/jobs/7");
  expect(address.parentElement?.querySelector("svg")).toBeTruthy();
  expect(screen.getByText("Opening the page")).toBeTruthy();
});

test("an application that waits behind another form says so, and nothing says that it opens", async () => {
  const { core, user } = await launch({ ...page, application_id: "another" });
  const change = { type: "operation.changed", id: "op-1", kind: "apply", progress: null, progress_note: null, error_code: null };
  core.answers.set("apply.get", formOf(id, { going: { ...going, state: "queued" } }));
  await emit(eventChannel, { ...change, state: "queued" });
  expect(await screen.findByText("Queued")).toBeTruthy();
  expect(screen.getByText("Queued for autopilot.").parentElement?.textContent).toBe("Queued for autopilot. Autopilot fills 1 form at a time.");
  expect(screen.getByRole("heading", { name: "Backend Engineer, Tideline" })).toBeTruthy();
  expect(screen.queryByText(/Opening/)).toBeNull();
  expect(screen.queryByText(/frames a second/)).toBeNull();
  expect(theFrame().getAttribute("aria-busy")).toBe("false");
  expect(within(theFrame()).getByRole("button", { name: "Open the queue" })).toBeTruthy();
  expect(await violations()).toEqual([]);

  core.answers.set("apply.get", formOf(id, { going }));
  await emit(eventChannel, { ...change, state: "running" });
  expect(await screen.findByText("Opening the page")).toBeTruthy();
  expect(screen.queryByText("Queued")).toBeNull();
  expect(theFrame().getAttribute("aria-busy")).toBe("true");

  await runGoes("filling");
  expect(await screen.findByText("Nothing to show.")).toBeTruthy();
  core.answers.set("apply.get", formOf(id, { going: { ...going, state: "queued" } }));
  await emit(eventChannel, { ...change, state: "queued" });
  expect(await screen.findByText("Queued for autopilot.")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Stop this application" }));
  await waitFor(() => expect(sent(core, "operations.cancel")).toEqual([{ id: "op-1" }]));
});

test("Stop this application cancels the run, and the view then says that nothing went out", async () => {
  const { core, user } = await launch(page);
  core.refusals.set("operations.cancel", { code: "store_busy", detail: "" });
  const stop = screen.getByRole("button", { name: "Stop this application" });
  expect(stop.title).toBe("Close the form and leave it unsent");
  await user.click(stop);
  const failure = within(await screen.findByRole("alert"));
  expect(failure.getByText("The app did not stop")).toBeTruthy();
  expect(screen.getByText("Opening the page")).toBeTruthy();
  core.refusals.clear();
  await user.click(failure.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(sent(core, "operations.cancel")).toEqual([{ id: "op-1" }, { id: "op-1" }]));
  await runEnds(core, { ...run, status: "cancelled", code: "cancelled" });
  expect(await screen.findByText("Not sent. You stopped it.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Stop this application" })).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("after the submit click the view promises no unsent form", async () => {
  await launch(page);
  await runGoes("filling");
  expect(screen.getByRole("button", { name: "Stop this application" })).toBeTruthy();
  await runGoes("sending");
  expect(await screen.findByText("The app checks if the form went out.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Stop this application" })).toBeNull();
});

test("when the run ends, the view says how, and leads back to the application", async () => {
  const { core, user } = await launch(page);
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
  await runEnds(core, run);
  expect(await screen.findByText("Sent. The employer has it.")).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Live application" })).toBeTruthy();
  expect(screen.getByText("Nothing is being filled right now.")).toBeTruthy();
  expect(within(theFrame()).getByText("No form is open.")).toBeTruthy();
  expect(theFrame().querySelector("svg")?.getAttribute("viewBox")).toBe("0 4 158 138");
  expect(screen.queryByText("Watching")).toBeNull();
  expect(screen.queryByText(/frames a second/)).toBeNull();
  expect(theFrame().getAttribute("aria-busy")).toBe("false");
  expect(core.live.shown()).toBeUndefined();
  expect(await violations()).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Open the application" }));
  expect(await screen.findByRole("dialog", { name: "Application" })).toBeTruthy();
});

test.each(["filling", "captcha", "sending", "yours"])("a form that just closed at the step %s does not look like one that opens, while the app writes down how the run ended", async (step) => {
  const { core } = await launchAt(step, page);
  await runGoes(step);
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
  await pagesChange(core);
  expect(await screen.findByText("No form is open.")).toBeTruthy();
  expect(screen.getByText("Nothing to show.")).toBeTruthy();
  expect(screen.queryByText("Opening the page")).toBeNull();
  expect(screen.queryByRole("button", { name: "Stop this application" })).toBeNull();
});

test("a run that stopped before it opened a form leaves nothing to show, and the queue is 1 click away", async () => {
  const { core, user } = await launch();
  await runEnds(core);
  expect(await screen.findByText("Nothing to show.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Open the application" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Open the queue" }));
  expect(await screen.findByRole("button", { name: /Backend Engineer/ })).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("while another form is open, the view of an ended run does not say that none is", async () => {
  const { core } = await launch(page);
  core.answers.set("apply.get", formOf(id, { runs: [{ ...run, status: "failed", code: "form_stuck" }] }));
  await pagesChange(core, { ...page, id: 8, application_id: "another" });
  await runGoes(null);
  expect(await screen.findByText("Not sent. The app could not fill the form.")).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Backend Engineer, Tideline" })).toBeTruthy();
  expect(screen.queryByText("No form is open.")).toBeNull();
  expect(screen.queryByText("Nothing is being filled right now.")).toBeNull();
});

test("the view of a test run that filled the form does not say that the app could not fill it", async () => {
  const { core } = await launch(page);
  await runEnds(core, { ...run, status: "failed", code: "stopped_before_submit" });
  expect(await screen.findByText("The test run ended before Submit.")).toBeTruthy();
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

test("while the form waits for a mailed code, the view says so and takes the code under the page", async () => {
  const { core, user } = await launch(page);
  expect(screen.queryByText("Waiting for a code")).toBeNull();
  core.answers.set("apply.get", formOf(id, { going, code: codeOf() }));
  await runGoes("code");
  expect(await screen.findByText("Waiting for a code")).toBeTruthy();
  expect(await violations()).toEqual([]);
  await user.type(screen.getByRole("textbox", { name: "Type the code from Tideline" }), "hQ7rTz2M");
  core.answers.set("apply.get", formOf(id, { going }));
  await user.click(screen.getByRole("button", { name: "Send the code" }));
  expect(sent(core, "apply.code")).toEqual([{ id, code: "hQ7rTz2M" }]);
  await waitFor(() => expect(screen.queryByText("Waiting for a code")).toBeNull());
  expect(core.live.shown()?.page).toBe(7);
});

test("a candidate with no mailbox gets from the code to the Mailbox section of Settings", async () => {
  const { core, user } = await launch(page);
  core.answers.set("apply.get", formOf(id, { going, code: codeOf() }));
  await runGoes("code");
  await user.click(await screen.findByRole("button", { name: "Connect your mailbox" }));
  expect(await screen.findByRole("heading", { name: "Mailbox", level: 2 })).toBeTruthy();
});

test("the candidate can take the page while the form waits for a code, and gets the question back with the page", async () => {
  const app = await launch(page);
  const { core, user } = app;
  const waits = formOf(id, { going, code: codeOf() });
  core.answers.set("apply.get", waits);
  await runGoes("code");
  const asks = { name: "Type the code from Tideline" };
  expect(await screen.findByRole("textbox", asks)).toBeTruthy();
  await takesControl(app);
  expect(screen.getByText("You have control")).toBeTruthy();
  expect(screen.queryByText("Waiting for a code")).toBeNull();
  expect(screen.queryByRole("textbox", asks)).toBeNull();
  core.answers.set("apply.get", formOf(id, { going }));
  await runGoes("filling");
  await user.click(within(screen.getByRole("banner")).getByRole("button", { name: "Hand back" }));
  expect(await screen.findByText("Autopilot is typing.")).toBeTruthy();
  core.answers.set("apply.get", waits);
  await runGoes("code");
  expect(await screen.findByRole("textbox", asks)).toBeTruthy();
  await runEnds(core, { ...run, status: "blocked", code: "email_code_needed" });
  await waitFor(() => expect(screen.queryByRole("textbox", asks)).toBeNull());
});

test("the candidate takes the page, their mouse and keys go to it, and they hand it back", async () => {
  const app = await launch(page);
  const { core, user } = app;
  app.window.resize({ width: 956, height: 469 });
  const canvas = await takesControl(app);
  expect(sent(core, "browser.take_control")).toEqual([{ page: 7 }]);
  expect(screen.getByText("You have control")).toBeTruthy();
  expect(screen.getByText("You have control.").parentElement?.textContent).toBe("You have control. Autopilot stopped after the field it was on and kept what you type.");
  expect(screen.getByText("You are typing")).toBeTruthy();
  expect(screen.queryByText(/frames a second/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Take control" })).toBeNull();
  expect(screen.getByRole("button", { name: "Stop this application" })).toBeTruthy();
  expect(await violations()).toEqual([]);

  fireEvent.pointerDown(canvas, { button: 0, buttons: 1, clientX: 100, clientY: 0 });
  fireEvent.pointerMove(canvas, { buttons: 1, clientX: 200, clientY: 100 });
  fireEvent.pointerMove(canvas, { buttons: 1, clientX: 478, clientY: 234.5 });
  fireEvent.pointerUp(canvas, { button: 0, buttons: 0, clientX: 2000, clientY: 469 });
  fireEvent.pointerDown(canvas, { button: 2, buttons: 2 });
  fireEvent.pointerUp(canvas, { button: 2, buttons: 0 });
  fireEvent.wheel(canvas, { deltaY: 120, clientX: 478, clientY: 469 });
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

  const handBack = within(screen.getByRole("banner")).getByRole("button", { name: "Hand back" });
  expect(handBack.title).toBe("Give the page back to autopilot");
  fireEvent.click(handBack);
  fireEvent.keyDown(canvas, { key: "c", code: "KeyC", keyCode: 67 });
  expect(await screen.findByText("Autopilot is typing.")).toBeTruthy();
  expect(sent(core, "browser.hand_back")).toEqual([{ page: 7 }]);
  fireEvent.pointerMove(canvas, { clientX: 300, clientY: 100 });
  fireEvent.keyDown(canvas, { key: "b", code: "KeyB", keyCode: 66 });
  expect(screen.queryByRole("application")).toBeNull();
  app.window.resize({ width: 500, height: 400 });
  await waitFor(() => expect(core.live.shown()).toEqual({ page: 7, width: 1000, height: 800 }));
  expect(hands(core)).toHaveLength(6);
  expect(core.reported).toEqual([]);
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

test("a form that shows a CAPTCHA asks the candidate to solve it, and goes on after they hand it back", async () => {
  const app = await launch(page);
  const { core, user } = app;
  await runGoes("captcha");
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.send(7, "the puzzle");
  expect(await screen.findAllByRole("button", { name: "Take control" })).toHaveLength(2);
  expect(screen.getByText("Casey asked")).toBeTruthy();
  const strip = screen.getByText("The app could not pass this one.").closest("div");
  expect(strip?.textContent).toBe("The app could not pass this one. Solve it here and hand back. Nothing has been sent.Take control");
  expect(screen.getByText("Live, 28 frames a second")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Stop this application" })).toBeTruthy();
  expect(await violations()).toEqual([]);
  if (strip === null) throw new Error("no strip");
  await user.click(within(strip).getByRole("button", { name: "Take control" }));
  expect(await screen.findByText("You have control")).toBeTruthy();
  await user.click(within(strip).getByRole("button", { name: "Hand back" }));
  await runGoes("sending");
  expect(await screen.findByText("The app checks if the form went out.")).toBeTruthy();
  expect(screen.queryByText("Casey asked")).toBeNull();
  expect(screen.queryByRole("button", { name: "Take control" })).toBeNull();
});

test("a form that the candidate may have sent leaves the press on Submit to them", async () => {
  const { core, user } = await launchAt("yours", page);
  core.answers.set("apply.get", formOf(id, { going, runs: [{ ...run, status: "filling" }] }));
  await runGoes("yours");
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.send(7, "the form with an error");
  expect(await screen.findAllByRole("button", { name: "Take control" })).toHaveLength(2);
  expect(screen.getByText("Casey asked")).toBeTruthy();
  await screen.findByRole("button", { name: "It was not sent" });
  const strip = screen.getByText("The form may have gone out.").closest("div");
  expect(strip?.textContent).toBe("The form may have gone out. Press Submit if it has not.Take controlIt was not sent");
  expect(screen.getByRole("button", { name: "Stop this application" })).toBeTruthy();
  expect(await violations()).toEqual([]);
  if (strip === null) throw new Error("no strip");
  await user.click(within(strip).getByRole("button", { name: "Take control" }));
  expect(await screen.findByText("You have control")).toBeTruthy();
  expect(screen.queryByText("The form may have gone out.")).toBeNull();
  expect(screen.queryByRole("button", { name: "It was not sent" })).toBeNull();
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

test("a view that opens on a form at its CAPTCHA says so at once", async () => {
  await launchAt("captcha", page);
  expect(await screen.findByText("Casey asked")).toBeTruthy();
});

test("the candidate who leaves the live view hands the page back", async () => {
  const app = await launch(page);
  await takesControl(app);
  await app.user.click(screen.getByRole("button", { name: "Discover" }));
  await waitFor(() => expect(sent(app.core, "browser.hand_back")).toEqual([{ page: 7 }]));
});

test("a page that closes in the candidate's hands is not handed back", async () => {
  const app = await launch(page);
  await takesControl(app);
  await runEnds(app.core, { ...run, status: "cancelled", code: "cancelled" });
  expect(await screen.findByText("Not sent. You stopped it.")).toBeTruthy();
  expect(sent(app.core, "browser.hand_back")).toEqual([]);
  expect(app.core.reported).toEqual([]);
});

test("a test run keeps its page, and the strip says so while the picture goes on", async () => {
  const { core, user } = await launch(page);
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.send(7, "the form");
  core.refusals.set("browser.take_control", { code: "stopped_before_submit", detail: "" });
  await user.click(await screen.findByRole("button", { name: "Take control" }));
  const says = await screen.findByText("This is a test run.");
  expect(says.parentElement?.textContent).toBe("This is a test run. You can't take control, because a click of yours could send the application.");
  expect(screen.queryByRole("button", { name: "Take control" })).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
  expect(screen.queryByText(/The page did not show|Try again/)).toBeNull();
  core.live.send(7, "the next frame");
  await runGoes("filling");
  expect(screen.getByText("This is a test run.")).toBeTruthy();
  expect(core.reported).toEqual([]);
  expect(await violations()).toEqual([]);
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

test("what the candidate pastes on the page they have goes to that page, as text", async () => {
  const launched = await launch(page);
  const canvas = await takesControl(launched);
  fireEvent.paste(canvas, { clipboardData: { getData: (kind: string) => (kind === "text/plain" ? "correct Horse 9" : "") } });
  await waitFor(() => expect(hands(launched.core)).toEqual([{ type: "text", text: "correct Horse 9" }]));
});
