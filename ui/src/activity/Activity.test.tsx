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
    form("Tessera", { status: "already_applied", words: "You applied before." }),
    form("Vellum", { settled: "not_sent", status: "not_submitted", code: "submit_refused", words: "This job is closed." }),
    form("Harbor", { started_by: null, settled: "not_sent", status: "not_submitted", evidence_from: "user", words: "" }),
    form("Juniper", { settled: "not_sent", status: "blocked", evidence_from: null, words: "", code: "captcha_shown" }),
    form("Kestrel", { settled: "not_sent", status: "interrupted", evidence_from: null, words: "" }),
    form("Lantern", { words: "https://jobs.example/lantern/1/thanks" }),
  );
  const when = "Dec 14, 9:42 AM";
  expect(lines()).toEqual([
    ["SubmitHalcyon Labs · AI Engineer", "Autopilot", when, "Sent", "The page said: “Thank you for applying.”"],
    ["SubmitOakridge · AI Engineer", "Casey", when, "Sent", "The receipt mail: “We got your application”"],
    ["SubmitLumen Health · AI Engineer", "You", when, "Sent", "You said it went in."],
    ["SubmitQuokka · AI Engineer", "Autopilot", when, "Not confirmed", "No receipt yet."],
    ["SubmitTessera · AI Engineer", "Autopilot", when, "Sent", "The employer already had an application from you."],
    ["SubmitVellum · AI Engineer", "Autopilot", when, "Not sent", "The page did not take the application. The page said: “This job is closed.”"],
    ["SubmitHarbor · AI Engineer", "", when, "Not sent", "You said it did not go in."],
    ["SubmitJuniper · AI Engineer", "Autopilot", when, "Not sent", "The page shows a puzzle that checks for a person. The app does not solve it yet."],
    ["SubmitKestrel · AI Engineer", "Autopilot", when, "Not sent", "The page did not take the application."],
    ["SubmitLantern · AI Engineer", "Autopilot", when, "Sent", "The form led to its confirmation page."],
  ]);
  expect(hintOf(screen.getByText("Not confirmed", { selector: "td span" }))).toBe("The app never sends it twice.");
  for (const settled of ["Sent", "Not sent"]) {
    const pills = screen.getAllByText(settled, { selector: "td span" });
    expect(pills.map((pill) => hintOf(pill))).toEqual(pills.map(() => ""));
  }
  expect(await violations()).toEqual([]);
});

test("the time of an act names its year if that is not this one", async () => {
  const at = (...day: [number, number, number, number, number]) => ({ sent_at: new Date(...day).getTime() });
  await open(form("Today", at(2026, 11, 15, 9, 42)), form("This year", at(2026, 0, 2, 23, 30)), form("Last year", at(2025, 11, 15, 9, 42)));
  expect(lines().map(([, , when]) => when)).toEqual(["9:42 AM", "Jan 2, 11:30 PM", "Dec 15, 2025, 9:42 AM"]);
});

