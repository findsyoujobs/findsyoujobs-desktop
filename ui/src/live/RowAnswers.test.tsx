/** @vitest-environment jsdom */
import { readdir, readFile } from "node:fs/promises";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type ApplicationCard, type ApplicationForm, type AskedQuestion, eventChannel, type FormRun, type FormState, type LivePage, type ResumeState, type RunStep, type RunSteps } from "../api/types";
import { violations } from "../tests/axe";
import { formOf, runOf } from "../tests/fake-applying";
import { fakeScreen } from "../tests/fake-live";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { hintOf } from "../tests/hints";
import { laidOut, pageNow } from "../tests/laid-out";
import { application } from "../tests/tracker";

const id = "Backend Engineer";
const going = { operation_id: "op-1", state: "running", waits_for: null } as const;
const page: LivePage = { id: 7, application_id: id, board: null, url: "https://boards.tideline.example/jobs/7", frames_a_second: 28, answers: { filled: 19, left: 2 }, is_taken: false, pause: "no" };
const run: FormRun = { id: "run-1", status: "waiting_for_user", code: "needs_answer", detail: "", final_url: "", evidence_from: null, evidence: "", folder: "/data/run-1", screenshots: 0, started_at: 1, submitted_at: null };
const written = {
  id: "doc-1", markdown: "# Asha Verma", html: "<h1>Asha Verma</h1>", changes: { added: [], moved_up: [], shortened: [], left_out: [] }, notes: [], guidance: "", model: "claude-haiku-5.5",
  cost_usd: null, created_at: 1, edited_at: null, is_out_of_date: false,
};

function question(label: string, more: Partial<AskedQuestion> = {}): AskedQuestion {
  return { key: label, label, kind: "text", options: [], answer: null, refused: null, is_open: true, draft: null, sends: [], ...more };
}

type Given = { card?: Partial<ApplicationCard>; form?: Partial<ApplicationForm>; steps?: RunStep[]; may_be_out?: boolean; pause?: RunSteps["pause"]; pages?: LivePage[]; width?: number };

async function launch({ card, form, steps = [], may_be_out = false, pause = null, pages = [], width = 1280 }: Given) {
  const made = application(id, "Tideline", "queued");
  const resume = { kind: "resume_written", from_stage: null, to_stage: null, made_by: "app", at: 1, mail: null, form: null, reply: null, answer: null } as const;
  const core = fakeCore({ applications: [{ ...made, history: [resume], card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false, resume: "ready", ...card } }, application("Data Engineer", "Nexwave")] });
  core.answers.set("apply.get", formOf(id, form));
  core.answers.set("operations.get", runOf("op-1", null));
  core.answers.set("apply.steps", { ended_at: form?.going ? null : 2, may_be_out, pause, steps });
  core.answers.set("documents.get", { application_id: id, writing: null, failed: null, refused: null, document: written });
  core.chats.know({ id, title: id, company: "Tideline" });
  core.live.hold(...pages);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay({ width });
  fakeScreen({ width: 676, height: 540 });
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: /^Tideline:/ }));
  await screen.findByRole("heading", { name: id });
  return { core, user };
}

