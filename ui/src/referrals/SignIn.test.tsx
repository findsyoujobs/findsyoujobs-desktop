/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type ErrorCode, eventChannel, type LivePage, type OperationState, type PeopleAccount } from "../api/types";
import { violations } from "../tests/axe";
import { fakeScreen } from "../tests/fake-live";
import { ask, job, person } from "../tests/fake-referrals";
import { type FakeCore, fakeCore, fakeDisplay, hold, openPage } from "../tests/fakes";

const page: LivePage = { id: 4, application_id: null, board: null, url: "https://www.linkedin.com/login", frames_a_second: 2, answers: null, is_taken: true, pause: "no" };

async function launch() {
  const core = fakeCore();
  const people = ["Rhea N.", "Dev M.", "Priya K."].map((name) => person(name, { standing: "paused", asks: [ask({ id: name })] }));
  core.referrals.hold({ state: "signed_out" }, job("Data Engineer", "Lumen Health", { people }));
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  const pictures = fakeScreen({ width: 800, height: 500 });
  await openPage();
  return { core, pictures, user: userEvent.setup() };
}

async function opened() {
  const made = await launch();
  await made.user.click(await screen.findByRole("button", { name: "Sign in to LinkedIn" }));
  return { ...made, sheet: within(await screen.findByRole("dialog", { name: "Sign in to LinkedIn" })) };
}

async function shows(core: FakeCore, ...pages: LivePage[]): Promise<void> {
  core.live.hold(...pages);
  await emit(eventChannel, { type: "browser.pages_changed" });
}

async function ends(core: FakeCore, state: OperationState, error_code: ErrorCode | null, account: Partial<PeopleAccount> = {}): Promise<void> {
  core.referrals.change({ signing_in: null, ...account });
  await shows(core);
  await emit(eventChannel, { type: "operation.changed", id: core.referrals.signIn(), kind: "people_sign_in", state, progress: null, progress_note: null, error_code });
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

test("the candidate signs in on the site's own page inside the app, and the sheet says when they are in", async () => {
  const { core, pictures, sheet, user } = await opened();
  const frame = sheet.getByRole("region", { name: "LinkedIn's own page" });
  expect(frame.getAttribute("aria-busy")).toBe("true");
  expect(sheet.getByRole("status").textContent).toBe("Waiting for LinkedIn");

  await shows(core, { ...page, id: 3, board: "Lever", is_taken: false });
  expect(frame.getAttribute("aria-busy"), "the page of a job scan is no sign-in page").toBe("true");
  await shows(core, { ...page, id: 3, board: "Lever", is_taken: false }, page);
  const hands = await sheet.findByRole("application", { name: "Your keys and clicks go to this page" });
  await waitFor(() => expect(core.live.shown()).toEqual({ page: 4, width: 1600, height: 1000 }));
  core.live.send(4, "the sign-in page");
  await waitFor(() => expect(frame.getAttribute("aria-busy")).toBe("false"));
  expect(pictures.drawn).toEqual(["the sign-in page"]);
  expect(sheet.getByText("https://www.linkedin.com/login")).toBeTruthy();
  expect(await violations()).toEqual([]);

  fireEvent.keyDown(hands, { key: "a", code: "KeyA", keyCode: 65 });
  await waitFor(() => expect(sent(core, "browser.input")).toEqual([{ page: 4, events: [{ type: "key", down: true, key: "a", code: "KeyA", key_code: 65 }] }]));

  await ends(core, "succeeded", null, { state: "connected" });
  await waitFor(() => expect(sheet.getByRole("status").textContent).toBe("Signed in. 3 referral asks go out again, at the same slow pace."));
  expect(sent(core, "browser.hand_back")).toEqual([]);
  await user.click(sheet.getByRole("button", { name: "Done" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(core.reported).toEqual([]);
});

test("Cancel ends the sign-in, and the sheet goes away with it", async () => {
  const { core, sheet, user } = await opened();
  await user.click(sheet.getByRole("button", { name: "Cancel" }));
  expect(sent(core, "operations.cancel")).toEqual([{ id: "sign-in-1" }]);
  await ends(core, "cancelled", "cancelled");
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(await screen.findByRole("button", { name: "Sign in to LinkedIn" })).toBeTruthy();
});

test("a sign-in that fails says why, and Try again opens the page anew", async () => {
  const { core, sheet, user } = await opened();
  await ends(core, "failed", "people_signed_out");
  expect((await sheet.findByRole("alert")).textContent).toContain("Nobody signed in for 15 minutes, so the app closed the page.");
  await user.click(sheet.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(sheet.getByRole("status").textContent).toBe("Waiting for LinkedIn"));
  expect(sent(core, "people.connect")).toHaveLength(2);
  await ends(core, "failed", "browser_missing");
  expect((await sheet.findByRole("alert")).textContent).toContain("browser_missing");
  await user.click(sheet.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a sign-in that ends before the window hears that it began still says how it ended", async () => {
  const { core, user } = await launch();
  const answers = hold(core, "people.connect");
  await user.click(await screen.findByRole("button", { name: "Sign in to LinkedIn" }));
  await emit(eventChannel, { type: "operation.changed", id: "sign-in-1", kind: "people_sign_in", state: "failed", progress: null, progress_note: null, error_code: "browser_missing" });
  answers();
  expect((await within(await screen.findByRole("dialog")).findByRole("alert")).textContent).toContain("browser_missing");
});

test("after the site's check the sheet names what the candidate does next, and with no ask waiting it names none", async () => {
  const { core, sheet, user } = await opened();
  await ends(core, "succeeded", null, { state: "to_continue" });
  await waitFor(() => expect(sheet.getByRole("status").textContent).toBe("Signed in. Referral asks go on when you say so."));
  await user.click(sheet.getByRole("button", { name: "Done" }));
  core.referrals.hold({ state: "signed_out" });
  await emit(eventChannel, { type: "people.changed" });
  await user.click(await screen.findByRole("button", { name: "Sign in to LinkedIn" }));
  const again = within(await screen.findByRole("dialog"));
  await ends(core, "succeeded", null, { state: "connected" });
  await waitFor(() => expect(again.getByRole("status").textContent).toBe("Signed in. The app can ask for referrals now."));
});