test("an invite and a message name the person and the site, and what the site showed", async () => {
  await open(
    invite("Rhea N."),
    invite("Dev P.", { action: "invite", settled: "not_confirmed", settled_at: null }),
    invite("Mira K.", { action: "message", settled: "not_confirmed" }),
    invite("Jonas B.", { settled: "not_sent", why: "already_connected" }),
    invite("Arun S.", { accepted_at: new Date(2026, 11, 14, 11, 5).getTime() }),
  );
  expect(lines().map(([what, , , settled, proof]) => [what, settled, proof])).toEqual([
    ["Invite with a noteRhea N. · Northwind Robotics · LinkedIn", "Sent", "Seen on LinkedIn: Dec 14, 9:43 AM"],
    ["Invite, no noteDev P. · Northwind Robotics · LinkedIn", "Not confirmed", "The app looks for it on LinkedIn."],
    ["MessageMira K. · Northwind Robotics · LinkedIn", "Not confirmed", "The app looked for it on LinkedIn 3 times and found nothing. It never sends an ask twice."],
    ["Invite with a noteJonas B. · Northwind Robotics · LinkedIn", "Not sent", "You are connected already, so no invite went out."],
    ["Invite with a noteArun S. · Northwind Robotics · LinkedIn", "Sent", "Accepted: Dec 14, 11:05 AM"],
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
  const older = screen.getByRole("button", { name: "Older" });
  const newer = screen.getByRole("button", { name: "Newer" });
  const off = () => [older, newer].map((button) => button.getAttribute("aria-disabled"));
  expect(screen.getByText("1 to 10 of 21")).toBeTruthy();
  expect(off()).toEqual(["false", "true"]);
  await user.click(older);
  await user.click(older);
  expect(await screen.findByText("21 to 21 of 21")).toBeTruthy();
  expect(companies()).toEqual(["Company 21"]);
  expect(off()).toEqual(["true", "false"]);
  expect(older).toHaveProperty("disabled", false);
  const asked = core.sent.length;
  await user.click(older);
  expect(core.sent).toHaveLength(asked);
  core.sends.hold(...acts.slice(0, 12));
  await emit(eventChannel, receipt);
  expect(await screen.findByText("11 to 12 of 12")).toBeTruthy();
  expect(companies()).toEqual(["Company 11", "Company 12"]);
  await user.click(newer);
  expect(await screen.findByText("1 to 10 of 12")).toBeTruthy();
});

test("a last page of 10 lines leads to no older one", async () => {
  const { user } = await open(...Array.from({ length: 20 }, (_, at) => form(`Company ${at + 1}`)));
  const older = screen.getByRole("button", { name: "Older" });
  await user.click(older);
  await screen.findByText("11 to 20 of 20");
  expect(older.getAttribute("aria-disabled")).toBe("true");
});

test("each page opens at its first line", async () => {
  const { user } = await open(...Array.from({ length: 20 }, (_, at) => form(`Company ${at + 1}`)));
  const pane = (): Element => screen.getByRole("table", { name: "What went out" }).closest(".scroll-pane") as Element;
  pane().scrollTop = 300;
  await user.click(screen.getByRole("button", { name: "Older" }));
  await screen.findByText("11 to 20 of 20");
  expect(pane().scrollTop).toBe(0);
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

test("an invite that goes out comes up on the open screen", async () => {
  const { core } = await open(form("Halcyon Labs"));
  core.sends.hold(invite("Rhea N."), form("Halcyon Labs"));
  await emit(eventChannel, { type: "people.changed" } satisfies Event);
  await vi.waitFor(() => expect(lines()).toHaveLength(2));
});

test("an answer for the filter before says nothing of the one that the user picked since", async () => {
  const { core, user } = await open(form("Halcyon Labs"), invite("Rhea N."));
  const answer = hold(core, "sends.list");
  await pick(user, "Action", "Submit");
  await pick(user, "Action", "Message");
  const shows: string[] = [];
  const watcher = new MutationObserver(() => shows.push(document.querySelector("main")?.textContent ?? ""));
  watcher.observe(document.body, { subtree: true, childList: true, characterData: true });
  answer();
  await screen.findByText("Nothing matches these filters.");
  watcher.disconnect();
  expect(shows.filter((words) => words.includes("Halcyon Labs") && !words.includes("Rhea N."))).toEqual([]);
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

test("a filter whose list the app cannot read shows no lines of the one before, and the user can take it back", async () => {
  const { core, user } = await open(form("Halcyon Labs"));
  core.refusals.set("sends.list", broke);
  await pick(user, "Settled", "Not sent");
  await screen.findByRole("alert");
  expect(screen.queryByRole("table")).toBeNull();
  core.refusals.delete("sends.list");
  await pick(user, "Settled", "Any");
  await screen.findByRole("table", { name: "What went out" });
  expect(screen.queryByRole("alert")).toBeNull();
});

test("the screen is busy until the first answer, and reads nothing while another screen is open", async () => {
  const core = fakeCore();
  core.sends.hold(form("Halcyon Labs"));
  const answer = hold(core, "sends.list");
  const { user } = await launch(core);
  expect(screen.getByRole("main").getAttribute("aria-busy")).toBe("true");
  answer();
  await screen.findByRole("table", { name: "What went out" });
  expect(screen.getByRole("main").getAttribute("aria-busy")).toBe("false");
  await user.click(screen.getByRole("button", { name: "My resume" }));
  const asked = core.sent.filter(({ name }) => name === "sends.list").length;
  await emit(eventChannel, receipt);
  expect(core.sent.filter(({ name }) => name === "sends.list")).toHaveLength(asked);
});
