/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel } from "../api/types";
import { violations } from "../tests/axe";
import { asked, card, foot, heading, press } from "../tests/card";
import { fakeScreen } from "../tests/fake-live";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";

const connect = "Connect LinkedIn";
const skip = "Skip this step";
const google = { provider: "google", address: "asha.raman.jobs@gmail.com", host: null, port: null } as const;

async function launch(core: FakeCore) {
  vi.spyOn(navigator, "language", "get").mockReturnValue("en-US");
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  fakeScreen({ width: 800, height: 500 });
  await openPage();
  return userEvent.setup();
}

function atPeople(language: "en" | "ar" = "en"): FakeCore {
  return fakeCore({ settings: { country: "IN", language }, prefs: { titles: ["Cook"] }, step: "people" });
}

async function signsIn(core: FakeCore): Promise<void> {
  core.referrals.change({ signing_in: null, state: "connected", name: "Asha Raman", checked_at: Date.now() });
  await emit(eventChannel, { type: "operation.changed", id: core.referrals.signIn(), kind: "people_sign_in", state: "succeeded", progress: null, progress_note: null, error_code: null });
}

function openStep(): HTMLElement {
  return document.querySelector<HTMLElement>("li[aria-current=step]") as HTMLElement;
}

function lines(title: string): string[] {
  const box = within(openStep()).getByRole("heading", { level: 3, name: title }).parentElement as HTMLElement;
  return within(box).getAllByRole("listitem").map(({ textContent }) => textContent);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("R4.29, R12.3: step 7 says what the app does on LinkedIn, what it never does, the risk, and what a skip costs", async () => {
  const core = atPeople();
  const user = await launch(core);
  await heading("LinkedIn");
  await heading("Set up your job search. 4 of 8 ready, 2 skipped.", 1);
  expect(screen.getByText("Step 7 of 8")).toBeTruthy();
  expect(within(openStep()).getByText("Optional")).toBeTruthy();
  expect(lines("What the app does with it")).toEqual([
    "Finds 1 or 2 people at each company you apply to, such as engineers on the team.",
    "Sends each an invite with the referral ask in its note. With no note left, the ask follows the accept.",
    "Waits up to 2 days for a reply before it applies, then applies anyway.",
  ]);
  expect(lines("What it never does")).toEqual(["Posts, likes or comments.", "Messages anyone about anything but a referral for a job you are applying to.", "Sends your LinkedIn sign-in anywhere. It stays on this computer."]);
  expect(openStep().textContent).toContain(
    "The risk to your account. LinkedIn's rules don't allow tools like this. The app keeps a slow, human pace and stops on any warning, but LinkedIn could still limit your account. Turn referrals off any time in Settings.",
  );
  expect(within(openStep()).getAllByRole("button").map(({ textContent }) => textContent)).toEqual([connect, skip]);
  expect(foot(skip).textContent).toContain("Skip, and applications go out without a referral ask.");

  await press(user, skip);
  await heading("Autopilot");
  expect(asked(core, "onboarding.complete")).toEqual([{ step: "people" }]);
  expect(asked(core, "people.connect")).toEqual([]);
  expect(core.reported).toEqual([]);
});

test("the candidate signs in on the site's own page inside the setup, sees the account, and Continue goes on", async () => {
  const core = atPeople();
  const user = await launch(core);
  await press(user, connect);
  const sheet = within(await screen.findByRole("dialog", { name: "Sign in to LinkedIn" }));
  expect(sheet.getByRole("region", { name: "LinkedIn's own page" })).toBeTruthy();
  expect(asked(core, "people.connect")).toEqual([{}]);
  await signsIn(core);
  await user.click(await sheet.findByRole("button", { name: "Done" }));
  expect(within(openStep()).getByText("Connected as Asha Raman")).toBeTruthy();
  expect(within(openStep()).queryByRole("button", { name: skip })).toBeNull();
  expect(asked(core, "onboarding.complete")).toEqual([]);
  await press(user, "Continue");
  await heading("Autopilot");
});

test("Disconnect at step 7 brings the 2 ways on back", async () => {
  const core = atPeople();
  core.referrals.hold({});
  const user = await launch(core);
  await press(user, "Disconnect");
  await screen.findByRole("button", { name: connect });
  expect(foot(skip)).toBeTruthy();
});

test("a sign-in that the core refuses to open says so above the buttons, and a skip still goes on", async () => {
  const core = atPeople();
  core.refusals.set("people.connect", { code: "browser_missing", detail: "no Chrome" });
  const user = await launch(core);
  await press(user, connect);
  const alert = await within(foot(connect)).findByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("The sign-in did not open");
  await press(user, skip);
  await heading("Autopilot");
});

test("an account that did not load says why, and the user can try again or skip", async () => {
  const core = atPeople();
  core.refusals.set("referrals.list", { code: "store_failed", detail: "disk full" });
  const user = await launch(core);
  await screen.findByRole("heading", { name: "Your referrals did not open" });
  expect(foot(skip)).toBeTruthy();
  expect(screen.queryByRole("button", { name: connect })).toBeNull();
  core.refusals.clear();
  await press(user, "Try again");
  expect(await screen.findByRole("button", { name: connect })).toBeTruthy();
});

test.each([
  ["a skipped one", undefined, null, "Job-search mailbox | Optional | Skipped · you type sign-in codes yourself | Set up"],
  ["one at Google", google, null, "Job-search mailbox | Optional | asha.raman.jobs@gmail.com · Gmail | Change"],
  ["one at another provider", { provider: "imap", address: "asha@fastmail.com", host: "imap.fastmail.com", port: 993 }, null, "Job-search mailbox | Optional | asha@fastmail.com · imap.fastmail.com | Change"],
  ["one the app can't read", google, "mail_unreachable", "Job-search mailbox | Optional | The app could not reach the mail server. Check your network, and the server's name and port if you typed them. | Change"],
] as const)("at step 7 the row of the mailbox names %s", async (_, mailbox, error_code, row) => {
  const core = atPeople();
  if (mailbox) core.mail.connected({ ...mailbox, error_code });
  await launch(core);
  await heading("LinkedIn");
  await vi.waitFor(() => expect(card()[5]).toBe(row));
});

test("Set up on the skipped mailbox opens step 6, and the card comes back to step 7", async () => {
  const core = atPeople();
  const user = await launch(core);
  await press(user, "Set up, Job-search mailbox");
  await heading("Job-search mailbox");
  expect(card()[6]).toBe("7 | LinkedIn | Optional | You are here");
  await press(user, skip);
  await heading("LinkedIn");
});

test("a build that knows no site for referrals goes from the mailbox to autopilot", async () => {
  const core = fakeCore({ settings: { country: "IN" }, prefs: { titles: ["Cook"] }, step: "mailbox" });
  core.wanted.knowsNoSite();
  const user = await launch(core);
  await heading("Set up your job search. 4 of 7 ready, 1 skipped.", 1);
  expect(card().slice(5)).toEqual(["[Job-search mailbox]", "7 | Autopilot | Applications that the app sends by itself"]);
  await press(user, skip);
  await heading("Autopilot");
  expect(screen.getByText("Step 7 of 7")).toBeTruthy();
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation in any state of step 7 in %s", async (language) => {
  const core = atPeople(language);
  await launch(core);
  await vi.waitFor(() => expect(within(openStep()).getAllByRole("button")).toHaveLength(2));
  expect(await violations()).toEqual([]);
  core.referrals.hold({});
  await emit(eventChannel, { type: "people.changed" });
  await vi.waitFor(() => expect(within(openStep()).getByRole("status")).toBeTruthy());
  expect(await violations()).toEqual([]);
});
