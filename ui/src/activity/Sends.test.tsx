/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type Event, eventChannel, type SentAct } from "../api/types";
import { violations } from "../tests/axe";
import { form, invite } from "../tests/fake-sends";
import { type FakeCore, fakeCore, fakeDisplay, hold, openPage } from "../tests/fakes";
import { hintOf } from "../tests/hints";
import { application } from "../tests/tracker";

const broke = { code: "store_failed", detail: "the disk is full" };
const receipt: Event = { type: "operation.changed", id: "a check of the mailbox", kind: "mail_poll", state: "succeeded", progress: null, progress_note: null, error_code: null };

async function launch(core: FakeCore) {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(2026, 11, 15, 12) });
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  const sidebar = within((await screen.findAllByRole("navigation"))[0] as HTMLElement);
  await user.click(sidebar.getByRole("button", { name: "Activity" }));
  await user.click(within(screen.getByRole("group", { name: "What to look at" })).getByRole("button", { name: /^Sends/ }));
  return { core, user };
}

async function open(...acts: readonly SentAct[]) {
  const core = fakeCore({ applications: [application("AI Engineer", "Halcyon Labs")] });
  core.sends.hold(...acts);
  const opened = await launch(core);
  await screen.findByRole("table", { name: "What went out" });
  return opened;
}

/** What a cell shows while no hint is open. */
function shown(cell: Element): string {
  const copy = cell.cloneNode(true) as Element;
  for (const hint of copy.querySelectorAll('[role="tooltip"]')) hint.remove();
  return copy.textContent;
}

function lines(): string[][] {
  return within(screen.getByRole("table", { name: "What went out" }))
    .getAllByRole("row")
    .slice(1)
    .map((row) => [...row.children].map(shown));
}

function companies(): string[] {
  return lines().map(([what = ""]) => what.replace("Submit", "").replace(" · AI Engineer", ""));
}

