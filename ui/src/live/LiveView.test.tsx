/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type FormRun, type LivePage } from "../api/types";
import { violations } from "../tests/axe";
import { codeOf, formOf } from "../tests/fake-applying";
import { fakeScreen } from "../tests/fake-live";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { application } from "../tests/tracker";

const id = "Backend Engineer";
const going = { operation_id: "op-1", state: "running", waits_for: null } as const;
const page: LivePage = { id: 7, application_id: id };

async function launch(...pages: LivePage[]) {
  const made = application(id, "Tideline", "queued");
  const core = fakeCore({ applications: [{ ...made, card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false } }] });
  core.answers.set("apply.get", formOf(id, { going }));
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

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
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

test("a view that opens before the form does shows the page as soon as there is 1", async () => {
  const { core } = await launch();
  expect(theFrame().getAttribute("aria-busy")).toBe("true");
  expect(sent(core, "browser.show")).toEqual([]);
  await pagesChange(core, { ...page, id: 8, application_id: "another" }, page);
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
});

test("when the run ends, the view says how, and leads back to the application", async () => {
  const { core, user } = await launch(page);
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
  const run: FormRun = { id: "run-1", status: "submitted", code: null, detail: "", final_url: "", evidence_from: "page", evidence: "Thank you.", folder: "/data/run-1", screenshots: 0, started_at: 1, submitted_at: 2 };
  core.answers.set("apply.get", formOf(id, { refused: "already_sent", runs: [run] }));
  await pagesChange(core);
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "succeeded", progress: null, progress_note: null, error_code: null });
  expect(await within(theFrame()).findByText("Sent. The employer has it.")).toBeTruthy();
  expect(theFrame().getAttribute("aria-busy")).toBe("false");
  expect(core.live.shown()).toBeUndefined();
  expect(await violations()).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Open it" }));
  expect(await screen.findByRole("dialog", { name: "Application" })).toBeTruthy();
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
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "running", progress: 0.9, progress_note: "code", error_code: null });
  expect(await screen.findByText("Waiting for a code")).toBeTruthy();
  expect(await violations()).toEqual([]);
  await user.type(screen.getByRole("textbox", { name: "Type the code from Tideline" }), "hQ7rTz2M");
  await user.click(screen.getByRole("button", { name: "Send the code" }));
  expect(sent(core, "apply.code")).toEqual([{ id, code: "hQ7rTz2M" }]);
  await waitFor(() => expect(screen.queryByText("Waiting for a code")).toBeNull());
  expect(core.live.shown()?.page).toBe(7);
});

test("a candidate with no mailbox gets from the code to the Mailbox section of Settings", async () => {
  const { core, user } = await launch(page);
  core.answers.set("apply.get", formOf(id, { going, code: codeOf() }));
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "running", progress: 0.9, progress_note: "code", error_code: null });
  await user.click(await screen.findByRole("button", { name: "Connect your mailbox" }));
  expect(await screen.findByRole("heading", { name: "Mailbox", level: 2 })).toBeTruthy();
});
