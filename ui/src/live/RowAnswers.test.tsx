/** @vitest-environment jsdom */
import { readdir, readFile } from "node:fs/promises";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { ApplicationCard, ApplicationForm, AskedQuestion, FormRun, LivePage, RunStep } from "../api/types";
import { violations } from "../tests/axe";
import { formOf, runOf } from "../tests/fake-applying";
import { fakeScreen } from "../tests/fake-live";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { hintOf } from "../tests/hints";
import { laidOut, pageNow } from "../tests/laid-out";
import { application } from "../tests/tracker";

const id = "Backend Engineer";
const going = { operation_id: "op-1", state: "running", waits_for: null } as const;
const page: LivePage = { id: 7, application_id: id, url: "https://boards.tideline.example/jobs/7", frames_a_second: 28, answers: { filled: 19, left: 2 }, is_taken: false, pause: "no" };
const run: FormRun = { id: "run-1", status: "waiting_for_user", code: "needs_answer", detail: "", final_url: "", evidence_from: null, evidence: "", folder: "/data/run-1", screenshots: 0, started_at: 1, submitted_at: null };
const written = {
  id: "doc-1", markdown: "# Asha Verma", html: "<h1>Asha Verma</h1>", changes: { added: [], moved_up: [], shortened: [], left_out: [] }, notes: [], guidance: "", model: "claude-haiku-5.5",
  cost_usd: null, created_at: 1, edited_at: null, is_out_of_date: false,
};

function question(label: string, more: Partial<AskedQuestion> = {}): AskedQuestion {
  return { key: label, label, kind: "text", options: [], answer: null, refused: null, is_open: true, sends: [], ...more };
}

type Given = { card?: Partial<ApplicationCard>; form?: Partial<ApplicationForm>; steps?: RunStep[]; may_be_out?: boolean; pages?: LivePage[]; width?: number };

async function launch({ card, form, steps = [], may_be_out = false, pages = [], width = 1280 }: Given) {
  const made = application(id, "Tideline", "queued");
  const resume = { kind: "resume_written", from_stage: null, to_stage: null, made_by: "app", at: 1, mail: null, form: null, reply: null, answer: null } as const;
  const core = fakeCore({ applications: [{ ...made, history: [resume], card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false, resume: "ready", ...card } }, application("Data Engineer", "Nexwave")] });
  core.answers.set("apply.get", formOf(id, form));
  core.answers.set("operations.get", runOf("op-1", null));
  core.answers.set("apply.steps", { ended_at: form?.going ? null : 2, may_be_out, steps });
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

test("the step asks if a form that may have gone out was sent, and keeps what the candidate says", async () => {
  const { core, user } = await launch({ card: { form: "unconfirmed" }, form: { runs: [{ ...run, status: "unconfirmed", code: "submit_unconfirmed" }] } });
  await user.click(await screen.findByRole("button", { name: "Yes, they have it" }));
  expect(sent(core, "apply.settle")).toEqual([{ run_id: "run-1", sent: true }]);
  expect(screen.queryByRole("button", { name: "Tell the app" })).toBeNull();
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
  expect(sent(core, "browser.pause")).toEqual([{ page: 7, is_on: true }, { page: 7, is_on: false }]);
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

test.each(["no", "asked"] as const)("while the form waits for a mailed code the step promises no pause (%s)", async (pause) => {
  const given = filling({ pause, answers: { filled: 21, left: 0 } });
  const steps: RunStep[] = [
    { kind: "code_asked", state: "waiting", at: 3, page: null, fields: [] },
    { kind: "submit", state: "planned", at: null, page: null, fields: [] },
  ];
  await launch({ ...given, steps, card: { ...given.card, run_wants: "email_code", needs_user: true } });
  expect(await screen.findByText("Press Submit")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /pause/i })).toBeNull();
  expect(screen.queryByText("The app stops here and waits for you.")).toBeNull();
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

test("a message that did not go to Casey stays in the field", async () => {
  const { core, user } = await launch({});
  core.refusals.set("chats.send", { code: "database_unavailable", detail: "the disk is full" });
  const field = await screen.findByRole("textbox", { name: "Message Casey" });
  await user.type(field, "Why this job?{Enter}");
  await waitFor(() => expect(sent(core, "chats.send")).toHaveLength(1));
  await waitFor(() => expect(core.reported.length).toBeGreaterThan(0));
  expect((field as HTMLInputElement).value).toBe("Why this job?");
});

test("another row starts with its own empty field", async () => {
  const { user } = await launch({});
  await user.type(await screen.findByRole("textbox", { name: "Message Casey" }), "Half a sentence");
  await user.click(screen.getByRole("button", { name: /^Nexwave:/ }));
  await screen.findByRole("heading", { name: "Data Engineer" });
  expect((screen.getByRole("textbox", { name: "Message Casey" }) as HTMLInputElement).value).toBe("");
  expect(await screen.findByRole("heading", { name: "Asha Verma" })).toBeTruthy();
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
