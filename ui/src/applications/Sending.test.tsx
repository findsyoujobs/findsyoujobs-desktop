/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { EventOf } from "../api/client";
import { type Application, type ApplicationCard, type ApplicationForm, type AskedQuestion, eventChannel, type FormRun, type MailboxStatus, type MailSignal } from "../api/types";
import { hintOf } from "../tests/hints";
import { violations } from "../tests/axe";
import { codeOf, formOf } from "../tests/fake-applying";
import { mail } from "../tests/fake-mail";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { payers, pays } from "../tests/payers";
import { application } from "../tests/tracker";

const id = "Backend Engineer";
const going = { operation_id: "op-1", state: "running", waits_for: null } as const;

function discovered(card: Partial<ApplicationCard> = {}): Application {
  const made = application(id, "Tideline", "queued");
  return { ...made, card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false, score: 86, resume: "ready", ...card } };
}

function run(more: Partial<FormRun> = {}): FormRun {
  return {
    id: "run-1",
    status: "submitted",
    code: null,
    detail: "",
    final_url: "https://tideline.example/thanks",
    evidence_from: "page",
    evidence: "Thank you for applying.",
    folder: "/data/apply_runs/run-1",
    screenshots: 1,
    started_at: 1,
    submitted_at: 2,
    ...more,
  };
}

function question(more: Partial<AskedQuestion> = {}): AskedQuestion {
  return { key: "licence", label: "What is your driving licence number?", kind: "text", options: [], answer: null, refused: null, is_open: more.answer == null, sends: [], ...more };
}

function waiting(...questions: AskedQuestion[]): Partial<ApplicationForm> {
  return { runs: [run({ status: "waiting_for_user", code: "needs_answer", detail: "What is your driving licence number?", evidence: "" })], questions };
}

