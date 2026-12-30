/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { EventOf } from "../api/client";
import { type Application, type ApplicationResume, eventChannel, type FailedWriting, type ResumeState, type TailoredResume } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { payers, pays } from "../tests/payers";
import { application } from "../tests/tracker";

const id = "Backend Engineer";
const markdown = "# Asha Raman\n\n## Experience\n\n- Moved billing to Kafka.\n";

function tracked(resume: ResumeState | null): Application {
  const made = application(id, "Tideline", "queued");
  return {
    ...made,
    card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false, score: 86, resume },
    history: [{ kind: "started", from_stage: null, to_stage: "queued", made_by: "user", at: made.card.stage_since, mail: null }],
  };
}

function tailored(more: Partial<TailoredResume> = {}): TailoredResume {
  return {
    id: "doc-1",
    markdown,
    html: '<h1>Asha Raman</h1><h2>Experience</h2><ul><li>Moved billing to <a href="https://kafka.example/">Kafka</a>.</li></ul>',
    changes: { added: [], moved_up: ["Moved billing to **Kafka**."], shortened: [{ before: "Ran it. Led 4 people.", after: "Led 4 people." }], left_out: ["Barista"] },
    notes: ["The posting asks for Kafka."],
    guidance: "",
    model: "claude-haiku-5.5",
    cost_usd: 0.0123,
    created_at: Date.UTC(2026, 10, 30, 12),
    edited_at: null,
    is_out_of_date: false,
    ...more,
  };
}

function resume(more: Partial<ApplicationResume> = {}): ApplicationResume {
  return { application_id: id, document: tailored(), writing: null, failed: null, refused: null, ...more };
}

function failure(more: Partial<FailedWriting> = {}): FailedWriting {
  return { state: "failed", code: "gate_failed", guidance: "", findings: [], ...more };
}