function pick(user: UserEvent, filter: string, option: string): Promise<void> {
  return user.selectOptions(screen.getByRole("combobox", { name: new RegExp(`^${filter}`) }), option);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

test("each form says who started it, how it settled and what proves that", async () => {
  await open(
    form("Halcyon Labs"),
    form("Oakridge", { started_by: "agent", evidence_from: "mail", words: "We got your application" }),
    form("Lumen Health", { started_by: "user", evidence_from: "user", words: "" }),
    form("Quokka", { settled: "not_confirmed", status: "unconfirmed", evidence_from: null, words: "", code: "submit_unconfirmed" }),
    form("Tessera", { settled: "not_sent", status: "already_applied", words: "You applied before." }),
    form("Vellum", { settled: "not_sent", status: "not_submitted", words: "This job is closed." }),
    form("Harbor", { started_by: null, settled: "not_sent", status: "not_submitted", evidence_from: "user", words: "" }),
  );
  const when = "Dec 14, 9:42 AM";
  expect(lines()).toEqual([
    ["SubmitHalcyon Labs · AI Engineer", "Autopilot", when, "Sent", "The page said: “Thank you for applying.”"],
    ["SubmitOakridge · AI Engineer", "Casey", when, "Sent", "The receipt mail: “We got your application”"],
    ["SubmitLumen Health · AI Engineer", "You", when, "Sent", "You said it went in."],
    ["SubmitQuokka · AI Engineer", "Autopilot", when, "Not confirmed", "No receipt yet."],
    ["SubmitTessera · AI Engineer", "Autopilot", when, "Not sent", "The employer already had an application from you."],
    ["SubmitVellum · AI Engineer", "Autopilot", when, "Not sent", "The page said: “This job is closed.”"],
    ["SubmitHarbor · AI Engineer", "", when, "Not sent", "You said it did not go in."],
  ]);
  expect(hintOf(screen.getByText("Not confirmed", { selector: "td span" }))).toBe("The app never sends it twice.");
  expect(await violations()).toEqual([]);
});

test("an invite and a message name the person and the site, and what the site showed", async () => {
  await open(
    invite("Rhea N."),
    invite("Dev P.", { action: "invite", settled: "not_confirmed", settled_at: null }),
    invite("Mira K.", { action: "message", settled: "not_confirmed" }),
    invite("Jonas B.", { settled: "not_sent", why: "already_connected" }),
  );
  expect(lines().map(([what, , , settled, proof]) => [what, settled, proof])).toEqual([
    ["Invite with a noteRhea N. · Northwind Robotics · LinkedIn", "Sent", "Seen on LinkedIn: Dec 14, 9:43 AM"],
    ["Invite, no noteDev P. · Northwind Robotics · LinkedIn", "Not confirmed", "The app looks for it on LinkedIn."],
    ["MessageMira K. · Northwind Robotics · LinkedIn", "Not confirmed", "The app looked for it on LinkedIn 3 times and found nothing. It never sends an ask twice."],
    ["Invite with a noteJonas B. · Northwind Robotics · LinkedIn", "Not sent", "You are connected already, so no invite went out."],
  ]);
});

test("a line opens its application or Referrals, and the line of a removed application opens nothing", async () => {
  const { user } = await open(form("Halcyon Labs", { application_id: "AI Engineer" }), invite("Rhea N."), form("Gone", { application_id: null }));
  const table = within(screen.getByRole("table", { name: "What went out" }));
  const [ofForm, ofAsk, ...others] = table.getAllByRole("button");
  expect([hintOf(ofForm as HTMLElement), hintOf(ofAsk as HTMLElement), others.length]).toEqual(["Opens the application", "Opens Referrals", 0]);
  await user.click(ofAsk as HTMLElement);
  expect((await screen.findByRole("heading", { level: 1 })).textContent).toBe("Referrals");
  await user.click(screen.getByRole("button", { name: "Activity" }));
  await user.click(await screen.findByRole("button", { name: /^Sends/ }));
  await user.click(within(await screen.findByRole("table", { name: "What went out" })).getAllByRole("button")[0] as HTMLElement);
  expect(await screen.findByRole("heading", { name: "AI Engineer" })).toBeTruthy();
});

test("the 2 filters narrow the list, and a list that they empty offers to clear them", async () => {
  const { core, user } = await open(form("Halcyon Labs"), invite("Rhea N."), form("Quokka", { settled: "not_confirmed", status: "unconfirmed" }));
  await pick(user, "Action", "Submit");
  await vi.waitFor(() => expect(companies()).toEqual(["Halcyon Labs", "Quokka"]));
  await pick(user, "Settled", "Not sent");
  expect(await screen.findByText("Nothing matches these filters.")).toBeTruthy();
  expect(screen.queryByText("Nothing has been sent")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Clear all" }));
  await vi.waitFor(() => expect(lines()).toHaveLength(3));
  const asked = core.sent.filter(({ name }) => name === "sends.list").map(({ input }) => input);
  expect(asked.slice(-3)).toEqual([
    { action: "submit", settled: null, offset: 0, limit: 10 },
    { action: "submit", settled: "not_sent", offset: 0, limit: 10 },
    { action: null, settled: null, offset: 0, limit: 10 },
  ]);
});

test("10 lines make a page, and a list that shrank shows its last page", async () => {
  const acts = Array.from({ length: 21 }, (_, at) => form(`Company ${at + 1}`));
  const { core, user } = await open(...acts);
  const older = screen.getByRole<HTMLButtonElement>("button", { name: "Older" });
  const newer = screen.getByRole<HTMLButtonElement>("button", { name: "Newer" });
  expect(screen.getByText("1 to 10 of 21")).toBeTruthy();
  expect([older.disabled, newer.disabled]).toEqual([false, true]);
  await user.click(older);
  await user.click(older);
  expect(await screen.findByText("21 to 21 of 21")).toBeTruthy();
  expect(companies()).toEqual(["Company 21"]);
  expect([older.disabled, newer.disabled]).toEqual([true, false]);
  core.sends.hold(...acts.slice(0, 12));
  await emit(eventChannel, receipt);
  expect(await screen.findByText("11 to 12 of 12")).toBeTruthy();
  expect(companies()).toEqual(["Company 11", "Company 12"]);
  await user.click(newer);
  expect(await screen.findByText("1 to 10 of 12")).toBeTruthy();
});

test("a filter that the user picks on a later page shows its first page", async () => {
  const { user } = await open(...Array.from({ length: 23 }, (_, at) => form(`Company ${at + 1}`)));
  await user.click(screen.getByRole("button", { name: "Older" }));
  await screen.findByText("11 to 20 of 23");
  await pick(user, "Settled", "Sent");
  expect(await screen.findByText("1 to 10 of 23")).toBeTruthy();
  expect(companies()[0]).toBe("Company 1");
});

test("a receipt turns a form to Sent on the open screen, with no press", async () => {
  const quokka = form("Quokka", { settled: "not_confirmed", status: "unconfirmed", evidence_from: null, words: "" });
  const { core } = await open(quokka);
  core.sends.hold(form("Quokka", { evidence_from: "mail", words: "We got it" }));
  await emit(eventChannel, receipt);
  expect(await screen.findByText("The receipt mail: “We got it”")).toBeTruthy();
  expect(lines()[0]?.[3]).toBe("Sent");
});

test("with nothing sent the screen says so and leads to the applications", async () => {
  const { user } = await launch(fakeCore());
  expect(await screen.findByRole("heading", { name: "Nothing has been sent" })).toBeTruthy();
  expect(screen.queryByRole("combobox")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Open Applications" }));
  expect((await screen.findByRole("heading", { level: 1 })).textContent).toBe("Applications");
});

test("a list that the app cannot read says so, and the lines on the screen stay", async () => {
  const core = fakeCore();
  core.sends.hold(form("Halcyon Labs"));
  core.refusals.set("sends.list", broke);
  const { user } = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The app could not read what went out");
  expect(screen.queryByText("Nothing has been sent")).toBeNull();
  core.refusals.delete("sends.list");
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  await screen.findByRole("table", { name: "What went out" });
  expect(screen.queryByRole("alert")).toBeNull();
  core.refusals.set("sends.list", broke);
  await emit(eventChannel, receipt);
  expect(await screen.findByRole("alert")).toBeTruthy();
  expect(companies()).toEqual(["Halcyon Labs"]);
});

test("the screen is busy until the first answer, and reads nothing while another screen is open", async () => {
  const core = fakeCore();
  core.sends.hold(form("Halcyon Labs"));
  const answer = hold(core, "sends.list");
  const { user } = await launch(core);
  expect(screen.getByRole("main").querySelector("section")?.getAttribute("aria-busy")).toBe("true");
  answer();
  await screen.findByRole("table", { name: "What went out" });
  expect(screen.getByRole("main").querySelector("section")?.getAttribute("aria-busy")).toBe("false");
  await user.click(screen.getByRole("button", { name: "My resume" }));
  const asked = core.sent.filter(({ name }) => name === "sends.list").length;
  await emit(eventChannel, receipt);
  expect(core.sent.filter(({ name }) => name === "sends.list")).toHaveLength(asked);
});