async function launch(form: Partial<ApplicationForm> = {}, core: FakeCore = fakeCore({ applications: [discovered()] })) {
  core.answers.set("apply.get", formOf(id, form));
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: /^Applications/ }));
  await user.click(await screen.findByRole("button", { name: /Backend Engineer/ }));
  const section = await screen.findByRole("region", { name: "The employer's form" });
  await waitFor(() => expect(section.getAttribute("aria-busy")).toBe("false"));
  return { core, user, form: within(section) };
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function heard(more: Partial<EventOf<"operation.changed">>): Promise<void> {
  const event: EventOf<"operation.changed"> = { type: "operation.changed", id: "op-1", kind: "apply", state: "running", progress: null, progress_note: null, error_code: null, ...more };
  return emit(eventChannel, event);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

async function review(user: ReturnType<typeof userEvent.setup>, form: ReturnType<typeof within>) {
  await user.click(form.getByRole("button", { name: "Review and send" }));
  return within(await screen.findByRole("dialog", { name: "Send this application?" }));
}

test("before anything goes out, the app names what it sends and to whom, and Cancel sends nothing", async () => {
  const { core, user, form } = await launch();
  const dialog = await review(user, form);
  expect(dialog.getByText("To").nextElementSibling).toBe(dialog.getByText("Backend Engineer · Tideline"));
  expect(dialog.getByText("tideline.example")).toBeDefined();
  expect(dialog.getByText("What goes out").nextElementSibling?.textContent).toContain("Your tailored resume");
  expect(dialog.getByText(/After that, nobody can take it back/)).toBeTruthy();
  expect(dialog.queryByText(/You changed My resume/)).toBeNull();
  expect(await violations()).toEqual([]);
  await user.click(dialog.getByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Send this application?" })).toBeNull());
  expect(sent(core, "apply.start")).toEqual([]);
});

test("a double click on the button that sends starts the form once", async () => {
  const { core, user, form } = await launch();
  const dialog = await review(user, form);
  await user.dblClick(dialog.getByRole("button", { name: "Send to Tideline" }));
  await waitFor(() => expect(sent(core, "apply.start")).toEqual([{ id }]));
});

test("a resume older than My resume says so beside the button that sends, with the way to a new one", async () => {
  const { user, form, core } = await launch({}, fakeCore({ applications: [discovered({ resume: "out_of_date" })] }));
  const dialog = await review(user, form);
  expect(dialog.getByText("You changed My resume after the app wrote this one. Write it again to use the change.")).toBeTruthy();
  await user.click(dialog.getByRole("button", { name: "Write it again" }));
  expect(await screen.findByRole("dialog", { name: "Tailored resume" })).toBeTruthy();
  expect(sent(core, "apply.start")).toEqual([]);
});

test("a rejected application offers nothing that sends, and says what to do first", async () => {
  const { form } = await launch({ refused: "application_rejected" }, fakeCore({ applications: [discovered({ stage: "rejected" })] }));
  expect(form.getByText("This application stands in Rejected, so the app does not send it. Move it to Queued first.")).toBeTruthy();
  expect(form.queryByRole("button")).toBeNull();
});

test("Send starts the form, the screen says each step, and the page's own words prove the end", async () => {
  const { core, user, form } = await launch();
  expect(form.getByText("The app has not opened it yet.")).toBeTruthy();
  core.answers.set("apply.start", formOf(id, { going }));
  core.answers.set("apply.get", formOf(id, { going }));
  const dialog = await review(user, form);
  await user.click(dialog.getByRole("button", { name: "Send to Tideline" }));
  expect(sent(core, "apply.start")).toEqual([{ id }]);
  expect(await form.findByText("It starts soon.")).toBeTruthy();
  expect(form.queryByRole("button", { name: "Review and send" })).toBeNull();
  await heard({ progress: 0, progress_note: "chrome" });
  expect(await form.findByText("Google Chrome is starting. The first start can take a minute.")).toBeTruthy();
  await heard({ progress: 0.3, progress_note: "filling" });
  expect(await form.findByText("The app fills the form.")).toBeTruthy();
  await heard({ id: "op-2", progress: 0.9, progress_note: "sending" });
  expect(form.getByText("The app fills the form.")).toBeTruthy();
  await heard({ progress: 0.3, progress_note: "captcha" });
  expect(await form.findByText("An image CAPTCHA stopped the form. Solve it in the live view and the app finishes.")).toBeTruthy();
  core.answers.set(
    "apply.get",
    formOf(id, {
      refused: "already_sent",
      runs: [run()],
      answers: [
        { section: "", label: "First name", required: true, source: "applicant", answer: "Asha", state: "filled" },
        { section: "Links", label: "Website", required: false, source: "left_empty", answer: "", state: "empty" },
      ],
    }),
  );
  await heard({ state: "succeeded" });
  expect(await form.findByText("Sent. The employer has it.")).toBeTruthy();
  expect(form.getByText("Thank you for applying.")).toBeTruthy();
  expect(form.queryByRole("button")).toBeNull();
  expect(form.queryByText("This application went out already, or may have.")).toBeNull();
  await user.click(form.getByText("What the app put in the form"));
  expect(form.getByText("First name").nextElementSibling?.textContent).toBe("AshaFrom your applicant details");
  expect(form.getByText("Links · Website").nextElementSibling?.textContent).toBe("Left empty");
  expect(form.getByText("/data/apply_runs/run-1")).toBeTruthy();
});

test("a form that waits for a mailed code asks for it once, and goes on when it is whole", async () => {
  const { core, user, form } = await launch({ going });
  core.answers.set("apply.get", formOf(id, { going, code: codeOf() }));
  await heard({ progress: 0.9, progress_note: "code" });
  const code = within(await form.findByRole("region", { name: "Your turn: the code from Tideline" }));
  expect(form.getByText("The form waits for a code from your email.")).toBeTruthy();
  expect(code.getByText("Tideline sent a code to asha@example.com at 9:08 AM. Type it below and the app finishes the form.")).toBeTruthy();
  expect(code.getByText("Nothing was sent to Tideline yet. The app keeps the page open until 9:28 AM.")).toBeTruthy();
  expect(await violations()).toEqual([]);
  const send = code.getByRole<HTMLButtonElement>("button", { name: "Send the code" });
  await user.type(code.getByRole("textbox", { name: "Type the code from Tideline" }), " hQ7r Tz2");
  expect(send.disabled).toBe(true);
  core.answers.set("apply.get", formOf(id, { going }));
  await user.type(code.getByRole("textbox"), "M{Enter}");
  expect(sent(core, "apply.code")).toEqual([{ id, code: "hQ7rTz2M" }]);
  await waitFor(() => expect(form.queryByRole("region")).toBeNull());
  await heard({ progress: 0.9, progress_note: "sending" });
  expect(await form.findByText("The app pressed submit and reads what the page says.")).toBeTruthy();
});

test("a code that the page refused is asked for again, with the page's words and an empty field", async () => {
  const { core, user, form } = await launch({ going, code: codeOf() });
  await user.type(form.getByRole("textbox"), "hQ7rTz2M");
  core.answers.set("apply.get", formOf(id, { going, code: codeOf({ refused: "This code is not right.", pressed_at: 1 }) }));
  await heard({ progress: 0.9, progress_note: "code" });
  expect(await form.findByText("This code is not right.")).toBeTruthy();
  expect(form.queryByText(/sent a code/)).toBeNull();
  expect(form.getByRole<HTMLInputElement>("textbox").value).toBe("");
});

test("the app reads the code from the mailbox itself, and asks for it only when none came", async () => {
  const read = codeOf();
  const { core, form } = await launch({ going, code: { ...read, mailbox: "reading", gives_up_at: read.pressed_at + 3 * 60_000 } });
  expect(form.getByText("Waiting for a code.").parentElement?.textContent).toBe("Waiting for a code. Sent to asha@example.com at 9:08:02 AM. The app gives up at 9:11:02 AM.");
  expect(form.queryByRole("textbox", { name: /code/ })).toBeNull();
  expect(await violations()).toEqual([]);
  core.answers.set("apply.get", formOf(id, { going, code: codeOf({ mailbox: "passed", mail_error: "mail_timeout" }) }));
  await heard({ progress: 0.9, progress_note: "code" });
  const code = within(await form.findByRole("region", { name: "Your turn: the code from Tideline" }));
  expect(code.getByText("The app got no code from your mailbox. No mail with a code or link came in time.")).toBeTruthy();
  expect(code.queryByRole("button", { name: "Connect your mailbox" })).toBeNull();
});

test("a code that did not reach the form says so, and the candidate can send it again", async () => {
  const { core, user, form } = await launch({ going, code: codeOf() });
  core.refusals.set("apply.code", { code: "store_failed", detail: "the disk is full" });
  await user.type(form.getByRole("textbox"), "hQ7rTz2M{Enter}");
  const alert = within(await form.findByRole("alert"));
  expect(alert.getByText("The code did not reach the form")).toBeTruthy();
  core.refusals.clear();
  core.answers.set("apply.get", formOf(id, { going }));
  await user.click(alert.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(form.queryByRole("textbox")).toBeNull());
});

test("Stop cancels the run", async () => {
  const { core, user, form } = await launch({ going });
  core.answers.set("apply.get", formOf(id, { runs: [run({ status: "cancelled", code: "cancelled", evidence: "" })] }));
  await user.click(form.getByRole("button", { name: "Stop" }));
  expect(await form.findByText("Not sent. You stopped it.")).toBeTruthy();
  expect(sent(core, "operations.cancel")).toEqual([{ id: "op-1" }]);
  expect(form.getByRole("button", { name: "Review and send" })).toBeTruthy();
});

test("the questions keep the order of the form, and after the last answer the screen says what the app does", async () => {
  const relative = question({ key: "relative", label: "Do you have a relative here?", options: ["Yes", "No"] });
  const { core, user, form } = await launch(waiting(question(), relative));
  expect(form.getByText("Not sent. The form asks something only you know.")).toBeTruthy();
  const order = () => within(form.getByRole("list", { name: "What forms asked you" })).getAllByRole("listitem").map((item) => item.querySelector("p")?.textContent);
  expect(order()).toEqual(["What is your driving licence number?", "Do you have a relative here?"]);
  expect(form.getByText("Questions to answer: 2. After the last one, the app fills in and sends the form by itself.")).toBeTruthy();
  await user.type(form.getByRole("textbox"), "MH12");
  core.answers.set("apply.get", formOf(id, waiting(question(), { ...relative, answer: "No", is_open: false })));
  await user.selectOptions(form.getByRole("combobox"), "No");
  expect(await form.findByText(/^Questions to answer: 1\./)).toBeTruthy();
  expect(order()).toEqual(["What is your driving licence number?", "Do you have a relative here?"]);
  await user.type(form.getByRole("textbox"), " 0001");
  core.answers.set("apply.get", formOf(id, { ...waiting(question({ answer: "MH12 0001" }), { ...relative, answer: "No", is_open: false }), going }));
  await user.click(form.getByRole("button", { name: "Save, What is your driving licence number?" }));
  expect(await form.findByText("It starts soon.")).toBeTruthy();
  expect(form.queryByRole("list", { name: "What forms asked you" })).toBeNull();
  expect(sent(core, "applicant.answer")).toEqual([
    { key: "relative", answer: "No" },
    { key: "licence", answer: "MH12 0001" },
  ]);
  expect(sent(core, "apply.start")).toEqual([]);
});

test("an answer that the form refused stands on its question with the words of the form, and the user can finish it by hand", async () => {
  const refused = question({ refused: { answer: "none", error: "Enter it as MH12 0001." } });
  const silent = question({ key: "kafka", label: "Kafka?", options: ["Yes", "No"], refused: { answer: "Almost", error: "" } });
  const { core, user, form } = await launch(waiting(refused, silent));
  const [first, second] = within(form.getByRole("list", { name: "What forms asked you" })).getAllByRole("listitem");
  expect(first?.textContent).toContain("The form did not take it: none");
  expect(first?.textContent).toContain("Enter it as MH12 0001.");
  expect(second?.textContent).toContain("The form did not take it: Almost");
  const text = form.getByRole<HTMLTextAreaElement>("textbox", { description: /The form did not take it: none/ });
  expect(text.value).toBe("none");
  expect(await violations()).toEqual([]);
  await user.click(form.getByRole("button", { name: "Finish it yourself" }));
  await waitFor(() => expect(sent(core, "app.open_external")).toEqual([{ url: "https://tideline.example/thanks" }]));
  expect(sent(core, "apply.take_over")).toEqual([{ id }]);
  await user.click(form.getByRole("button", { name: "I sent it myself" }));
  await waitFor(() => expect(sent(core, "applications.move")).toEqual([{ id, stage: "applied" }]));
});

test("a form that the user sent by hand asks nothing more and offers no second send", async () => {
  const byHand = waiting(question({ refused: { answer: "none", error: "" } }));
  const sentByHand = fakeCore({ applications: [discovered({ stage: "queued", is_sent: true, form: null })] });
  const { form } = await launch({ ...byHand, runs: [run({ status: "blocked", code: "captcha_shown" })] }, sentByHand);
  expect(form.getByRole("status").textContent).toBe("This application went out already, or may have.");
  expect(form.queryByRole("button")).toBeNull();
  expect(form.queryByText("What is your driving licence number?")).toBeNull();
});

test("an answer that the form refused stays in its field, and still counts as open", async () => {
  const text = question({ answer: "MH12", is_open: true, refused: { answer: "MH12", error: "" } });
  const list = question({ key: "shift", label: "Which shift?", options: ["Day", "Night"], answer: "Day", is_open: true, refused: { answer: "Day", error: "" } });
  const { form } = await launch(waiting(text, list));
  expect(form.getByText(/^Questions to answer: 2\./)).toBeTruthy();
  expect(form.getByRole<HTMLTextAreaElement>("textbox", { description: "The form did not take it: MH12" }).value).toBe("MH12");
  expect(form.getByRole<HTMLSelectElement>("combobox", { description: "The form did not take it: Day" }).value).toBe("Day");
});

test("2 questions with the same words and other lists each show their own list", async () => {
  const day = question({ key: "1", label: "Which shift?", options: ["Day", "Night"] });
  const { form } = await launch(waiting(day, { ...day, key: "2", options: ["Mornings"] }));
  const lists = form.getAllByRole("combobox", { name: "Which shift?" }).map((list) => within(list).getAllByRole("option").map((option) => option.textContent));
  expect(lists).toEqual([["Pick an answer", "Day", "Night"], ["Pick an answer", "Mornings"]]);
});

test("a question names the other forms that its answer sends", async () => {
  const { form } = await launch(waiting(question({ sends: ["Kelpie Pay", "Other Co"] })));
  expect(form.getByText("Saving an answer also sends your application to Kelpie Pay and Other Co.")).toBeTruthy();
});

test("a form that the user took over says that no answer sends it, and still takes their word", async () => {
  const taken = { ...waiting(question()), is_taken_over: true };
  const { form } = await launch(taken);
  expect(form.getByText("Questions to answer: 1. You finish this form yourself, so no answer sends it.")).toBeTruthy();
  expect(form.queryByText(/sends the form by itself/)).toBeNull();
  expect(form.getByRole("button", { name: "I sent it myself" })).toBeTruthy();
});

test("a form that the user took over offers to send it once every question has its answer", async () => {
  const core = fakeCore({ applications: [discovered({ form: "answered" })] });
  const { user, form } = await launch({ ...waiting(question({ answer: "MH12 0001" })), is_taken_over: true }, core);
  expect(form.getByText("You finish this form yourself, so no answer sends it.")).toBeTruthy();
  expect(form.getByRole("button", { name: "I sent it myself" })).toBeTruthy();
  await user.click(form.getByRole("button", { name: "Send it now" }));
  await waitFor(() => expect(sent(core, "apply.start")).toEqual([{ id }]));
});

test("with an old resume the last answer sends nothing, the form says why, and the application offers a new one", async () => {
  const core = fakeCore({ applications: [discovered({ form: "questions", open_questions: 1, resume: "out_of_date" })] });
  const { user, form } = await launch(waiting(question()), core);
  expect(form.getByText("Questions to answer: 1. You changed My resume after the app wrote this one. Write it again to use the change.")).toBeTruthy();
  expect(form.queryByText(/sends the form by itself/)).toBeNull();
  await user.click(screen.getByRole("button", { name: "Write it again" }));
  expect(await screen.findByRole("dialog", { name: "Tailored resume" })).toBeTruthy();
});

test("Send it now asks first when the resume is old", async () => {
  const core = fakeCore({ applications: [discovered({ form: "answered", resume: "out_of_date" })] });
  const { user, form } = await launch(waiting(question({ answer: "MH12 0001" })), core);
  await user.click(form.getByRole("button", { name: "Send it now" }));
  const dialog = within(await screen.findByRole("dialog", { name: "Send this application?" }));
  expect(dialog.getByText(/^You changed My resume/)).toBeTruthy();
  expect(sent(core, "apply.start")).toEqual([]);
  await user.click(dialog.getByRole("button", { name: "Send to Tideline" }));
  await waitFor(() => expect(sent(core, "apply.start")).toEqual([{ id }]));
});

test("a form that did not open in the browser says so and opens on request", async () => {
  const { core, user, form } = await launch(waiting(question({ is_open: true, refused: { answer: "none", error: "" } })));
  core.refusals.set("apply.take_over", { code: "store_failed", detail: "locked", actions: [] });
  await user.click(form.getByRole("button", { name: "Finish it yourself" }));
  expect(await screen.findByText("The link did not open")).toBeTruthy();
  expect(sent(core, "app.open_external")).toEqual([]);
});

test("a question that no form refused offers no way around the app", async () => {
  const { form } = await launch(waiting(question()));
  expect(form.queryByRole("button", { name: "Finish it yourself" })).toBeNull();
  expect(form.queryByRole("button", { name: "Review and send" })).toBeNull();
  expect(form.queryByText(/did not take it/)).toBeNull();
});

test("an answer that did not save says so and saves again", async () => {
  const { core, user, form } = await launch(waiting(question()));
  core.refusals.set("applicant.answer", { code: "internal", detail: "locked", actions: [] });
  await user.type(form.getByRole("textbox"), "MH12 0001");
  await user.click(form.getByRole("button", { name: "Save, What is your driving licence number?" }));
  expect(await form.findByText("Your answer did not save")).toBeTruthy();
  core.refusals.clear();
  await user.click(form.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(form.queryByText("Your answer did not save")).toBeNull());
  expect(sent(core, "applicant.answer")).toHaveLength(2);
});

test("an answer that the form's list does not offer shows beside the question that asks for another one", async () => {
  const asks = "Location (City) (United States)";
  const { core, user, form } = await launch({
    runs: [run({ status: "waiting_for_user", code: "answer_not_offered", detail: "Location (City): Autsin", evidence: "" })],
    questions: [question({ key: "location city in united states", label: asks, refused: { answer: "Autsin", error: "" } })],
  });
  expect(form.getByText("The form's list does not offer this answer. Give another one.")).toBeTruthy();
  expect(form.getByText(/Location \(City\): Autsin/)).toBeTruthy();
  const city = form.getByRole("textbox", { name: asks });
  await user.clear(city);
  await user.type(city, "Austin");
  await user.click(form.getByRole("button", { name: `Save, ${asks}` }));
  await waitFor(() => expect(sent(core, "applicant.answer")).toEqual([{ key: "location city in united states", answer: "Austin" }]));
});

test("a form to sign for a candidate with no name on file says where to add it, and shows no box for it", async () => {
  const detail = "Please Review the NDA and indicate your agreement by typing your full name below";
  const { form } = await launch({ runs: [run({ status: "waiting_for_user", code: "name_needed", detail, evidence: "" })] });
  expect(form.getByText("The form asks you to sign, and the app does not know your full legal name. Add it in Applicant details, then send it again.")).toBeTruthy();
  expect(form.getByText(detail)).toBeTruthy();
  expect(form.queryByRole("textbox", { name: detail })).toBeNull();
  expect(form.getByRole("button", { name: "Review and send" })).toBeTruthy();
});

test("a question that takes several options keeps every ticked one, and only on Save", async () => {
  const shift = question({ key: "shifts", label: "What shifts are you applying for?", kind: "choices", options: ["Evenings", "Nights", "Days"] });
  const { core, user, form } = await launch(waiting(shift));
  const shifts = within(await form.findByRole("group", { name: "What shifts are you applying for?" }));
  await user.click(shifts.getByRole("button", { name: `Save, ${shift.label}` }));
  await user.click(shifts.getByRole("checkbox", { name: "Days" }));
  await user.click(shifts.getByRole("checkbox", { name: "Nights" }));
  await user.click(shifts.getByRole("checkbox", { name: "Evenings" }));
  await user.click(shifts.getByRole("checkbox", { name: "Nights" }));
  expect(sent(core, "applicant.answer")).toEqual([]);
  await user.click(shifts.getByRole("button", { name: `Save, ${shift.label}` }));
  await waitFor(() => expect(sent(core, "applicant.answer")).toEqual([{ key: "shifts", answer: "Evenings\nDays" }]));
});

test("a refused answer of several options keeps its ticks, so the user changes only what is wrong", async () => {
  const refused = { answer: "Evenings\nDays", error: "Please select 1 shift" };
  const { form } = await launch(waiting(question({ label: "What shifts are you applying for?", kind: "choices", options: ["Evenings", "Nights", "Days"], refused, is_open: true })));
  const shifts = within(await form.findByRole("group", { name: "What shifts are you applying for?", description: /Please select 1 shift/ }));
  const ticked = shifts.getAllByRole<HTMLInputElement>("checkbox").map(({ checked }) => checked);
  expect(ticked).toEqual([true, false, true]);
});

/** A form that the app pressed and no page confirmed, with `receipts` that only the candidate can tell apart. */
async function unsure(state: "unconfirmed" | "which_mail", mailbox?: Partial<MailboxStatus>, receipts: MailSignal[] = []) {
  const core = fakeCore({ applications: [discovered({ form: state })] });
  if (mailbox) core.mail.connected(mailbox);
  return launch({ refused: "already_sent", receipts, runs: [run({ status: "unconfirmed", code: "submit_unconfirmed", detail: "the page said nothing in time", evidence: "" })] }, core);
}

function at(hour: number, minute: number, daysAgo = 0): number {
  const day = new Date();
  return new Date(day.getFullYear(), day.getMonth(), day.getDate() - daysAgo, hour, minute).getTime();
}

test("a form that may have gone out says when the app last looked for its receipt, and asks nothing", async () => {
  const { form } = await unsure("unconfirmed", { read_at: at(0, 0) });
  expect(form.getByText(/^Not confirmed\. No receipt yet\. Last look: 12:00\sAM\.$/)).toBeTruthy();
  for (const name of ["Yes, they have it", "No, it did not arrive"]) {
    expect(hintOf(form.getByRole("button", { name }))).toBe("Only if you know. The app looks again every 10 minutes.");
  }
  expect(form.queryByRole("button", { name: "Connect your mailbox" })).toBeNull();
  expect(await violations()).toEqual([]);
});

test.each<[string, number | null, RegExp]>([
  ["of another day has its date", at(9, 20, 2), /^Not confirmed\. No receipt yet\. Last look: [A-Z][a-z]{2} \d+, 9:20\sAM\.$/],
  ["that never came has no time", null, /^Not confirmed\. No receipt yet\.$/],
])("a last look %s", async (_, read_at, words) => {
  const { form } = await unsure("unconfirmed", { read_at });
  expect(form.getByText(words)).toBeTruthy();
});

test.each<[string, Partial<MailboxStatus> | undefined, string]>([
  ["no mailbox", undefined, "Connect your mailbox"],
  ["a refused sign-in", { error_code: "mail_refused", read_at: at(0, 0) }, "Sign in again"],
])("with %s, the form says that the app can't look, and leads to the mailbox", async (_, mailbox, act) => {
  const { user, form } = await unsure("unconfirmed", mailbox);
  expect(form.getByText("Not confirmed. The app can't read your mail for a receipt.")).toBeTruthy();
  expect(hintOf(form.getByRole("button", { name: "Yes, they have it" }))).toBe("");
  await user.click(form.getByRole("button", { name: act }));
  expect(await screen.findByRole("heading", { name: "Mailbox" })).toBeTruthy();
});

const fits = [
  mail({ id: "mail-2", kind: "confirmation", sender_name: "Tideline", subject: "We got your application", received_at: at(9, 20, 2) }),
  mail({ id: "mail-3", kind: "interview", sender_name: "", sender: "jobs@tideline.example", subject: "Time to talk?", received_at: at(0, 0) }),
];

test("the candidate picks the mail that is about this job, and the form settles by it", async () => {
  const { core, user, form } = await unsure("which_mail", { read_at: at(0, 0) }, fits);
  expect(form.getByText("Which mail is about this application?")).toBeTruthy();
  const mails = form.getAllByRole("listitem").map(({ textContent }) => textContent);
  expect(mails[0]).toMatch(/^We got your applicationTideline · [A-Z][a-z]{2} \d+, 9:20\sAM · Receipt$/);
  expect(mails[1]).toMatch(/^Time to talk\?jobs@tideline\.example · 12:00\sAM · Interview$/);
  expect(form.queryByRole("button", { name: "Yes, they have it" })).toBeNull();
  expect(await violations()).toEqual([]);
  core.answers.set("mail.attach", fits[1]);
  core.answers.set("apply.get", formOf(id, { refused: "already_sent", runs: [run({ evidence_from: "mail", evidence: "" })] }));
  core.answers.set("applications.get", discovered({ form: null, is_sent: true, stage: "interviewing" }));
  await user.click(form.getByRole("button", { name: /Time to talk\?/ }));
  expect(await form.findByText("Sent. The employer has it.")).toBeTruthy();
  expect(sent(core, "mail.attach")).toEqual([{ mail_id: "mail-3", application_id: id }]);
});

test("None of these takes every mail off this application, and the app looks on", async () => {
  const { core, user, form } = await unsure("which_mail", { read_at: null }, fits);
  const none = form.getByRole("button", { name: "None of these" });
  expect(hintOf(none)).toBe("The app never asks about these mails again.");
  core.refusals.set("mail.detach", { code: "store_failed", detail: "the disk is full" });
  await user.click(none);
  const alert = within(await form.findByRole("alert"));
  expect(alert.getByText("Your answer did not save")).toBeTruthy();
  core.refusals.clear();
  core.answers.set("apply.get", formOf(id, { refused: "already_sent", runs: [run({ status: "unconfirmed", code: "submit_unconfirmed", evidence: "" })] }));
  core.answers.set("applications.get", discovered({ form: "unconfirmed" }));
  await user.click(alert.getByRole("button"));
  expect(await form.findByText("Not confirmed. No receipt yet.")).toBeTruthy();
  const asked = { mail_ids: ["mail-2", "mail-3"], application_id: id };
  expect(sent(core, "mail.detach")).toEqual([asked, asked]);
});

test("a form that may have gone out offers no second try, and only the user's word settles it", async () => {
  const { core, user, form } = await unsure("unconfirmed");
  expect(form.queryByText("The app pressed submit and can't tell if it went out.")).toBeNull();
  expect(form.queryByRole("button", { name: "Review and send" })).toBeNull();
  core.refusals.set("apply.settle", { code: "store_failed", detail: "the disk is full" });
  await user.click(form.getByRole("button", { name: "No, it did not arrive" }));
  const alert = within(await form.findByRole("alert"));
  expect(alert.getByText("The app could not read or save your data.")).toBeTruthy();
  core.refusals.clear();
  const settled = formOf(id, { runs: [run({ status: "not_submitted", evidence_from: "user", evidence: "" })] });
  core.answers.set("apply.settle", settled);
  core.answers.set("apply.get", settled);
  core.answers.set("applications.get", discovered({ form: "not_sent" }));
  await user.click(alert.getByRole("button"));
  expect(await form.findByText("Not sent. The employer does not have it.")).toBeTruthy();
  expect(sent(core, "apply.settle")).toEqual([
    { run_id: "run-1", sent: false },
    { run_id: "run-1", sent: false },
  ]);
  expect(form.getByRole("button", { name: "Review and send" })).toBeTruthy();
});

test.each<[Partial<FormRun>, string]>([
  [{ status: "unconfirmed", screenshots: 2 }, "Pictures of the filled form, and of the page after the press of submit, are in"],
  [{ status: "submitted", evidence_from: "user", screenshots: 2 }, "Pictures of the filled form, and of the page after the press of submit, are in"],
  [{ status: "unconfirmed", screenshots: 1 }, "Pictures of the filled form are in"],
  [{ status: "submitted", screenshots: 2 }, "Pictures of the filled form are in"],
])("a run with %o names what its pictures show", async (more, words) => {
  const { form } = await launch({ runs: [run(more)] });
  expect(form.getByText("/data/apply_runs/run-1").parentElement?.textContent).toBe(`${words} /data/apply_runs/run-1`);
});

test("a wall says what the page wants, and an application that can't start says why", async () => {
  const { form } = await launch({ refused: "posting_closed", runs: [run({ status: "blocked", code: "captcha_shown", evidence: "", detail: "the page shows a CAPTCHA" })] });
  expect(form.getByText("The page shows a puzzle that checks for a person. The app does not solve it yet.")).toBeTruthy();
  expect(form.getByText("The job board closed this posting.")).toBeTruthy();
  expect(form.queryByRole("button")).toBeNull();
});

test("a state that does not open says so and opens again on request", async () => {
  const core = fakeCore({ applications: [discovered()] });
  core.refusals.set("apply.get", { code: "store_failed", detail: "the disk is full" });
  const { user, form } = await launch({}, core);
  core.refusals.clear();
  await user.click(form.getByRole("button", { name: "Try again" }));
  expect(await form.findByRole("button", { name: "Review and send" })).toBeTruthy();
});

test("the form breaks no rule of accessibility", async () => {
  const { form } = await launch(
    waiting(
      question(),
      question({ key: "relative", label: "Do you have a relative here?", options: ["Yes", "No"] }),
      question({ key: "shifts", label: "What shifts are you applying for?", kind: "choices", options: ["Evenings", "Days"] }),
    ),
  );
  await form.findByRole("textbox");
  expect(await violations()).toEqual([]);
});

test.each(payers("$0.18"))("before Send, with %s, the review says that the form can need calls and what each one costs, and so does a start that failed", async (_, input, words) => {
  const core = fakeCore({ applications: [discovered()] });
  await pays(core, input);
  const { user, form } = await launch({}, core);
  const dialog = await review(user, form);
  const cost = `The app can call your AI model for some answers. ${words}`;
  await waitFor(() => expect(dialog.getByText(/After that, nobody can take it back/).textContent).toContain(cost));
  core.refusals.set("apply.start", { code: "store_failed", detail: "the disk is full" });
  await user.click(dialog.getByRole("button", { name: "Send to Tideline" }));
  expect(hintOf(within(await screen.findByRole("alert")).getByRole("button", { name: "Try again" }))).toBe(cost);
});
