/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type Application, type ApplicationCard, type ApplicationForm, type Event, eventChannel, type FormRun, type FormState, type RunWants } from "../api/types";
import { violations } from "../tests/axe";
import { formOf } from "../tests/fake-applying";
import { fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { application } from "../tests/tracker";

function queued(company: string, form: FormState | null, more: Partial<ApplicationCard> = {}): Application {
  const made = application(`Engineer at ${company}`, company, "queued");
  return { ...made, card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false, score: 86, resume: "ready", form, needs_user: form !== null && form !== "filling" && form !== "stopped" && form !== "tested", ...more } };
}

function run(more: Partial<FormRun>): FormRun {
  return {
    id: "run-1", status: "blocked", code: "captcha_shown", detail: "", final_url: "https://kelpie.example/form", evidence_from: null, evidence: "",
    folder: "/data/apply_runs/run-1", screenshots: 0, started_at: 1, submitted_at: null, ...more,
  };
}

async function launch(applications: Application[], forms: Partial<ApplicationForm> = {}, wide = true) {
  const core = fakeCore({ applications });
  core.answers.set("apply.get", formOf(applications[0]?.card.id ?? "", forms));
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay({ width: wide ? 1280 : 1024 });
  await openPage();
  const user = userEvent.setup();
  const sidebar = within(await screen.findByRole("navigation", { name: "Screens" }));
  return { core, user, sidebar };
}

async function board(user: ReturnType<typeof userEvent.setup>, sidebar: ReturnType<typeof within>) {
  await user.click(await sidebar.findByRole("button", { name: /^Applications/ }));
  return within(await screen.findByRole("region", { name: "Queued" }));
}

async function opened(user: ReturnType<typeof userEvent.setup>, sidebar: ReturnType<typeof within>, company: string) {
  const column = await board(user, sidebar);
  await user.click(column.getByRole("button", { name: new RegExp(company) }));
  const section = await screen.findByRole("region", { name: "The employer's form" });
  await waitFor(() => expect(section.getAttribute("aria-busy")).toBe("false"));
  return { section, form: within(section), dialog: within(screen.getByRole("dialog", { name: "Application" })) };
}

