/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { PeoplePatch } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";

async function launch(core: FakeCore) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await openSettings(user);
  const [, sections] = screen.getAllByRole("navigation");
  await user.click(within(sections as HTMLElement).getAllByRole("button")[5] as HTMLElement);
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

test("while the site pauses all work, the account shows Paused and Check now is off", async () => {
  const core = connected();
  const until = Date.now() + 3_600_000;
  core.referrals.change({ pauses: [{ signal: "throttled", meter: null, since: Date.now(), until }], next_search_at: until });
  await launch(core);
  expect(screen.getByText("Paused", { selector: "[role=status]" })).toBeTruthy();
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Check now" }).disabled).toBe(true);
});

test("once the time of a pause is over, Check now is on, also if the app could not read the site then", async () => {
  const core = connected();
  const until = Date.now() - 1;
  core.referrals.change({ pauses: [{ signal: "throttled", meter: null, since: until - 3_600_000, until }] });
  const { user } = await launch(core);
  expect(screen.getByText("Paused", { selector: "[role=status]" })).toBeTruthy();
  expect(screen.queryByText(/paused until \d/i)).toBeNull();
  await press(user, "Check now");
  await waitFor(() => expect(sent(core, "people.check")).toEqual([{}]));
});

const picks: readonly [string, string, PeoplePatch][] = [
  ["What the invite says", "A bare invite, then the ask after they accept", { note_asks: false }],
  ["People per job", "4", { people_per_job: 4 }],
  ["Wait before applying", "Don't wait", { wait_days: 0 }],
  ["Your LinkedIn plan", "Premium account", { membership: "premium" }],
  ["Back off after a signal", "Moderate", { back_off: "moderate" }],
  ["How much of the limits to use", "50%", { risk_pct: 50 }],
];

test.each(picks)("%s is saved by itself as the user picks %s", async (name, option, change) => {
  const { core, user } = await launch(connected());
  await user.selectOptions(screen.getByRole("combobox", { name }), option);
  await waitFor(() => expect(sent(core, "people.set")).toEqual([change]));
});

test("the switch turns the asks off, and a choice that did not save says so", async () => {
  const { core, user } = await launch(connected());
  await user.click(screen.getByRole("switch", { name: "Ask referrals before applying" }));
  await waitFor(() => expect(sent(core, "people.set")).toEqual([{ asks_first: false }]));
  core.refusals.set("people.set", { code: "store_failed", detail: "the disk is full" });
  await user.click(screen.getByRole("switch", { name: "Ask referrals before applying" }));
  expect(await screen.findByText("Your choice was not saved")).toBeTruthy();
});

test("R12.5: a number typed in a limit takes the place of the app's estimate, and an empty field brings the estimate back", async () => {
  const { core, user } = await launch(connected());
  const names = within(screen.getByRole("region", { name: "Your own limits" })).getAllByRole("spinbutton").map((field) => (field as HTMLInputElement).labels?.[0]?.textContent);
  expect(names).toEqual(["Invite notes in 1 month", "Invites in 1 day", "Invites in 1 week", "Messages in 1 day", "Messages in 1 week"]);
  const field = (): HTMLInputElement => screen.getByRole<HTMLInputElement>("spinbutton", { name: "Invites in 1 day" });
  expect(field().value).toBe("");
  expect(screen.getByText("The app's estimate is 13.")).toBeTruthy();
  await user.type(field(), "5{Enter}");
  await waitFor(() => expect(sent(core, "people.set")).toEqual([{ limit: { meter: "invites", span: "day", most: 5 } }]));
  expect(await screen.findByText("Your own number. Empty the field, and the app's estimate counts again.")).toBeTruthy();
  expect(field().value).toBe("5");
  await user.clear(field());
  await user.tab();
  await waitFor(() => expect(sent(core, "people.set").at(-1)).toEqual({ limit: { meter: "invites", span: "day", most: null } }));
  expect(await screen.findByText("The app's estimate is 13.")).toBeTruthy();
});

test("R12.5: a limit typed for 1 week is saved for the week", async () => {
  const { core, user } = await launch(connected());
  await user.type(screen.getByRole("spinbutton", { name: "Messages in 1 week" }), "40{Enter}");
  await waitFor(() => expect(sent(core, "people.set")).toEqual([{ limit: { meter: "messages", span: "week", most: 40 } }]));
});

test("R12.5: a limit that the site's signal lowered says where the app stops now, beside the estimate and beside an own number", async () => {
  const core = connected();
  const day = { span: "day", used: 10, usual: 13, own: null } as const;
  core.referrals.change({ meters: [{ meter: "invites", windows: [{ ...day, most: 10 }], is_paused: false, free_at: null }, { meter: "messages", windows: [{ ...day, most: 7, usual: 9, own: 9 }], is_paused: false, free_at: null }] });
  await launch(core);
  const lines = screen.getAllByRole("spinbutton").map((field) => document.getElementById(field.getAttribute("aria-describedby") ?? "")?.textContent);
  expect(lines).toEqual(["The app's estimate is 13. For now the app stops at 10, because LinkedIn showed a limit.", "Your own number. Empty the field, and the app's estimate counts again. For now the app stops at 7, because LinkedIn showed a limit."]);
});

test.each(["0", "1001", "2.5"])("a limit of %s is refused beside its field, and nothing is saved", async (typed) => {
  const { core, user } = await launch(connected());
  const field = screen.getByRole("spinbutton", { name: "Messages in 1 week" });
  await user.type(field, typed);
  await user.tab();
  expect((await screen.findByRole("alert")).textContent).toBe("Type a whole number from 1 to 1,000.");
  expect(field.getAttribute("aria-invalid")).toBe("true");
  expect(await violations()).toEqual([]);
  expect(sent(core, "people.set")).toEqual([]);
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on the referral settings in %s", async (language) => {
  const core = fakeCore({ settings: { language } });
  core.referrals.hold({});
  await launch(core);
  expect(await violations()).toEqual([]);
});
