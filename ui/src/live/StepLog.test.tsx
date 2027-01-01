/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type FormRun, type LivePage, type RunStep, type StepField } from "../api/types";
import { violations } from "../tests/axe";
import { formOf, runOf } from "../tests/fake-applying";
import { fakeScreen } from "../tests/fake-live";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { application } from "../tests/tracker";

const id = "Backend Engineer";
const going = { operation_id: "op-1", state: "running", waits_for: null } as const;
const live: LivePage = { id: 7, application_id: id, url: "https://boards.tideline.example/jobs/7", frames_a_second: 28, answers: { filled: 1, left: 2 }, is_taken: false };
const run: FormRun = { id: "run-1", status: "submitted", code: null, detail: "", final_url: "", evidence_from: "page", evidence: "Thank you.", folder: "/data/run-1", screenshots: 0, started_at: 1, submitted_at: 2 };

/** A time of day on a fixed day, such as 9:38:40. */
function at(hour: number, minute: number, second: number): number {
  return new Date(2027, 0, 1, hour, minute, second).getTime();
}

function step(kind: RunStep["kind"], state: RunStep["state"], more: Partial<RunStep> = {}): RunStep {
  return { kind, state, at: state === "planned" ? null : at(9, 38, 40), page: null, fields: [], ...more };
}

function field(label: string, state: StepField["state"], more: Partial<StepField> = {}): StepField {
  return { section: "", label, answer: "", source: null, state, filled_at: null, ...more };
}

const email = field("Email", "filled", { section: "About you", answer: "asha@example.com", source: "applicant", filled_at: at(9, 38, 51) });
const phone = field("Phone", "typing", { answer: "555 0100", source: "applicant" });
const why = field("Why us?", "writing");
const notice = field("Notice period", "planned");
const filling = [step("opened", "done"), step("page", "now", { page: 1, at: at(9, 38, 44), fields: [email, phone, why, notice] }), step("next_page", "planned"), step("submit", "planned")];

function says(core: FakeCore, steps: readonly RunStep[], ended_at: number | null = null): void {
  core.answers.set("apply.steps", { ended_at, steps });
}

async function moves(): Promise<void> {
  await emit(eventChannel, { type: "browser.pages_changed" });
}

async function launch(steps: readonly RunStep[]) {
  const made = application(id, "Tideline", "queued");
  const core = fakeCore({ applications: [{ ...made, card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false } }] });
  core.answers.set("apply.get", formOf(id, { going }));
  core.answers.set("operations.get", runOf("op-1", "filling"));
  says(core, steps);
  core.live.hold(live);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  fakeScreen({ width: 676, height: 540 });
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  await user.click(await screen.findByRole("button", { name: /Backend Engineer/ }));
  await user.click(await screen.findByRole("button", { name: "Open live view" }));
  const log = await screen.findByRole("list", { name: "What the app does" });
  return { core, user, log };
}

/** What each row of the log says, top to bottom. */
function rows(log: HTMLElement): string[] {
  return [...log.children].map((row) => [...row.querySelectorAll(":scope > div > p")].map((line) => line.textContent).join(" | "));
}

function rowOf(log: HTMLElement, title: string): HTMLElement {
  const row = within(log).getByText(title).closest("li");
  if (row === null) throw new Error(`no row says ${title}`);
  return row;
}

async function ends(core: FakeCore, status: FormRun["status"], steps: readonly RunStep[]): Promise<void> {
  says(core, steps, at(9, 42, 6));
  core.live.hold();
  core.answers.set("apply.get", formOf(id, { runs: [{ ...run, status }] }));
  await moves();
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "succeeded", progress: null, progress_note: null, error_code: null });
}

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