function asks(...questions: AskedQuestion[]): Given {
  return { card: { form: "questions", open_questions: questions.length }, form: { runs: [run], questions } };
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

/** A run on the last page of its form, with the press on Submit ahead. */
function filling(more: Partial<LivePage> = {}): Given {
  const fields = [{ section: "", label: "Why us?", answer: "", source: null, state: "writing", filled_at: null } as const];
  const steps: RunStep[] = [
    { kind: "page", state: "now", at: 1, page: 1, fields },
    { kind: "submit", state: "planned", at: null, page: null, fields: [] },
  ];
  return { card: { form: "filling" }, form: { going }, steps, pages: [{ ...page, ...more }] };
}

async function questions() {
  return within(await screen.findByRole("form", { name: "What forms asked you" }));
}

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

test("the questions of a form are answered in the step that waits, with 1 button for all of them", async () => {
  const { core, user } = await launch(asks(
    question("Notice period?"),
    question("Do you have relatives here?", { kind: "choice", options: ["Yes", "No"] }),
    question("Which office?", { kind: "choice", options: ["Pune", "Bengaluru", "Mumbai", "Hyderabad"] }),
    question("Which of these do you use?", { kind: "choices", options: ["Go", "Kafka", "Rust"] }),
    question("First day?", { kind: "date" }),
  ));
  const form = await questions();
  expect(screen.getByText("Only you know these: 5").closest("li")?.getAttribute("aria-current")).toBe("step");
  expect(screen.queryByRole("button", { name: "Answer 5 questions" })).toBeNull();
  expect(form.getAllByRole("radio").map((one) => (one as HTMLInputElement).value)).toEqual(["Yes", "No"]);
  expect(form.getAllByRole("button").map((one) => one.textContent)).toEqual(["Save and continue"]);
  expect(await violations()).toEqual([]);

  await user.type(form.getByRole("textbox", { name: "Notice period?" }), "30 days");
  await user.click(form.getByRole("radio", { name: "No" }));
  await user.selectOptions(form.getByRole("combobox", { name: "Which office?" }), "Mumbai");
  await user.click(form.getByRole("checkbox", { name: "Rust" }));
  await user.click(form.getByRole("checkbox", { name: "Go" }));
  await user.click(form.getByRole("button", { name: "Save and continue" }));
  expect(sent(core, "applicant.answer"), "1 answer is missing").toEqual([]);
  await user.type(form.getByLabelText("First day?"), "2027-02-01");
  await user.click(form.getByRole("button", { name: "Save and continue" }));
  await waitFor(() => expect(sent(core, "applicant.answer")).toEqual([
    { key: "Notice period?", answer: "30 days" },
    { key: "Do you have relatives here?", answer: "No" },
    { key: "Which office?", answer: "Mumbai" },
    { key: "Which of these do you use?", answer: "Go\nRust" },
    { key: "First day?", answer: "2027-02-01" },
  ]));
  expect(core.reported).toEqual([]);
});

test("an answer of spaces alone is no answer", async () => {
  const { core, user } = await launch(asks(question("Notice period?")));
  const form = await questions();
  await user.type(form.getByRole("textbox"), "   ");
  await user.click(form.getByRole("button", { name: "Save and continue" }));
  expect(sent(core, "applicant.answer")).toEqual([]);
});

test("a question shows the answer that the form refused and why, and an answered one is not asked again", async () => {
  await launch(asks(
    question("First day?", { refused: { answer: "Soon", error: "Enter a date." } }),
    question("Which office?", { answer: "Pune", is_open: false }),
  ));
  const form = await questions();
  const box = form.getByRole("textbox", { name: "First day?", description: "Enter a date." }) as HTMLTextAreaElement;
  expect([box.value, box.getAttribute("aria-invalid")]).toEqual(["Soon", "true"]);
  expect(form.getAllByRole("textbox")).toHaveLength(1);
});

test("the step names the other employers whose form goes out with the last answer", async () => {
  await launch(asks(question("Notice period?", { sends: ["Tideline", "Nexwave"] })));
  const form = await questions();
  expect(form.getByText("Saving an answer also sends your application to Nexwave.")).toBeTruthy();
  expect(hintOf(form.getByRole("button", { name: "Save and continue" }))).toBe("Every later form gets these answers too. After the last one, the app fills in and sends the form by itself.");
});

test("an answer that the app could not save says so, and the words stay", async () => {
  const { core, user } = await launch(asks(question("Notice period?")));
  const form = await questions();
  core.refusals.set("applicant.answer", { code: "database_unavailable", detail: "the disk is full" });
  await user.type(form.getByRole("textbox"), "30 days");
  await user.click(form.getByRole("button", { name: "Save and continue" }));
  expect(await screen.findByRole("alert")).toBeTruthy();
  expect((form.getByRole("textbox") as HTMLTextAreaElement).value).toBe("30 days");
});

test("what the candidate typed is still there after another row, another screen and a new window, and goes in no form before the button", async () => {
  const half = [question("Notice period?"), question("Do you have relatives here?", { kind: "choice", options: ["Yes", "No"] }), question("Which of these do you use?", { kind: "choices", options: ["Go", "Kafka", "Rust"] })];
  const { core, user } = await launch(asks(...half));
  const form = await questions();
  await user.type(form.getByRole("textbox"), "30 da");
  await user.click(form.getByRole("radio", { name: "No" }));
  await user.click(form.getByRole("checkbox", { name: "Rust" }));
  await user.click(form.getByRole("checkbox", { name: "Go" }));
  const words = ["30 da", "No", "Go\nRust"];
  const kept = () => half.map(({ key }) => (sent(core, "applicant.draft") as { key: string; draft: string }[]).filter((one) => one.key === key).at(-1)?.draft);
  await waitFor(() => expect(kept()).toEqual(words));
  const given = asks(...half.map((one, at) => ({ ...one, draft: words[at] ?? null })));
  core.answers.set("apply.get", formOf(id, given.form));

  async function shows(): Promise<unknown[]> {
    const now = await questions();
    return [(now.getByRole("textbox") as HTMLTextAreaElement).value, ...[...now.getAllByRole("radio"), ...now.getAllByRole("checkbox")].filter((one) => (one as HTMLInputElement).checked).map((one) => (one as HTMLInputElement).value)];
  }
  const all = ["30 da", "No", "Go", "Rust"];
  await user.click(screen.getByRole("button", { name: /^Nexwave:/ }));
  await screen.findByRole("heading", { name: "Data Engineer" });
  await user.click(screen.getByRole("button", { name: /^Tideline:/ }));
  await screen.findByRole("heading", { name: id });
  expect(await shows()).toEqual(all);
  await user.click(screen.getByRole("button", { name: "Discover" }));
  await user.click(screen.getByRole("button", { name: /^Tideline:/ }));
  expect(await shows()).toEqual(all);
  expect(sent(core, "applicant.answer")).toEqual([]);

  document.body.replaceChildren();
  const next = await launch(given);
  expect(await shows()).toEqual(all);
  await next.user.click((await questions()).getByRole("button", { name: "Save and continue" }));
  await waitFor(() => expect(sent(next.core, "applicant.answer").map((one) => (one as { answer: string }).answer)).toEqual(words));
});

test("an answer in the card keeps what the candidate typed for the other question in the row", async () => {
  const { core, user } = await launch(asks(question("Notice period?"), question("Who sent you?")));
  const form = await questions();
  await user.type(form.getByRole("textbox", { name: "Who sent you?" }), "Ash");
  await user.click(screen.getByRole("button", { name: "More" }));
  await user.click(await screen.findByRole("button", { name: /^Open the application/ }));
  const card = within(await screen.findByRole("dialog"));
  const other = (await card.findByRole("textbox", { name: "Who sent you?" })) as HTMLInputElement;
  expect(other.value).toBe("Ash");
  core.answers.set("apply.get", formOf(id, { runs: [run], questions: [question("Notice period?", { answer: "30 days", is_open: false }), question("Who sent you?", { draft: "Ash" })] }));
  await user.type(card.getByRole("textbox", { name: "Notice period?" }), "30 days");
  await user.click(card.getByRole("button", { name: "Save, Notice period?" }));
  await waitFor(() => expect(sent(core, "applicant.answer")).toEqual([{ key: "Notice period?", answer: "30 days" }]));
  await user.click(card.getByRole("button", { name: "Close" }));
  await user.click(screen.getByRole("button", { name: /^Tideline:/ }));
  const left = await questions();
  expect((left.getByRole("textbox", { name: "Who sent you?" }) as HTMLTextAreaElement).value).toBe("Ash");
});

test("a half typed answer that the app could not keep says so, stays in its field, and Try again keeps it", async () => {
  const { core, user } = await launch(asks(question("Notice period?")));
  const form = await questions();
  core.refusals.set("applicant.draft", { code: "database_unavailable", detail: "the disk is full" });
  await user.type(form.getByRole("textbox"), "30");
  const failure = within(await screen.findByRole("alert"));
  expect((form.getByRole("textbox") as HTMLTextAreaElement).value).toBe("30");
  core.refusals.clear();
  core.sent.length = 0;
  await user.click(failure.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(sent(core, "applicant.draft")).toEqual([{ key: "Notice period?", draft: "30" }]));
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test.each([["Yes, they have it", true], ["No, it did not arrive", false]])("a row that asks if the form was sent takes %s in its step, with no window", async (answer, sent_) => {
  const { core, user } = await launch({ card: { form: "unconfirmed", needs_user: true }, form: { runs: [{ ...run, status: "unconfirmed", code: "submit_unconfirmed" }] } });
  await user.click(await screen.findByRole("button", { name: /Was it sent\? Tell the app$/ }));
  await user.click(within(screen.getByRole("main")).getByRole("button", { name: answer }));
  expect(sent(core, "apply.settle")).toEqual([{ run_id: "run-1", sent: sent_ }]);
  expect([screen.queryByRole("dialog"), screen.queryByRole("button", { name: "Tell the app" })]).toEqual([null, null]);
});

type Ends = [form: FormState, run: Partial<FormRun>, resume: ResumeState];

test.each<Ends>([
  ["not_sent", { status: "failed", code: "form_not_found" }, "ready"],
  ["stopped", { status: "cancelled", code: "cancelled" }, "ready"],
  ["tested", { status: "failed", code: "stopped_before_submit" }, "ready"],
  ["answered", {}, "out_of_date"],
])("a form that is %s goes out from its step, which first says what goes out and to whom", async (form, ended, resume) => {
  const { core, user } = await launch({ card: { form, resume, needs_user: true }, form: { runs: [{ ...run, ...ended }] } });
  const steps = within(screen.getByRole("list"));
  await user.click(await steps.findByRole("button", { name: /^(Try again|Review and send|Send it now)$/ }));
  const review = within(steps.getByRole("region", { name: "Send this application?" }));
  expect(review.getByText("Backend Engineer · Tideline")).toBeTruthy();
  expect(review.queryByRole("button", { name: "Write it again" }) !== null).toBe(resume === "out_of_date");
  expect(await violations()).toEqual([]);
  await user.click(review.getByRole("button", { name: "Cancel" }));
  expect(steps.queryByRole("region", { name: "Send this application?" })).toBeNull();
  expect(sent(core, "apply.start")).toEqual([]);
  await user.click(steps.getByRole("button", { name: /^(Try again|Review and send|Send it now)$/ }));
  await user.click(steps.getByRole("button", { name: "Send to Tideline" }));
  await waitFor(() => expect(sent(core, "apply.start")).toEqual([{ id }]));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a form with every answer goes out with 1 press in its step", async () => {
  const { core, user } = await launch({ card: { form: "answered", needs_user: true }, form: { runs: [run] } });
  await user.click(await screen.findByRole("button", { name: "Send it now" }));
  await waitFor(() => expect(sent(core, "apply.start")).toEqual([{ id }]));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a posting that closed goes away from its step", async () => {
  const { core, user } = await launch({ card: { form: "closed", needs_user: true }, form: { runs: [{ ...run, status: "failed", code: "posting_closed" }] } });
  await user.click(within(await screen.findByRole("list")).getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(sent(core, "applications.remove")).toEqual([{ id }]));
});

test.each<FormState>(["captcha", "email_code", "account", "file"])("a form that stopped at %s opens in the browser of the candidate from its step, and they say there that they sent it", async (form) => {
  const { core, user } = await launch({ card: { form, needs_user: true }, form: { runs: [{ ...run, status: "blocked", code: "captcha_shown", final_url: "https://boards.tideline.example/jobs/7" }] } });
  const steps = within(await screen.findByRole("list"));
  await user.click(steps.getByRole("button", { name: "Finish it yourself" }));
  await waitFor(() => expect(sent(core, "app.open_external")).toEqual([{ url: "https://boards.tideline.example/jobs/7" }]));
  await user.click(steps.getByRole("button", { name: "I sent it myself" }));
  await waitFor(() => expect(sent(core, "applications.move")).toEqual([{ id, stage: "applied" }]));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a form that the app must not open again says why in its step", async () => {
  await launch({ card: { form: "not_sent", needs_user: true }, form: { refused: "already_sent", runs: [{ ...run, status: "failed", code: "form_not_found" }] } });
  const steps = within(await screen.findByRole("list"));
  expect(steps.queryByRole("button", { name: "Try again" })).toBeNull();
  expect(steps.getByText("This application went out already, or may have.")).toBeTruthy();
});

test("a resume that the app did not write is written from its step, with what the candidate asked for before", async () => {
  const { core, user } = await launch({ card: { resume: "not_written", needs_user: true } });
  core.answers.set("documents.get", { application_id: id, writing: null, refused: null, document: null, failed: { state: "failed", code: "gate_failed", guidance: "Lead with Kafka.", findings: [{ code: "own_words", text: "a team of 8" }] } });
  core.answers.set("documents.generate", { application_id: id, writing: { operation_id: "op-2", waits_for: null }, refused: null, document: null, failed: null });
  const steps = within(await screen.findByRole("list"));
  await user.click(steps.getByRole("button", { name: "Write it" }));
  const form = within(await steps.findByRole("form", { name: "Write it" }));
  expect(steps.getByText("The app did not write the resume")).toBeTruthy();
  const words = form.getByRole("textbox", { name: "What should this version do differently?" }) as HTMLTextAreaElement;
  expect(words.value).toBe("Lead with Kafka.");
  expect(await violations()).toEqual([]);
  await user.click(form.getByRole("button", { name: "Write it" }));
  await waitFor(() => expect(sent(core, "documents.generate")).toEqual([{ application_id: id, guidance: "Lead with Kafka." }]));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("what a button opens in its step comes onto the screen with its own buttons", async () => {
  const { core, user } = await launch({ card: { form: "not_sent", resume: "out_of_date", needs_user: true }, form: { runs: [{ ...run, status: "failed", code: "form_not_found" }] } });
  core.answers.set("documents.get", { application_id: id, writing: null, failed: null, refused: null, document: { ...written, is_out_of_date: true } });
  const steps = within(await screen.findByRole("list"));
  const again = steps.getByRole("button", { name: "Try again" });
  const scrolled = vi.spyOn(HTMLElement.prototype, "scrollIntoView");
  await user.click(again);
  const sheet = steps.getByRole("region", { name: "Send this application?" });
  expect(scrolled.mock.contexts.slice(-2), "the end of a sheet that is higher than the list comes last").toEqual([sheet, within(sheet).getByRole("button", { name: /^Send to/ })]);
  await user.click(steps.getByRole("button", { name: "Write it again" }));
  const guidance = await steps.findByRole("form", { name: "Write it again" });
  expect(scrolled.mock.contexts.slice(-2)).toEqual([guidance.parentElement, within(guidance).getByRole("button", { name: "Write it" })]);
});

test("an old resume is written again from the step that sends the form, and the step shuts with the row", async () => {
  const { core, user } = await launch({ card: { form: "not_sent", resume: "out_of_date", needs_user: true }, form: { runs: [{ ...run, status: "failed", code: "form_not_found" }] } });
  core.answers.set("documents.get", { application_id: id, writing: null, failed: null, refused: null, document: { ...written, edited_at: 5, is_out_of_date: true } });
  const steps = within(await screen.findByRole("list"));
  await user.click(steps.getByRole("button", { name: "Try again" }));
  await user.click(steps.getByRole("button", { name: "Write it again" }));
  const form = within(await steps.findByRole("form", { name: "Write it again" }));
  expect(form.getByText("Your edits don't carry over to the new version.")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Applications" }));
  expect(await screen.findByText(/in progress/)).toBeTruthy();
  expect(screen.queryByRole("dialog"), "nothing of the step stands over the next screen").toBeNull();
  await user.click(screen.getByRole("button", { name: new RegExp(`^${id}`) }));
  await screen.findByRole("dialog", { name: "Application" });
  expect(screen.queryByRole("dialog", { name: "Send this application?" })).toBeNull();
});

test("the resume opens in place of the live page, and the page comes back", async () => {
  const { core, user } = await launch(filling());
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
  await user.click(screen.getByRole("button", { name: "Read it" }));
  expect(await screen.findByRole("heading", { name: "Asha Verma" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Read it" })).toBeNull();
  await waitFor(() => expect(core.live.shown(), "the core makes no pictures that nobody sees").toBeUndefined());
  await user.click(screen.getByRole("button", { name: "Back to the page" }));
  await waitFor(() => expect(core.live.shown()?.page).toBe(7));
  expect(screen.queryByRole("heading", { name: "Asha Verma" })).toBeNull();
});

test("a resume that does not open says so, and Try again opens it", async () => {
  const { core, user } = await launch(filling());
  core.refusals.set("documents.get", { code: "database_unavailable", detail: "the disk is full" });
  await user.click(await screen.findByRole("button", { name: "Read it" }));
  const failure = within(await screen.findByRole("alert"));
  core.refusals.clear();
  await user.click(failure.getByRole("button", { name: "Try again" }));
  expect(await screen.findByRole("heading", { name: "Asha Verma" })).toBeTruthy();
});

test("the candidate asks for a pause before Submit, and takes it back", async () => {
  const { core, user } = await launch(filling());
  const pause = await screen.findByRole("button", { name: "Pause here" });
  expect(hintOf(pause)).toBe("The app stops before this step and waits for you");
  await user.click(pause);
  expect(await screen.findByText("The app stops here and waits for you.")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Don't pause" }));
  await screen.findByRole("button", { name: "Pause here" });
  expect(sent(core, "apply.pause")).toEqual([{ id, is_on: true }, { id, is_on: false }]);
});

test("at the pause the step waits for the candidate, who may leave the row and then lets the app press Submit", async () => {
  const given = filling({ pause: "reached", is_taken: true, answers: { filled: 21, left: 0 } });
  const { core, user } = await launch({ ...given, card: { ...given.card, run_wants: "look", needs_user: true } });
  expect(screen.getByRole("button", { name: "Tideline: Ready for Submit" }).closest("details")?.textContent).toContain("Needs you");
  expect(await screen.findByText("The form is full. Check it, and the app presses Submit when you say so.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Hand back" })).toBeNull();
  expect(screen.getByRole("button", { name: "Read it" })).toBeTruthy();
  expect(await violations()).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Discover" }));
  await user.click(screen.getByRole("button", { name: /^Tideline:/ }));
  expect(sent(core, "browser.hand_back"), "nothing goes out because the candidate looked elsewhere").toEqual([]);
  await user.click(await screen.findByRole("button", { name: "Press Submit" }));
  await waitFor(() => expect(sent(core, "browser.hand_back")).toEqual([{ page: 7 }]));
});

test("a candidate who pressed Submit in the page during the pause hands the page back above it", async () => {
  const given = filling({ pause: "reached", is_taken: true, answers: { filled: 21, left: 0 } });
  const steps: RunStep[] = [
    { kind: "page", state: "waiting", at: 1, page: 1, fields: [] },
    { kind: "taken", state: "waiting", at: 2, page: null, fields: [] },
  ];
  const { core, user } = await launch({ ...given, steps, may_be_out: true, card: { ...given.card, run_wants: "look", needs_user: true } });
  const back = await screen.findByRole("button", { name: "Hand back" });
  expect(screen.queryByText(/the app presses Submit when you say so/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Press Submit" })).toBeNull();
  await user.click(back);
  await waitFor(() => expect(sent(core, "browser.hand_back")).toEqual([{ page: 7 }]));
});

test("while the form asks its questions, the pause still stands on Press Submit, and the candidate can take it back", async () => {
  const { core, user } = await launch({ ...asks(question("Notice period?")), pause: "asked" });
  await questions();
  expect(screen.getByText("The app stops here and waits for you.").closest("li")?.textContent).toContain("Press Submit");
  core.answers.set("apply.steps", { ended_at: 2, may_be_out: false, pause: null, steps: [] });
  await user.click(screen.getByRole("button", { name: "Don't pause" }));
  await emit(eventChannel, { type: "browser.pages_changed" });
  await screen.findByRole("button", { name: "Pause here" });
  expect(sent(core, "apply.pause")).toEqual([{ id, is_on: false }]);
});

test("a form whose page the candidate had when it closed says so at the pause", async () => {
  const given = filling({ pause: "reached", is_taken: true, answers: { filled: 21, left: 0 } });
  await launch({ ...given, pause: "had_page", card: { ...given.card, run_wants: "look", needs_user: true } });
  expect(await screen.findByText("You had the page when it closed. Check it, then press Submit.")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Press Submit" })).toBeTruthy();
});

test("a pause that begins gives the focus to its step, so that no key presses Submit", async () => {
  const given = filling();
  const { core, user } = await launch(given);
  const button = await screen.findByRole("button", { name: "Pause here" });
  button.focus();
  await user.keyboard("{Enter}");
  core.answers.set("apply.steps", { ended_at: null, may_be_out: false, pause: "asked", steps: given.steps ?? [] });
  core.live.hold({ ...page, pause: "reached", is_taken: true });
  await emit(eventChannel, { type: "browser.pages_changed" });
  const submit = await screen.findByRole("button", { name: "Press Submit" });
  expect(document.activeElement).toBe(submit.closest("li"));
  await user.keyboard("{Enter}");
  expect(sent(core, "browser.hand_back")).toEqual([]);
});

test("the keyboard alone finds Pause here", async () => {
  await launch(filling());
  await screen.findByRole("button", { name: "Pause here" });
  const seen = await laidOut(new Map([["en", { width: 1280, height: 800, html: pageNow() }]]), (page) => {
    const button = [...page.querySelectorAll("button")].find((one) => one.textContent === "Pause here") as HTMLButtonElement;
    button.style.transition = "none";
    const before = getComputedStyle(button).opacity;
    button.focus();
    return [before, getComputedStyle(button).opacity];
  });
  expect(seen.get("en")).toEqual(["0", "1"]);
});

test("a form that may be out offers no pause and no stop, whatever the run planned", async () => {
  const given = filling();
  await launch({ ...given, may_be_out: true });
  await screen.findByText("Press Submit");
  expect(screen.queryByRole("button", { name: "Pause here" })).toBeNull();
});

test("after the press of the app no stop is offered, also before the window hears what the run does", async () => {
  const given = filling();
  await launch({ ...given, steps: [...(given.steps ?? []).slice(0, 1), { kind: "pressed", state: "now", at: 2, page: null, fields: [] }] });
  await screen.findByText("Pressed Submit");
  expect(screen.queryByRole("button", { name: "Stop this application" })).toBeNull();
});

test("the resume of 1 row never stands in the next one", async () => {
  const { core, user } = await launch(filling());
  await user.click(await screen.findByRole("button", { name: "Read it" }));
  await screen.findByRole("button", { name: "Back to the page" });
  await user.click(screen.getByRole("button", { name: /^Nexwave:/ }));
  await screen.findByRole("heading", { name: "Data Engineer" });
  expect(screen.queryByRole("button", { name: "Back to the page" })).toBeNull();
  expect(core.reported).toEqual([]);
});

test("a run that stops before Submit by itself offers no pause", async () => {
  const given = filling();
  await launch({ ...given, steps: given.steps?.map((one) => (one.kind === "submit" ? { ...one, kind: "stop_before_submit" } : one)) ?? [] });
  expect(await screen.findByText("Stop before Submit")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Pause here" })).toBeNull();
});

test("the notes of an application are beside its steps, and the app saves them", async () => {
  const { core, user } = await launch({});
  await user.click(screen.getByText("Your notes"));
  await user.type(screen.getByRole("textbox", { name: "Your notes" }), "Asha knows the team");
  await waitFor(() => expect(sent(core, "applications.update").at(-1)).toEqual({ id, notes: "Asha knows the team" }));
});

test("a message to Casey goes to the chat about this job and opens it, and no bubble stands over the row", async () => {
  const { core, user } = await launch(asks(question("Notice period?")));
  const field = await screen.findByRole("textbox", { name: "Message Casey" });
  expect(field.getAttribute("placeholder")).toBe("Ask Casey about these questions");
  expect(screen.getAllByRole("button", { name: "Open Casey" })).toHaveLength(1);
  await user.click(screen.getByRole("button", { name: "Send to Casey" }));
  expect(sent(core, "chats.send"), "there are no words yet").toEqual([]);
  await user.type(field, "What is my notice period?{Enter}");
  expect(await screen.findByRole("dialog", { name: "Casey" })).toBeTruthy();
  expect(sent(core, "chats.new")).toEqual([{ job_id: id }]);
  expect(sent(core, "chats.send")).toMatchObject([{ text: "What is my notice period?", sees: { application_id: id } }]);
  await waitFor(() => expect((field as HTMLInputElement).value).toBe(""));
});

test.each([
  ["Tell Casey what to change", false, { filled: 3, left: 18 }],
  ["Ask Casey about this application", false, null],
  ["Ask Casey about this application", true, { filled: 21, left: 0 }],
] as const)("the field says %s with a form that may be out: %s, and its answers: %o", async (words, may_be_out, answers) => {
  await launch({ ...filling({ answers }), may_be_out });
  const field = await screen.findByRole("textbox", { name: "Message Casey" });
  await waitFor(() => expect(field.getAttribute("placeholder")).toBe(words));
});

test("a message that did not go to Casey stays in the field", async () => {
  const { core, user } = await launch({});
  core.refusals.set("chats.send", { code: "database_unavailable", detail: "the disk is full" });
  const field = await screen.findByRole("textbox", { name: "Message Casey" });
  await user.type(field, "Why this job?{Enter}");
  await waitFor(() => expect(sent(core, "chats.send")).toHaveLength(1));
  await waitFor(() => expect(core.reported.length).toBeGreaterThan(0));
  expect((field as HTMLInputElement).value).toBe("Why this job?");
});

test("another row starts with its own empty field, and half a message is still there on the way back", async () => {
  const { user } = await launch({});
  await user.type(await screen.findByRole("textbox", { name: "Message Casey" }), "Half a sentence");
  await user.click(screen.getByRole("button", { name: /^Nexwave:/ }));
  await screen.findByRole("heading", { name: "Data Engineer" });
  expect((screen.getByRole("textbox", { name: "Message Casey" }) as HTMLInputElement).value).toBe("");
  expect(await screen.findByRole("heading", { name: "Asha Verma" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: /^Tideline:/ }));
  await screen.findByRole("heading", { name: id });
  expect((screen.getByRole("textbox", { name: "Message Casey" }) as HTMLInputElement).value).toBe("Half a sentence");
});

test("the field shows all of its words in each language in the narrow window", async () => {
  await launch({ width: 1024 });
  const folder = `${import.meta.dirname}/../i18n/locales`;
  const files = (await readdir(folder)).filter((name) => name.endsWith(".json"));
  const words = await Promise.all(files.map(async (name) => {
    const { row } = JSON.parse(await readFile(`${folder}/${name}`, "utf8"));
    return [row.ask_questions, row.ask_change, row.ask_about] as string[];
  }));
  const html = `${pageNow()}<template data-words='${JSON.stringify(words.flat()).replaceAll("'", "&#39;")}'></template>`;
  const cut = await laidOut(new Map([["narrow", { width: 1024, height: 680, html }]]), (page) => {
    const field = page.querySelector("main form input") as HTMLInputElement;
    const ruler = page.body.appendChild(page.createElement("span"));
    const { font, letterSpacing } = getComputedStyle(field, "::placeholder");
    Object.assign(ruler.style, { font, letterSpacing, position: "absolute", whiteSpace: "pre" });
    const said = JSON.parse((page.querySelector("template") as HTMLElement).dataset["words"] ?? "[]") as string[];
    return said.flatMap((one) => {
      ruler.textContent = one;
      const over = Math.ceil(ruler.getBoundingClientRect().width - field.clientWidth);
      return over > 0 ? [`${one}: ${over} px`] : [];
    });
  });
  expect(words).toHaveLength(13);
  expect(cut.get("narrow")).toEqual([]);
});

test("a step taller than the list stands 16 px under the header once the app brings it into view", async () => {
  await launch(asks(...Array.from({ length: 12 }, (_, at) => question(`Question ${at}?`))));
  await questions();
  const gap = await laidOut(new Map([["en", { width: 1280, height: 800, html: pageNow() }]]), (page) => {
    const row = page.querySelector("li[aria-current]") as Element;
    row.scrollIntoView({ block: "nearest" });
    return row.getBoundingClientRect().top - (row.closest(".scroll-pane") as Element).getBoundingClientRect().top;
  });
  expect(gap.get("en")).toBeCloseTo(16, 0);
});

test.each([["questions", 0], ["stopped", 1]] as const)("for a form with the state %s, %i dotted line leads to Press Submit", async (state, dotted) => {
  await launch(state === "questions" ? asks(question("Notice period?")) : { card: { form: state }, form: { runs: [{ ...run, status: "cancelled", code: "cancelled" }] } });
  await waitFor(() => expect(screen.getByText("Press Submit")).toBeTruthy());
  expect(document.querySelectorAll("main ol .border-dotted")).toHaveLength(dotted);
});