async function launch(answer: ApplicationResume = resume(), state: ResumeState | null = "ready", core: FakeCore = fakeCore({ applications: [tracked(state)] })) {
  core.answers.set("documents.get", answer);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  await user.click(await screen.findByRole("button", { name: /Backend Engineer/ }));
  const row = within(await screen.findByRole("region", { name: "Tailored resume" }));
  await user.click(row.getByRole("button"));
  const dialog = await screen.findByRole("dialog", { name: "Tailored resume" });
  await waitFor(() => expect(dialog.querySelector("[aria-busy=true]")).toBeNull());
  return { core, user, dialog: within(dialog) };
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function moved(state: EventOf<"operation.changed">["state"], kind = "tailor"): Promise<void> {
  const event: EventOf<"operation.changed"> = { type: "operation.changed", id: "op-1", kind, state, progress: null, progress_note: null, error_code: null };
  return emit(eventChannel, event);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("the user reads the resume as the PDF shows it, with each change against My resume, the reasons, the model and the cost", async () => {
  const { dialog } = await launch();
  const page = within(dialog.getByRole("article", { name: "The resume as the PDF shows it" }));
  expect(page.getByRole("heading", { name: "Asha Raman" })).toBeTruthy();
  const about = within(dialog.getByRole("complementary", { name: "About this version" }));
  expect(about.getByText("Nothing added. Every line is from My resume.")).toBeTruthy();
  expect(within(about.getByRole("list", { name: "Moved up" })).getByText("Moved billing to Kafka.")).toBeTruthy();
  const shortened = within(about.getByRole("list", { name: "Shortened or in a new order" }));
  expect(shortened.getByRole("deletion").textContent).toBe("Ran it. Led 4 people.");
  expect(shortened.getByRole("insertion").textContent).toBe("Led 4 people.");
  expect(within(about.getByRole("list", { name: "Left out" })).getByText("Barista")).toBeTruthy();
  expect(about.getByText("The posting asks for Kafka.")).toBeTruthy();
  expect(about.getByText("claude-haiku-5.5 · $0.0123")).toBeTruthy();
});

test("words that My resume does not hold show as not in it, and the line that says nothing was added goes", async () => {
  const { dialog } = await launch(resume({ document: tailored({ edited_at: Date.UTC(2026, 11, 1), cost_usd: null, changes: { added: ["Led 9 people."], moved_up: [], shortened: [], left_out: [] } }) }));
  expect(within(dialog.getByRole("list", { name: "Not in My resume" })).getByText("Led 9 people.")).toBeTruthy();
  expect(dialog.queryByText(/^Nothing added/)).toBeNull();
  expect(dialog.getByText(/^You edited it /)).toBeTruthy();
  expect(dialog.getByText("claude-haiku-5.5 · cost unknown")).toBeTruthy();
});

test("a resume that cost less than a cent says how much, in the same digits as Usage", async () => {
  const { dialog } = await launch(resume({ document: tailored({ cost_usd: 0.0000339 }) }));
  expect(dialog.getByText("claude-haiku-5.5 · $0.0000339")).toBeTruthy();
});

test("an application whose resume is older than My resume says so on the card and in the detail, and Write it again asks at once", async () => {
  const core = fakeCore({ applications: [tracked("out_of_date")] });
  core.answers.set("documents.get", resume({ document: tailored({ is_out_of_date: true, guidance: "Lead with Kafka" }) }));
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  const card = await screen.findByRole("button", { name: /Backend Engineer/ });
  expect(within(card).getByText("Resume out of date")).toBeTruthy();
  await user.click(card);
  const row = within(await screen.findByRole("region", { name: "Tailored resume" }));
  expect(row.getByText("You changed My resume after the app wrote this one.")).toBeTruthy();
  expect(row.queryByText("It is ready.")).toBeNull();
  await user.click(row.getByRole("button", { name: "Write it again" }));
  const ask = within(await screen.findByRole("dialog", { name: "Write it again" }));
  expect(ask.getByRole<HTMLTextAreaElement>("textbox").value).toBe("Lead with Kafka");
  await user.click(ask.getByRole("button", { name: "Write it" }));
  await waitFor(() => expect(sent(core, "documents.generate")).toEqual([{ application_id: id, guidance: "Lead with Kafka" }]));
});

test("a link in the resume opens outside the app", async () => {
  const { core, user, dialog } = await launch();
  core.answers.set("app.open_external", {});
  await user.click(dialog.getByRole("link", { name: "Kafka" }));
  await waitFor(() => expect(sent(core, "app.open_external")).toEqual([{ url: "https://kafka.example/" }]));
});

test("Edit opens the text, Save keeps it, and the page and the history show the edit", async () => {
  const { core, user, dialog } = await launch();
  await user.click(dialog.getByRole("button", { name: "Edit" }));
  const text = dialog.getByRole<HTMLTextAreaElement>("textbox", { name: "The text of the resume, in markdown" });
  expect(text.value).toBe(markdown);
  const save = dialog.getByRole<HTMLButtonElement>("button", { name: "Save" });
  expect(save.disabled).toBe(true);
  await user.type(text, "- Led 9 people.");
  core.answers.set("documents.update", resume({ document: tailored({ html: "<p>Led 9 people.</p>", changes: { added: ["Led 9 people."], moved_up: [], shortened: [], left_out: [] } }) }));
  const lists = sent(core, "applications.get").length;
  await user.click(save);
  expect(within(await dialog.findByRole("article")).getByText("Led 9 people.")).toBeTruthy();
  expect(within(dialog.getByRole("list", { name: "Not in My resume" })).getByText("Led 9 people.")).toBeTruthy();
  expect(dialog.queryByText(/^Nothing added/)).toBeNull();
  expect(sent(core, "documents.update")).toEqual([{ id: "doc-1", markdown: `${markdown}- Led 9 people.` }]);
  await waitFor(() => expect(sent(core, "applications.get").length).toBe(lists + 1));
});

test("a save the core refuses keeps the user's words, also after the dialog closes, and Cancel drops them", async () => {
  const { core, user, dialog } = await launch();
  await user.click(dialog.getByRole("button", { name: "Edit" }));
  await user.type(dialog.getByRole("textbox"), "- Mine.");
  core.refusals.set("documents.update", { code: "document_superseded", detail: "doc-1" });
  await user.click(dialog.getByRole("button", { name: "Save" }));
  expect((await dialog.findByRole("alert")).textContent).toContain("A newer version took the place of this one.");
  await user.click(dialog.getByRole("button", { name: "Close" }));
  await user.click(within(screen.getByRole("region", { name: "Tailored resume" })).getByRole("button"));
  const again = within(await screen.findByRole("dialog", { name: "Tailored resume" }));
  expect((await again.findByRole<HTMLTextAreaElement>("textbox")).value).toBe(`${markdown}- Mine.`);
  await user.click(again.getByRole("button", { name: "Cancel" }));
  expect(again.queryByRole("textbox")).toBeNull();
  expect(again.getByRole("article")).toBeTruthy();
});

test("Write it again sends what the user asks for, and only then does a writing start", async () => {
  const { core, user, dialog } = await launch(resume({ document: tailored({ edited_at: 1 }) }));
  await user.click(dialog.getByRole("button", { name: "Write it again" }));
  const ask = within(screen.getByRole("dialog", { name: "Write it again" }));
  expect(ask.getByText("Your edits don't carry over to the new version.")).toBeTruthy();
  await user.type(ask.getByRole("textbox", { name: "What should this version do differently?" }), " Lead with the Kafka work. ");
  expect(sent(core, "documents.generate")).toEqual([]);
  core.answers.set("documents.generate", resume({ writing: { operation_id: "op-1", state: "queued", waits_for: null } }));
  await user.click(ask.getByRole("button", { name: "Write it" }));
  expect(await dialog.findByText("The app is writing a new version. This one stays until it is done.")).toBeTruthy();
  expect(sent(core, "documents.generate")).toEqual([{ application_id: id, guidance: "Lead with the Kafka work." }]);
  expect(screen.queryByRole("dialog", { name: "Write it again" })).toBeNull();
  expect(dialog.getByRole<HTMLButtonElement>("button", { name: "Edit" }).disabled).toBe(true);
  expect(dialog.getByRole<HTMLButtonElement>("button", { name: "Write it again" }).disabled).toBe(true);
});

test("a writing can be stopped, and its end brings the resume in without a press", async () => {
  const { core, user, dialog } = await launch(resume({ document: null, writing: { operation_id: "op-1", state: "running", waits_for: null } }), "writing");
  expect(dialog.getByText("The app is writing your resume. You can leave this screen.")).toBeTruthy();
  core.answers.set("operations.cancel", {
    id: "op-1", kind: "tailor", state: "running", requested_by: "user", created_at: 1, started_at: 1, finished_at: null, progress: null, progress_note: null,
    error_code: null, retried_as: null, application_id: id, contact_id: null, job_id: null,
  });
  await user.click(dialog.getByRole("button", { name: "Stop" }));
  await waitFor(() => expect(sent(core, "operations.cancel")).toEqual([{ id: "op-1" }]));
  core.answers.set("documents.get", resume());
  await moved("succeeded", "scan");
  expect(dialog.queryByRole("article")).toBeNull();
  await moved("succeeded");
  expect(await dialog.findByRole("article")).toBeTruthy();
  expect(dialog.queryByRole("button", { name: "Stop" })).toBeNull();
});

test("a writing that waits says for what, and can still be stopped", async () => {
  const waits_for = { reason: "credits_out", provider: "openrouter", model: null, detail: "402", until: null, waiting: 1 } as const;
  const { dialog } = await launch(resume({ document: null, writing: { operation_id: "op-1", state: "waiting", waits_for } }), "writing");
  expect(dialog.getByRole("status").textContent).toBe("Your credits at the AI provider ran out.");
  expect(dialog.getByRole("button", { name: "Stop" })).toBeTruthy();
});

test("a resume the check held back is not shown, each finding is named, and Try again asks for the same thing", async () => {
  const findings = [
    { code: "own_words" as const, text: "10 years of **Rust**" },
    { code: "unknown_line" as const, text: "99" },
  ];
  const { core, user, dialog } = await launch(resume({ document: null, failed: failure({ findings, guidance: "Lead with Kafka." }) }), "not_written");
  expect(dialog.queryByRole("article")).toBeNull();
  expect(dialog.getByRole("heading", { name: "The app did not write the resume" })).toBeTruthy();
  const found = within(dialog.getByRole("list", { name: "What the check found" }));
  expect(found.getByText("The AI model wrote words of its own: 10 years of Rust")).toBeTruthy();
  expect(found.getByText("The AI model chose line 99, which your resume does not have.")).toBeTruthy();
  core.answers.set("documents.generate", resume({ document: null, writing: { operation_id: "op-2", state: "queued", waits_for: null } }));
  await user.click(dialog.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(sent(core, "documents.generate")).toEqual([{ application_id: id, guidance: "Lead with Kafka." }]));
});

test.each([
  ["interrupted", null, "The app closed before the resume was done."],
  ["cancelled", null, "This was cancelled."],
  ["failed", "document_unparseable", "The AI model's answer was not in the form the app can read."],
] as const)("a new version that ended %s with the code %s says so and keeps the old one", async (state, code, line) => {
  const { dialog } = await launch(resume({ failed: failure({ state, code }) }));
  expect(dialog.getByRole("heading", { name: "The app did not write the new version" })).toBeTruthy();
  expect(dialog.getByText(line)).toBeTruthy();
  expect(dialog.getByRole("article")).toBeTruthy();
});

test("a closed posting keeps the resume and its PDF, and offers no new version", async () => {
  const { dialog } = await launch(resume({ refused: "posting_closed", document: tailored({ is_out_of_date: true }) }));
  expect(dialog.getByText(/The app can't write a new version now\. The job board closed this posting/)).toBeTruthy();
  expect(dialog.getByText(/^You changed My resume after the app wrote this one/)).toBeTruthy();
  expect(dialog.getByRole<HTMLButtonElement>("button", { name: "Write it again" }).disabled).toBe(true);
  expect(dialog.getByRole<HTMLButtonElement>("button", { name: "Export PDF" }).disabled).toBe(false);
});

test("Export PDF names the file it wrote, and a failed export says why and tries again", async () => {
  const { core, user, dialog } = await launch();
  core.refusals.set("documents.export_pdf", { code: "browser_missing", detail: "no Chrome" });
  await user.click(dialog.getByRole("button", { name: "Export PDF" }));
  const alert = within(await dialog.findByRole("alert"));
  expect(alert.getByText("Google Chrome is not on this computer. The app needs it to make a PDF.")).toBeTruthy();
  expect(dialog.getByRole<HTMLButtonElement>("button", { name: "Export PDF" }).disabled).toBe(false);
  core.refusals.clear();
  core.answers.set("documents.export_pdf", { path: "/downloads/a.pdf", filename: "Asha Raman Resume - Tideline.pdf" });
  await user.click(alert.getByRole("button", { name: "Try again" }));
  expect(await dialog.findByText("Saved in your Downloads folder as Asha Raman Resume - Tideline.pdf")).toBeTruthy();
  expect(sent(core, "documents.export_pdf")).toEqual([{ id: "doc-1" }, { id: "doc-1" }]);
  expect(dialog.queryByRole("alert")).toBeNull();
});

test("a resume that does not open says why, and Try again opens it", async () => {
  const core = fakeCore({ applications: [tracked("ready")] });
  core.refusals.set("documents.get", { code: "store_failed", detail: "the disk is full" });
  const { user, dialog } = await launch(resume(), "ready", core);
  expect(dialog.getByRole("heading", { name: "The tailored resume did not open" })).toBeTruthy();
  core.refusals.clear();
  await user.click(dialog.getByRole("button", { name: "Try again" }));
  expect(await dialog.findByRole("article")).toBeTruthy();
});

test.each([
  ["writing", "Writing the resume"],
  ["ready", "Resume ready"],
  ["not_written", "No resume"],
] as const)("the card of an application whose resume is %s says %s, beside the score of the job", async (state, badge) => {
  const core = fakeCore({ applications: [tracked(state)] });
  mockIPC(core.answer);
  fakeDisplay();
  await openPage();
  await userEvent.setup().click(await screen.findByRole("button", { name: "Applications" }));
  const card = within(await screen.findByRole("button", { name: /Backend Engineer/ }));
  expect(card.getByText(badge)).toBeTruthy();
  expect(card.getByTitle("How well the job fits you, of 100").textContent).toBe("86");
});

test("an application the user logged by hand has no job to tailor to, so it shows no resume", async () => {
  const core = fakeCore({ applications: [application()] });
  mockIPC(core.answer);
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  await user.click(await screen.findByRole("button", { name: /Backend Engineer/ }));
  await screen.findByRole("textbox");
  expect(screen.queryByRole("region", { name: "Tailored resume" })).toBeNull();
});

test("R1.18: axe finds no WCAG 2.2 AA violation on the resume, its editor and the question before a new version", async () => {
  const { user, dialog } = await launch(resume({ failed: failure({ findings: [{ code: "own_words", text: "Rust" }] }) }));
  expect(await violations()).toEqual([]);
  await user.click(dialog.getByRole("button", { name: "Write it again" }));
  expect(await violations()).toEqual([]);
  await user.click(within(screen.getByRole("dialog", { name: "Write it again" })).getByRole("button", { name: "Cancel" }));
  await user.click(dialog.getByRole("button", { name: "Edit" }));
  expect(await violations()).toEqual([]);
});

test.each(payers("$0.17"))("before a new version, with %s, the app says how many calls it is and what each one costs", async (_, input, words) => {
  const core = fakeCore({ applications: [tracked("ready")] });
  await pays(core, input);
  const { user, dialog } = await launch(resume(), "ready", core);
  await user.click(dialog.getByRole("button", { name: "Write it again" }));
  const ask = within(screen.getByRole("dialog", { name: "Write it again" }));
  expect(await ask.findByText(`This is 1 to 3 calls to your AI model. ${words}`)).toBeTruthy();
});

test("a writing that failed or did not start names the calls and their cost beside Try again", async () => {
  const core = fakeCore({ applications: [tracked("not_written")] });
  await pays(core, { connects: { provider: "openai", key: "sk-test-key-WXYZ" } });
  const { user, dialog } = await launch(resume({ document: null, failed: failure() }), "not_written", core);
  const cost = "This is 1 to 3 calls to your AI model. Each call likely costs less than $0.17.";
  expect(dialog.getByRole("alert").textContent).toContain(`Try again${cost}`);
  core.refusals.set("documents.generate", { code: "store_failed", detail: "the disk is full" });
  await user.click(dialog.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(dialog.getAllByRole("alert").map(({ textContent }) => textContent)).toEqual([expect.stringContaining(cost), expect.stringContaining(cost)]));
});