test("the log lists what the app did, what it does now and every step up to Submit", async () => {
  const { core, log } = await launch(filling);
  await waitFor(() =>
    expect(rows(log)).toEqual([
      "9:38:40 AM | Opened the form",
      "9:38:44 AM | Page 1",
      "Next | Next page | Its steps show when it opens.",
      "Press Submit | This is the point of no return.",
    ]),
  );
  expect(within(rowOf(log, "Opened the form")).getByRole("img", { name: "Done" })).toBeTruthy();
  const page = log.children[1] as HTMLElement;
  expect(page.getAttribute("aria-current")).toBe("step");
  expect(log.querySelectorAll("[aria-current]")).toHaveLength(1);
  const fields = within(page).getAllByRole("listitem").map((one) => one.textContent);
  expect(fields).toEqual(["Emailasha@example.comYour details", "Phone555 0100Your detailsTyping now", "Why us?Writing now", "Notice period"]);
  expect(within(page).getAllByRole("img").map((one) => one.title)).toEqual(["Read back at 9:38:51 AM"]);
  expect(within(page).getAllByText("Your details")[0]?.title).toBe("From your applicant details");
  expect(within(page).getByText("asha@example.com").title).toBe("asha@example.com");
  expect(within(page).getByText("Email").title).toBe("About you");
  expect(within(page).getByText("Phone").title).toBe("");
  expect(await violations()).toEqual([]);
  expect(core.reported).toEqual([]);
});

test.each([
  ["next_page_or_submit", "Next | Next page or Submit | The button on this page decides. Submit is the point of no return."],
  ["next_page_or_stop", "Next | Next page, or stop before Submit | This run sends nothing."],
  ["stop_before_submit", "Next | Stop before Submit | This run sends nothing."],
] as const)("the last planned step %s says what the app knows of it", async (kind, line) => {
  const { log } = await launch([step("opened", "done"), step(kind, "planned")]);
  await waitFor(() => expect(rows(log).at(-1)).toBe(line));
});

test("a field that the form did not take says so, and a field left empty has no mark", async () => {
  const left = field("Referral code", "empty", { source: "left_empty" });
  const lost = field("City", "failed", { answer: "Pune", source: "resume" });
  const { log } = await launch([step("page", "now", { page: 2, fields: [left, lost] })]);
  await waitFor(() => expect(within(log.children[0] as HTMLElement).getAllByRole("listitem").map((one) => one.textContent)).toEqual(["Referral codeLeft empty", "CityPuneYour resumeThe form did not take it"]));
  expect(within(log).queryAllByRole("img")).toEqual([]);
});

test("the log follows the run, and reads once more for any number of changes that come while it reads", async () => {
  const { core, log } = await launch([step("opening", "now"), step("next_page", "planned"), step("submit", "planned")]);
  await waitFor(() => expect(rows(log)[0]).toBe("9:38:40 AM | Opening the form"));
  const first = log.children[0];
  const reads = () => core.sent.filter(({ name }) => name === "apply.steps");
  expect(new Set(reads().map(({ input }) => (input as { id: string }).id))).toEqual(new Set([id]));
  const before = reads().length;
  let answer = (): void => undefined;
  core.holds.set("apply.steps", new Promise((go) => { answer = () => go(undefined); }));
  for (let change = 0; change < 5; change += 1) await moves();
  expect(reads()).toHaveLength(before + 1);
  says(core, filling);
  core.holds.clear();
  answer();
  await waitFor(() => expect(rows(log)[1]).toBe("9:38:44 AM | Page 1"));
  expect(reads()).toHaveLength(before + 2);
  expect(log.children[0]).toBe(first);
});

test("the log keeps the field of now in sight, until the user points at the log", async () => {
  const { core, log } = await launch(filling);
  await waitFor(() => expect(within(log).getByText("Typing now")).toBeTruthy());
  const brought: (string | undefined)[] = [];
  vi.spyOn(HTMLElement.prototype, "scrollIntoView").mockImplementation(function (this: HTMLElement) {
    brought.push(this.querySelector("span > span")?.textContent ?? undefined);
  });
  const typesNotice = [step("opened", "done"), step("page", "now", { page: 1, fields: [email, { ...phone, state: "filled" }, { ...why, state: "planned" }, { ...notice, state: "typing" }] })];
  says(core, typesNotice);
  await moves();
  await waitFor(() => expect(brought).toEqual(["Notice period"]));
  const matches = vi.spyOn(log, "matches").mockReturnValue(true);
  says(core, filling);
  await moves();
  await waitFor(() => expect(within(log).getByText("Writing now")).toBeTruthy());
  expect(matches).toHaveBeenCalledWith(":hover");
  expect(brought).toEqual(["Notice period"]);
});

