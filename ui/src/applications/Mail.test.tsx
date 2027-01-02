/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type Application, type ApplicationCard, eventChannel, type MailSignal } from "../api/types";
import { violations } from "../tests/axe";
import { mail } from "../tests/fake-mail";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { application } from "../tests/tracker";

const title = "Backend Engineer";
const received_at = Date.UTC(2026, 11, 13, 12);

function answered(card: Partial<ApplicationCard>, ...mails: MailSignal[]): Application {
  const made = application(title);
  const caused = mails.map(({ sender, sender_name, subject, received_at: at }) => ({
    kind: "stage_change" as const,
    from_stage: "applied" as const,
    to_stage: "rejected" as const,
    made_by: "app" as const,
    at,
    mail: { sender, sender_name, subject, received_at: at },
    form: null,
    reply: null,
    answer: null,
    picked: null,
  }));
  return { ...made, card: { ...made.card, ...card }, mails, history: [...caused, ...made.history] };
}

async function launch(one: Application, core: FakeCore = fakeCore({ applications: [one] })) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  return { core, user, card: await screen.findByRole("button", { name: new RegExp(title) }) };
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test.each([
  ["a coding test names its last day", { kind: "assessment", received_at, due_on: "2026-12-23" }, "interviewing", "Coding test, due Dec 23"],
  ["a coding test with no day", { kind: "assessment", received_at, due_on: null }, "interviewing", "Coding test"],
  ["an invite", { kind: "interview", received_at, due_on: null }, "interviewing", "Replied Dec 13"],
  ["a rejection has the day of its mail", { kind: "rejection", received_at, due_on: null }, "rejected", "Rejected · Dec 13"],
  ["a receipt leaves the card as it stands", { kind: "confirmation", received_at, due_on: null }, "applied", "Applied"],
  ["a coding test of an application the user moved on is over", { kind: "assessment", received_at, due_on: "2026-12-23" }, "offer", "Offer · Nov 30"],
] as const)("R10.18: %s", async (_what, news, stage, words) => {
  const core = fakeCore({ applications: [answered({ news, stage }), application("Staff Engineer", "Lumen Health")] });
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  const card = await screen.findByRole("button", { name: new RegExp(title) });
  expect(within(card).getByText(words)).toBeTruthy();
});

test("R10.12: a card that mail moved keeps its mark until the user opens it, and the application shows the mail and the move", async () => {
  const { core, user, card } = await launch(answered({ stage: "interviewing", has_new_mail: true }, mail({ moved_to: "rejected", beside: [{ id: title, title, company: "Tideline" }] })));
  expect(within(card).getByText("New mail")).toBeTruthy();
  await user.click(card);
  const dialog = within(await screen.findByRole("dialog", { name: "Application" }));
  const row = await dialog.findByRole("list", { name: "From your mail" });
  expect(row.textContent).toMatch(/^Your application to TidelineRejection · Dec 9, 2026, .* · TidelineMoved to Rejected/);
  expect(dialog.getByText("Mail from Tideline, Dec 9: Your application to Tideline")).toBeTruthy();
  expect(dialog.getByText("Your mail")).toBeTruthy();
  expect(await violations()).toEqual([]);
  await waitFor(() => expect(sent(core, "mail.seen")).toEqual([{ id: title }]));
  await user.click(dialog.getByRole("button", { name: "Close" }));
  await waitFor(() => expect(screen.queryByText("New mail")).toBeNull());
});

test("a code can be read from the application, and its link opens in the browser", async () => {
  const { core, user, card } = await launch(answered({}, mail({ kind: "verification", code: "481923", link: "https://jobs.example/verify?t=1" })));
  await user.click(card);
  expect(await screen.findByText("481923")).toBeTruthy();
  core.refusals.set("app.open_external", { code: "link_not_opened", detail: "no browser" });
  await user.click(screen.getByRole("button", { name: "Open the link" }));
  await screen.findByRole("heading", { name: "The link did not open" });
  core.refusals.clear();
  core.answers.set("app.open_external", { url: "https://jobs.example/verify?t=1" });
  await user.click(screen.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(screen.queryByRole("heading", { name: "The link did not open" })).toBeNull());
  expect(sent(core, "app.open_external")).toEqual([{ url: "https://jobs.example/verify?t=1" }, { url: "https://jobs.example/verify?t=1" }]);
});

test("a mail that fits 2 applications says that it moved none, and one a model sorted says so", async () => {
  const beside = [title, "Data Engineer"].map((id) => ({ id, title: id, company: "Tideline" }));
  const { user, card } = await launch(answered({}, mail({ beside, sorted_by: "model" })));
  await user.click(card);
  expect(await screen.findByText("This mail fits more than 1 application, so it moved none of them.")).toBeTruthy();
  expect(screen.getByText("Sorted by your AI model")).toBeTruthy();
});

test("a mail that no try could sort says why, and what the user can do", async () => {
  const beside = [{ id: title, title, company: "Tideline" }];
  const { user, card } = await launch(answered({}, mail({ beside, kind: "unknown", gave_up_by: "mail_unparseable" })));
  await user.click(card);
  const why = "The AI model's answer about this mail was not in the form the app can read.";
  expect(await screen.findByText(`${why} The app stopped trying. If you know what this mail says, move the application yourself.`)).toBeTruthy();
});

test("an application with no mail shows no mail part, and marks nothing as seen", async () => {
  const { core, user, card } = await launch(application(title));
  await user.click(card);
  await screen.findByRole("heading", { name: "History" });
  expect(screen.queryByRole("heading", { name: "From your mail" })).toBeNull();
  expect(sent(core, "mail.seen")).toEqual([]);
});

test("a check that ends brings the board up to date, and one that starts does not", async () => {
  const { core } = await launch(application(title));
  const before = sent(core, "applications.list").length;
  await emit(eventChannel, { ...core.mail.end([]), state: "running" });
  await emit(eventChannel, core.mail.end([]));
  await waitFor(() => expect(sent(core, "applications.list").length).toBe(before + 1));
});
