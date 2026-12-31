/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { PeopleSettings } from "../api/types";
import { violations } from "../tests/axe";
import { choices } from "../tests/fake-referrals";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";

async function launch(core: FakeCore) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await openSettings(user);
  const [, sections] = screen.getAllByRole("navigation");
  await user.click(within(sections as HTMLElement).getAllByRole("button")[4] as HTMLElement);
  await screen.findAllByRole("heading", { level: 3 });
  return { core, user };
}

function connected(): FakeCore {
  const core = fakeCore();
  core.referrals.hold({});
  return core;
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function press(user: UserEvent, name: string): Promise<void> {
  return user.click(screen.getByRole("button", { name }));
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("with no account, Settings says that no ask goes out, and Connect opens the sign-in", async () => {
  const { core, user } = await launch(fakeCore());
  expect(screen.getByText("Applications go out with no referral ask.")).toBeTruthy();
  await press(user, "Connect LinkedIn");
  await waitFor(() => expect(sent(core, "people.connect")).toEqual([{}]));
});

test("an account that works shows whose it is, checks it on a press, and forgets the sign-in on Disconnect", async () => {
  const { core, user } = await launch(connected());
  expect(screen.getByText("Connected as Asha Raman")).toBeTruthy();
  expect(screen.getByRole("status").textContent).toBe("Working");
  await press(user, "Check now");
  await waitFor(() => expect(sent(core, "people.check")).toEqual([{}]));
  await press(user, "Disconnect");
  expect(await screen.findByRole("button", { name: "Connect LinkedIn" })).toBeTruthy();
  expect(sent(core, "people.disconnect")).toEqual([{}]);
});

test("a signed-out account shows Paused and offers the sign-in in place of the check", async () => {
  const core = connected();
  core.referrals.change({ state: "signed_out" });
  const { user } = await launch(core);
  expect(screen.getByText("Paused", { selector: "[role=status]" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Check now" })).toBeNull();
  await user.click(screen.getAllByRole("button", { name: "Sign in to LinkedIn" }).at(-1) as HTMLElement);
  await waitFor(() => expect(sent(core, "people.connect")).toEqual([{}]));
});

const picks: readonly [string, string, Partial<PeopleSettings>][] = [
  ["What the invite says", "A bare invite, then the ask after they accept", { note_asks: false }],
  ["People per job", "4", { people_per_job: 4 }],
  ["Wait before applying", "Don't wait", { wait_days: 0 }],
  ["Your LinkedIn plan", "Premium account", { membership: "premium" }],
  ["Back off after a signal", "Moderate", { back_off: "moderate" }],
  ["How much of the limits to use", "50%", { risk_pct: 50 }],
];

test.each(picks)("%s is saved as the user picks %s, and every other choice stays", async (name, option, change) => {
  const { core, user } = await launch(connected());
  await user.selectOptions(screen.getByRole("combobox", { name }), option);
  await waitFor(() => expect(sent(core, "people.set")).toEqual([{ ...choices, ...change }]));
});

test("the switch turns the asks off, and a choice that did not save says so", async () => {
  const { core, user } = await launch(connected());
  await user.click(screen.getByRole("switch", { name: "Ask referrals before applying" }));
  await waitFor(() => expect(sent(core, "people.set")).toEqual([{ ...choices, asks_first: false }]));
  core.refusals.set("people.set", { code: "store_failed", detail: "the disk is full" });
  await user.click(screen.getByRole("switch", { name: "Ask referrals before applying" }));
  expect(await screen.findByText("Your choice was not saved")).toBeTruthy();
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on the referral settings in %s", async (language) => {
  const core = fakeCore({ settings: { language } });
  core.referrals.hold({});
  await launch(core);
  expect(await violations()).toEqual([]);
});