test("while the candidate has the page, the log waits at that step and can hand the page back", async () => {
  const taken = [step("opened", "done"), step("page", "waiting", { page: 1, fields: [email, notice] }), step("taken", "waiting", { at: at(9, 41, 22) }), step("submit", "planned")];
  const { core, user, log } = await launch(taken);
  await waitFor(() => expect(core.live.shown()).toBeDefined());
  core.live.hold({ ...live, is_taken: true });
  await moves();
  await waitFor(() => expect(rows(log)[2]).toBe("9:41:22 AM | You took control"));
  expect(log.children[2]?.getAttribute("aria-current")).toBe("step");
  expect(log.querySelectorAll("[aria-current]")).toHaveLength(1);
  await waitFor(() => expect(within(log).getAllByRole("button")).toHaveLength(1));
  expect(await violations()).toEqual([]);
  await user.click(within(log).getByRole("button", { name: "Hand back" }));
  await waitFor(() => expect(core.sent.filter(({ name }) => name === "browser.hand_back").map(({ input }) => input)).toEqual([{ page: 7 }]));
});

test.each([
  ["submitted", "Sent. The employer has it.", 1],
  ["cancelled", "Not sent. You stopped it.", 0],
  ["failed", "Not sent. The app could not fill the form.", 0],
] as const)("a run that ends as %s ends the log with that, and plans nothing more", async (status, words, marks) => {
  const { core, log } = await launch(filling);
  await ends(core, status, [step("page", "done", { page: 1 })]);
  await waitFor(() => expect(rows(log)).toEqual(["9:38:40 AM | Page 1", `9:42:06 AM | ${words}`]));
  expect(within(log.children[1] as HTMLElement).queryAllByRole("img")).toHaveLength(marks);
  expect(within(log).queryAllByRole("button")).toEqual([]);
  expect(await violations()).toEqual([]);
});

test("a run that may have sent the form ends the log with the question whether it arrived", async () => {
  const { core, user, log } = await launch(filling);
  await ends(core, "unconfirmed", [step("pressed", "done")]);
  await waitFor(() => expect(rows(log)).toEqual(["9:38:40 AM | Pressed Submit | This was the point of no return.", "9:42:06 AM | The app pressed submit and can't tell if it went out."]));
  for (const action of ["apply.settle", "apply.get"]) core.answers.set(action, formOf(id, { runs: [run] }));
  await user.click(within(log).getByRole("button", { name: "Yes, they have it" }));
  await waitFor(() => expect(rows(log)[1]).toBe("9:42:06 AM | Sent. The employer has it."));
  expect(core.sent.filter(({ name }) => name === "apply.settle").map(({ input }) => input)).toEqual([{ run_id: "run-1", sent: true }]);
});

test("steps that do not open say so, and Try again reads them", async () => {
  const { core, user, log } = await launch([]);
  core.refusals.set("apply.steps", { code: "store_busy", detail: "" });
  await moves();
  const failure = within(await screen.findByRole("alert"));
  expect(failure.getByText("The steps did not open")).toBeTruthy();
  core.refusals.clear();
  says(core, filling);
  await user.click(failure.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(log.children).toHaveLength(4));
  expect(screen.queryByRole("alert")).toBeNull();
});

test("the core reads no steps once the user leaves the live view, and a form that waits its turn has no log", async () => {
  const { core, user } = await launch(filling);
  core.answers.set("apply.get", formOf(id, { going: { ...going, state: "queued" } }));
  core.live.hold();
  says(core, []);
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "queued", progress: null, progress_note: null, error_code: null });
  await waitFor(() => expect(screen.queryByRole("list", { name: "What the app does" })).toBeNull());
  await user.click(screen.getByRole("button", { name: "Discover" }));
  const reads = () => core.sent.filter(({ name }) => name === "apply.steps").length;
  const before = reads();
  await moves();
  await waitFor(() => expect(core.sent.at(-1)?.name).toBe("browser.pages"));
  expect(reads()).toBe(before);
});