function sent(core: ReturnType<typeof fakeCore>, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

const stops: [FormState, string, string, number?][] = [
  ["questions", "It asks you something", "Questions to answer: 8", 8],
  ["captcha", "Stopped at a CAPTCHA", "Finish it yourself"],
  ["email_code", "It wants an email code", "Finish it yourself"],
  ["unconfirmed", "Was it sent?", "Tell the app"],
  ["closed", "The posting closed", "Remove"],
];

test("5 stopped forms show 5 different badges on the board with what moves each on, and the sidebar holds 5 rows under Needs you", async () => {
  const applications = stops.map(([form, , , open_questions = 0]) => queued(form, form, { open_questions }));
  const { user, sidebar } = await launch([queued("Quiet Co", null), ...applications]);
  expect((await sidebar.findByText("Needs you")).textContent).toBe("Needs you5");
  expect(sidebar.getByRole("button", { name: "Applications" }).textContent).toBe("Applications6");
  const column = await board(user, sidebar);
  for (const [form, says, act] of stops) {
    const card = within(column.getByRole("button", { name: new RegExp(`Engineer at ${form}`) }));
    expect(card.getByText(says)).toBeTruthy();
    expect(card.getByText(act)).toBeTruthy();
    expect(card.queryByText("Resume ready")).toBeNull();
  }
  expect(within(screen.getByRole("main")).getByText("6 in progress · Needs you: 5")).toBeTruthy();
  const ready = column.getByRole("button", { name: /Quiet Co/ });
  expect(within(ready).getByText("Resume ready")).toBeTruthy();
  expect(column.getAllByRole("button").at(-1)).toBe(ready);
  expect(await violations()).toEqual([]);
});

test.each<[RunWants, string]>([
  ["captcha", "Stopped at a CAPTCHA"],
  ["email_code", "It wants an email code"],
  ["look", "Ready for Submit"],
])("the card of a run that waits at the open page says why once: %s", async (run_wants, says) => {
  const { user, sidebar } = await launch([queued("Kelpie Pay", "filling", { run_wants, needs_user: true })]);
  const column = await board(user, sidebar);
  const shown = column.getByRole("button", { name: /Kelpie Pay/ });
  expect(within(shown).getAllByText(says)).toHaveLength(1);
  expect(shown.lastElementChild?.textContent).toBe(says);
});

test.each<[string, Partial<ApplicationCard>, string, string]>([
  ["account", { form: "account", needs_user: true }, "It wants an account", "Finish it yourself"],
  ["file", { form: "file", needs_user: true }, "It wants another file", "Finish it yourself"],
  ["not sent", { form: "not_sent", needs_user: true }, "Not sent", "Try again"],
  ["answered", { form: "answered", needs_user: true }, "All answered, not sent yet", "Send it now"],
  ["no resume", { form: null, resume: "not_written", needs_user: true }, "No resume", "Write it"],
  ["no resume for the form", { form: "not_sent", resume: "not_written", needs_user: true }, "No resume", "Write it"],
])("%s: the board, the sidebar and the history say the same words", async (_, card, says, act) => {
  const { user, sidebar } = await launch([queued("Kelpie Pay", null, card)]);
  expect((await sidebar.findByRole("button", { name: `Kelpie Pay: ${says}. ${act}` })).title).toBe(`Kelpie Pay: ${says}. ${act}`);
  const column = await board(user, sidebar);
  const shown = within(column.getByRole("button", { name: /Kelpie Pay/ }));
  expect(shown.getAllByText(says)).toHaveLength(1);
  expect(shown.getByText(act)).toBeTruthy();
  const { dialog } = await opened(user, sidebar, "Kelpie Pay");
  const now = within(dialog.getByRole("region", { name: "History" })).getAllByRole("listitem")[0];
  expect(now?.textContent).toBe(`${says}${act}`);
});

test("what the app does by itself, what the user stopped and what they put away do not count as a need", async () => {
  const applications = [
    queued("Filling Co", "filling"),
    queued("Writing Co", null, { resume: "writing" }),
    queued("Stopped Co", "stopped"),
    queued("Away Co", "captcha", { is_archived: true, needs_user: false }),
  ];
  const { user, sidebar } = await launch(applications);
  expect(await sidebar.findByRole("button", { name: "Filling Co: Applying…" })).toBeTruthy();
  expect(sidebar.getByRole("button", { name: "Writing Co: Writing the resume" })).toBeTruthy();
  expect(sidebar.getByRole("button", { name: "Stopped Co: Stopped. Try again" })).toBeTruthy();
  expect(sidebar.queryByRole("button", { name: /Away Co/ })).toBeNull();
  expect(sidebar.queryByText(/Needs you/)).toBeNull();
  const column = await board(user, sidebar);
  const stopped = within(column.getByRole("button", { name: /Stopped Co/ }));
  expect(stopped.getByText("Stopped")).toBeTruthy();
  expect(stopped.queryByText("Resume ready")).toBeNull();
  const filling = within(column.getByRole("button", { name: /Filling Co/ }));
  expect(filling.getByText("Applying…")).toBeTruthy();
  expect(filling.queryByText("Resume ready")).toBeNull();
});

test("a test run that ended before Submit reads as no failure, and Review and send starts the next one", async () => {
  const { user, sidebar } = await launch([queued("Kelpie Pay", "tested")], { runs: [run({ status: "failed", code: "stopped_before_submit" })] });
  const column = await board(user, sidebar);
  const card = column.getByRole("button", { name: /Kelpie Pay/ });
  expect(within(card).getByText("Test run ended")).toBeTruthy();
  expect(within(card).getByText("Review and send")).toBeTruthy();
  expect(sidebar.queryByText("Needs you")).toBeNull();
  await user.click(card);
  const dialog = within(await screen.findByRole("dialog", { name: "Application" }));
  expect(await dialog.findByText("This is a test run, so the app did not send the application.")).toBeTruthy();
  const now = within(dialog.getByRole("region", { name: "History" })).getAllByRole("listitem")[0];
  expect(now?.textContent).toBe("Test run endedReview and send");
  expect(now?.className).toContain("bg-fill text-ink2");
  expect(dialog.queryByText(/Not sent|Try again/)).toBeNull();
  if (now) await user.click(within(now).getByRole("button", { name: "Review and send" }));
  expect(await screen.findByRole("dialog", { name: "Send this application?" })).toBeTruthy();
});

test("those that need the user come first in the sidebar, whatever came last", async () => {
  const { sidebar } = await launch([queued("Filling Co", "filling"), queued("Kelpie Pay", "captcha"), queued("Later Co", "filling"), queued("Harbour Co", "closed")]);
  await sidebar.findByRole("button", { name: /^Filling Co/ });
  const names = sidebar.getAllByRole("button", { name: /^(?!More).*(?: Co|Kelpie Pay):/ }).map((one) => one.getAttribute("aria-label") ?? one.textContent ?? "");
  expect(names.map((name) => name.split(":")[0])).toEqual(["Kelpie Pay", "Harbour Co", "Filling Co", "Later Co"]);
});

test.each(["captcha", "email_code", "account", "file"] as const)("a form that a person must finish for %s opens in the user's browser, and their word moves it to Applied", async (stop) => {
  const { core, user, sidebar } = await launch([queued("Kelpie Pay", stop)], { runs: [run({})] });
  const { form } = await opened(user, sidebar, "Kelpie Pay");
  await user.click(form.getByRole("button", { name: "Finish it yourself" }));
  await waitFor(() => expect(sent(core, "app.open_external")).toEqual([{ url: "https://kelpie.example/form" }]));
  expect(sent(core, "apply.take_over")).toEqual([{ id: "Engineer at Kelpie Pay" }]);
  await user.click(form.getByRole("button", { name: "I sent it myself" }));
  await waitFor(() => expect(sent(core, "applications.move")).toEqual([{ id: "Engineer at Kelpie Pay", stage: "applied" }]));
});

test("a posting that closed offers to take the application off the board", async () => {
  const { core, user, sidebar } = await launch([queued("Kelpie Pay", "closed")], { runs: [run({ status: "failed", code: "posting_closed" })], refused: "posting_closed" });
  const { form } = await opened(user, sidebar, "Kelpie Pay");
  expect(form.queryByRole("button", { name: "Review and send" })).toBeNull();
  await user.click(form.getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(sent(core, "applications.remove")).toEqual([{ id: "Engineer at Kelpie Pay" }]));
});

test("a form whose questions are all answered goes out with 1 press", async () => {
  const { core, user, sidebar } = await launch([queued("Kelpie Pay", "answered")], { runs: [run({ status: "waiting_for_user", code: "needs_answer" })] });
  const { form } = await opened(user, sidebar, "Kelpie Pay");
  expect(form.getByRole("status").textContent).toBe("All answered, not sent yet");
  await user.click(form.getByRole("button", { name: "Send it now" }));
  await waitFor(() => expect(sent(core, "apply.start")).toEqual([{ id: "Engineer at Kelpie Pay" }]));
});

test("an answer reaches the board and the sidebar at once", async () => {
  const { core, user, sidebar } = await launch([queued("Kelpie Pay", "questions", { open_questions: 1 })], {
    runs: [run({ status: "waiting_for_user", code: "needs_answer" })],
    questions: [{ key: "team", label: "Which team?", kind: "choice", options: ["Data", "Core"], answer: null, refused: null, is_open: true, draft: null, sends: [] }],
  });
  const { form } = await opened(user, sidebar, "Kelpie Pay");
  core.answers.set("applications.list", { applications: [queued("Kelpie Pay", "filling").card] });
  await user.selectOptions(await form.findByRole("combobox"), "Core");
  expect(await sidebar.findByRole("button", { name: "Kelpie Pay: Applying…", hidden: true })).toBeTruthy();
});

test("the user's word on a form that may have gone out reaches the board and the sidebar at once", async () => {
  const { core, user, sidebar } = await launch([queued("Kelpie Pay", "unconfirmed")], { runs: [run({ status: "unconfirmed", code: "submit_unconfirmed" })], refused: "already_sent" });
  const { form } = await opened(user, sidebar, "Kelpie Pay");
  core.answers.set("apply.settle", formOf("Engineer at Kelpie Pay", { runs: [run({ status: "not_submitted", code: null, evidence_from: "user" })] }));
  core.answers.set("applications.list", { applications: [queued("Kelpie Pay", "not_sent").card] });
  await user.click(form.getByRole("button", { name: "No, it did not arrive" }));
  expect(await sidebar.findByRole("button", { name: "Kelpie Pay: Not sent. Try again", hidden: true })).toBeTruthy();
});

test("the history holds each try with the reason and the page's words, and its first row holds what moves it on", async () => {
  const made = queued("Kelpie Pay", "email_code");
  const tried = { kind: "form_tried", from_stage: null, to_stage: null, made_by: "app", mail: null, reply: null, answer: null } as const;
  const history = [
    { ...tried, at: 9, form: { status: "blocked", code: "email_code_needed", evidence: "Enter the code we sent" } },
    { ...tried, at: 8, form: { status: "blocked", code: "captcha_shown", evidence: "" } },
    { ...tried, at: 7, form: { status: "failed", code: "stopped_before_submit", evidence: "" } },
    ...made.history,
  ] as const;
  const { core, user, sidebar } = await launch([{ ...made, history: [...history] }], { runs: [run({ code: "email_code_needed" })] });
  const { section, dialog } = await opened(user, sidebar, "Kelpie Pay");
  const events = within(dialog.getByRole("region", { name: "History" }));
  const rows = events.getAllByRole("listitem");
  expect(rows).toHaveLength(5);
  expect(rows[1]?.textContent).toContain("The app stopped here, because the page wants more.");
  expect(rows[1]?.textContent).toContain("The page wants a code from your email, and it did not get one.");
  expect(rows[1]?.textContent).toContain("Enter the code we sent");
  expect(rows[2]?.textContent).toContain("The page shows a puzzle");
  expect(rows[3]?.textContent).toContain("The test run ended before Submit.");
  expect(await violations()).toEqual([]);
  await user.click(events.getByRole("button", { name: "Finish it yourself" }));
  await waitFor(() => expect(sent(core, "app.open_external")).toEqual([{ url: "https://kelpie.example/form" }]));
  expect(document.activeElement).not.toBe(section);
});

test("Try again in the history shows what goes out first", async () => {
  const { core, user, sidebar } = await launch([queued("Kelpie Pay", "not_sent")], { runs: [run({ status: "failed", code: "form_stuck" })] });
  const { dialog } = await opened(user, sidebar, "Kelpie Pay");
  await user.click(within(dialog.getByRole("region", { name: "History" })).getByRole("button", { name: "Try again" }));
  const review = within(await screen.findByRole("dialog", { name: "Send this application?" }));
  expect(sent(core, "apply.start")).toEqual([]);
  await user.click(review.getByRole("button", { name: "Send to Kelpie Pay" }));
  await waitFor(() => expect(sent(core, "apply.start")).toEqual([{ id: "Engineer at Kelpie Pay" }]));
});

test("where the user's word is needed, the first row of the history leads to the first control that takes it", async () => {
  const asked = { key: "team", label: "Which team?", kind: "choice" as const, options: ["Data"], answer: "Data", refused: null, is_open: false, draft: null, sends: [] };
  const questions = [asked, { ...asked, key: "licence", label: "Licence?", kind: "text" as const, options: [], answer: null, is_open: true }];
  const { user, sidebar } = await launch([queued("Kelpie Pay", "questions", { open_questions: 1 })], { runs: [run({ status: "waiting_for_user", code: "needs_answer" })], questions });
  const { form, dialog } = await opened(user, sidebar, "Kelpie Pay");
  await user.click(within(dialog.getByRole("region", { name: "History" })).getByRole("button", { name: "Questions to answer: 1" }));
  expect(document.activeElement).toBe(form.getByRole("textbox", { name: "Licence?" }));
});

test("Tell the app in the history leads to the first answer", async () => {
  const { user, sidebar } = await launch([queued("Kelpie Pay", "unconfirmed")], { runs: [run({ status: "unconfirmed", code: "submit_unconfirmed" })], refused: "already_sent" });
  const { form, dialog } = await opened(user, sidebar, "Kelpie Pay");
  await user.click(within(dialog.getByRole("region", { name: "History" })).getByRole("button", { name: "Tell the app" }));
  expect(document.activeElement).toBe(form.getByRole("button", { name: "Yes, they have it" }));
});

const hold = { reason: "rate_limited", provider: "openrouter", model: null, detail: "429", until: Date.UTC(2026, 11, 27, 5, 2), needs_user: false, waiting: 1 } as const;

test("a form that waits for the AI provider says so on the board and in the sidebar, and counts when the user must act", async () => {
  const limited = queued("Limited Co", "filling", { waits_for: hold });
  const refused = queued("Refused Co", "filling", { needs_user: true, waits_for: { ...hold, reason: "auth_failed", until: null, needs_user: true } });
  const { user, sidebar } = await launch([limited, refused]);
  expect(await sidebar.findByRole("button", { name: "Limited Co: The AI provider got too many requests at once." })).toBeTruthy();
  expect(sidebar.getByText("Needs you").textContent).toBe("Needs you1");
  const column = await board(user, sidebar);
  const card = within(column.getByRole("button", { name: /Limited Co/ }));
  expect(card.getByText("The AI provider got too many requests at once.")).toBeTruthy();
  expect(card.queryByText("Applying…")).toBeNull();
});

test("a need goes away from the board and the sidebar once the form went out", async () => {
  const { core, user, sidebar } = await launch([queued("Kelpie Pay", "captcha")]);
  await board(user, sidebar);
  expect(sidebar.getByText("Needs you").textContent).toBe("Needs you1");
  const { card } = application("Engineer at Kelpie Pay", "Kelpie Pay", "applied");
  core.answers.set("applications.list", { applications: [card] });
  const event: Event = { type: "operation.changed", id: "op-1", kind: "apply", state: "succeeded", progress: null, progress_note: null, error_code: null };
  await emit(eventChannel, event);
  await waitFor(() => expect(sidebar.queryByText("Needs you")).toBeNull());
  expect(sidebar.getByRole("button", { name: "Kelpie Pay: Sent Nov 28" })).toBeTruthy();
  expect(screen.queryByText("Stopped at a CAPTCHA")).toBeNull();
});

test("a resume that waits for the AI provider says why in its row, as its form does", async () => {
  const writing = { resume: "writing", waits_for: { ...hold, reason: "credits_out", until: null, needs_user: true }, needs_user: true } as const;
  const { user, sidebar } = await launch([queued("Kelpie Pay", null, writing), queued("Harbour Co", null, { ...writing, stage: "applied", is_sent: true }), queued("Form Co", "filling", writing)]);
  const says = async (company: string) => (await sidebar.findByRole("button", { name: new RegExp(`^${company}:`) })).title.replace(company, "");
  expect(await says("Kelpie Pay")).toMatch(/^: Your credits at the AI provider ran out/);
  expect(await says("Harbour Co")).toBe(await says("Kelpie Pay"));
  expect(await says("Form Co")).toBe(await says("Kelpie Pay"));
  const column = await board(user, sidebar);
  const card = within(column.getByRole("button", { name: /Kelpie Pay/ }));
  expect(card.getByText(/^Your credits at the AI provider ran out/)).toBeTruthy();
  expect(card.queryByText("Writing the resume")).toBeNull();
});
