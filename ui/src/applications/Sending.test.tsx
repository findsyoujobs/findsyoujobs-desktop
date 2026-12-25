/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type Application, type ApplicationForm, eventChannel, type Event, type FormQuestion, type FormRun } from "../api/types";
import { violations } from "../tests/axe";
import { formOf } from "../tests/fake-applying";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { application } from "../tests/tracker";

const id = "Backend Engineer";
const going = { operation_id: "op-1", state: "running", waits_for: null } as const;

function discovered(): Application {
  const made = application(id, "Tideline", "queued");
  return { ...made, card: { ...made.card, origin: "discovered", applied_at: null, score: 86, resume: "ready" } };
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

function question(more: Partial<FormQuestion> = {}): FormQuestion {
  return { key: "licence", label: "What is your driving licence number?", options: [], answer: null, application_id: id, country: null, ...more };
}

async function launch(form: Partial<ApplicationForm> = {}, core: FakeCore = fakeCore({ applications: [discovered()] })) {
  core.answers.set("apply.get", formOf(id, form));
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  await user.click(await screen.findByRole("button", { name: /Backend Engineer/ }));
  const section = await screen.findByRole("region", { name: "The employer's form" });
  await waitFor(() => expect(section.getAttribute("aria-busy")).toBe("false"));
  return { core, user, form: within(section) };
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function heard(more: Partial<Event>): Promise<void> {
  const event: Event = { type: "operation.changed", id: "op-1", kind: "apply", state: "running", progress: null, progress_note: null, error_code: null, ...more };
  return emit(eventChannel, event);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("Apply now starts the form, the screen says each step, and the page's own words prove the end", async () => {
  const { core, user, form } = await launch();
  expect(form.getByText("The app has not opened it yet.")).toBeTruthy();
  core.answers.set("apply.start", formOf(id, { going }));
  await user.click(form.getByRole("button", { name: "Apply now" }));
  expect(sent(core, "apply.start")).toEqual([{ id }]);
  expect(await form.findByText("It starts soon.")).toBeTruthy();
  expect(form.queryByRole("button", { name: "Apply now" })).toBeNull();
  await heard({ progress: 0.3, progress_note: "filling" });
  expect(await form.findByText("The app fills the form.")).toBeTruthy();
  await heard({ id: "op-2", progress: 0.9, progress_note: "sending" });
  expect(form.getByText("The app fills the form.")).toBeTruthy();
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

test("Stop cancels the run", async () => {
  const { core, user, form } = await launch({ going });
  core.answers.set("operations.cancel", {
    id: "op-1", kind: "apply", state: "running", requested_by: "user", created_at: 1, started_at: 1, finished_at: null, progress: null, progress_note: null,
    error_code: null, retried_as: null, application_id: id, contact_id: null, job_id: null,
  });
  core.answers.set("apply.get", formOf(id, { runs: [run({ status: "cancelled", code: "cancelled", evidence: "" })] }));
  await user.click(form.getByRole("button", { name: "Stop" }));
  expect(await form.findByText("Not sent. You stopped it.")).toBeTruthy();
  expect(sent(core, "operations.cancel")).toEqual([{ id: "op-1" }]);
  expect(form.getByRole("button", { name: "Try again" })).toBeTruthy();
});

test("a question that only the user can answer shows under the form that asked it, and the answer is kept", async () => {
  const core = fakeCore({ applications: [discovered()] });
  core.applying.ask(
    question(),
    question({ key: "relative", label: "Do you have a relative here?", options: ["Yes", "No"] }),
    question({ key: "other", label: "Another form's question", application_id: null }),
  );
  const { user, form } = await launch(
    { runs: [run({ status: "waiting_for_user", code: "needs_answer", detail: "What is your driving licence number?", evidence: "" })] },
    core,
  );
  expect(form.getByText("Not sent. The form asks something only you know.")).toBeTruthy();
  const text = await form.findByRole("textbox", { name: "What is your driving licence number?" });
  expect(form.queryByText("Another form's question")).toBeNull();
  await user.type(text, "MH12 0001");
  await user.click(form.getByRole("button", { name: "Save What is your driving licence number?" }));
  await user.selectOptions(form.getByRole("combobox", { name: "Do you have a relative here?" }), "No");
  await waitFor(() =>
    expect(sent(core, "applicant.answer")).toEqual([
      { key: "licence", answer: "MH12 0001" },
      { key: "relative", answer: "No" },
    ]),
  );
  expect(form.getByRole("button", { name: "Try again" })).toBeTruthy();
});

const waiting = run({ status: "waiting_for_user", code: "needs_answer", evidence: "" });

test("a question about the right to work names the country and gives the 3 answers of the details", async () => {
  const core = fakeCore({ applications: [discovered()] });
  const options = ["unrestricted", "sponsorship_later", "sponsorship_now"];
  core.applying.ask(question({ key: "right to work in DE", label: "Where you may work: Germany", options, country: "DE" }));
  const { user, form } = await launch({ runs: [waiting] }, core);
  const pick = await form.findByRole<HTMLSelectElement>("combobox", { name: "Where you may work · Germany" });
  expect([...pick.options].map(({ text }) => text)).toEqual([
    "Pick an answer",
    "For any employer, with no visa from one",
    "Now, but I need a visa from the employer later",
    "Only with a visa from the employer",
  ]);
  await user.selectOptions(pick, "Now, but I need a visa from the employer later");
  await waitFor(() => expect(sent(core, "applicant.answer")).toEqual([{ key: "right to work in DE", answer: "sponsorship_later" }]));
});

test("a form that waits for answers says how to go on, below its questions", async () => {
  const core = fakeCore({ applications: [discovered()] });
  core.applying.ask(question());
  const { user, form } = await launch({ runs: [waiting] }, core);
  const asked = await form.findByRole("textbox");
  const line = form.getByText("When every question has its answer, try again. The app then fills the form and sends it.");
  const again = form.getByRole("button", { name: "Try again" });
  expect(asked.compareDocumentPosition(line) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(line.compareDocumentPosition(again) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  core.answers.set("apply.start", formOf(id, { going }));
  await user.click(again);
  expect(sent(core, "apply.start")).toEqual([{ id }]);
});

test("a form that waits for answers offers no second try when the posting closed", async () => {
  const { form } = await launch({ refused: "posting_closed", runs: [waiting] });
  expect(form.getByText("The job board closed this posting.")).toBeTruthy();
  expect(form.queryByRole("button", { name: "Try again" })).toBeNull();
  expect(form.queryByText("When every question has its answer, try again. The app then fills the form and sends it.")).toBeNull();
});

test("a form that may have gone out offers no second try, and only the user's word settles it", async () => {
  const { core, user, form } = await launch({
    refused: "already_sent",
    runs: [run({ status: "unconfirmed", code: "submit_unconfirmed", detail: "the page said nothing in time", evidence: "" })],
  });
  expect(form.getByText("The app pressed submit and can't tell if it went out.")).toBeTruthy();
  expect(form.queryByRole("button", { name: "Try again" })).toBeNull();
  core.refusals.set("apply.settle", { code: "store_failed", detail: "the disk is full" });
  await user.click(form.getByRole("button", { name: "No, it did not arrive" }));
  const alert = within(await form.findByRole("alert"));
  expect(alert.getByText("The app could not read or save your data.")).toBeTruthy();
  core.refusals.clear();
  core.answers.set("apply.settle", formOf(id, { runs: [run({ status: "not_submitted", evidence_from: "user", evidence: "" })] }));
  await user.click(alert.getByRole("button"));
  expect(await form.findByText("Not sent. The employer does not have it.")).toBeTruthy();
  expect(sent(core, "apply.settle")).toEqual([
    { run_id: "run-1", sent: false },
    { run_id: "run-1", sent: false },
  ]);
  expect(form.getByRole("button", { name: "Try again" })).toBeTruthy();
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
  expect(await form.findByRole("button", { name: "Apply now" })).toBeTruthy();
});

test("the form breaks no rule of accessibility", async () => {
  const core = fakeCore({ applications: [discovered()] });
  core.applying.ask(question(), question({ key: "relative", label: "Do you have a relative here?", options: ["Yes", "No"] }));
  const { form } = await launch({ runs: [run({ status: "waiting_for_user", code: "needs_answer", evidence: "" })] }, core);
  await form.findByRole("textbox");
  expect(await violations()).toEqual([]);
});
