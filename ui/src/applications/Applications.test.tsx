/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, expect, test, vi } from "vitest";
import { type Event, eventChannel } from "../api/types";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { application } from "../tests/tracker";

const broke = { code: "store_failed", detail: "the disk is full" };

async function launch(core: FakeCore = fakeCore(), nav = "Applications") {
  mockIPC(core.answer);
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: nav }));
  return { core, user };
}

function three(): FakeCore {
  return fakeCore({
    applications: [application(), application("Staff Engineer", "Lumen Health", "interviewing"), application("Data Engineer", "Corvid Labs", "rejected")],
  });
}

function hold(core: FakeCore, action: string): () => void {
  let release = (): void => undefined;
  core.holds.set(
    action,
    new Promise((resolve) => {
      release = resolve;
    }),
  );
  return () => release();
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function column(name: string) {
  return within(screen.getByRole("region", { name }));
}

function cards(name: string): (string | null | undefined)[] {
  return column(name)
    .queryAllByRole("button")
    .map((card) => card.querySelector("strong")?.textContent);
}

async function openCard(user: ReturnType<typeof userEvent.setup>, title: string) {
  await user.click(await screen.findByRole("button", { name: new RegExp(title) }));
  return within(await screen.findByRole("dialog", { name: "Application" }));
}

test.each([
  [86, "text-goodInk"],
  [78, "text-warnInk"],
  [40, "text-bad"],
])("ui.md section 3.5: a card's score of %s is in the tone it has in Discover", async (score, tone) => {
  const scored = application();
  await launch(fakeCore({ applications: [{ ...scored, card: { ...scored.card, score } }] }));
  expect([...(await screen.findByTitle("How well the job fits you, of 100")).classList]).toContain(tone);
});

function field(name: string): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("textbox", { name });
}

async function violations(): Promise<string[]> {
  const { violations: found } = await axe.run(document, {
    runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] },
    rules: { "color-contrast": { enabled: false } },
  });
  return found.map(({ id, nodes }) => `${id}: ${nodes.map(({ html }) => html).join(" ")}`);
}

function cleanUp(): void {
  clearMocks();
  vi.unstubAllGlobals();
}

afterEach(cleanUp);

test("with no application, the screen says so and its button opens the form", async () => {
  const { user } = await launch();
  expect(await screen.findByRole("heading", { name: "Applications", level: 1 })).toBeTruthy();
  expect(screen.getByText("No applications yet")).toBeTruthy();
  expect(screen.queryByText("none yet")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Add application" }));
  expect(screen.getByRole("dialog", { name: "Add an application you sent yourself" })).toBeTruthy();
});

test("the board groups each application under its stage, counts those in progress, and an empty stage says what it waits for", async () => {
  await launch(three());
  await screen.findByRole("region", { name: "Applied" });
  expect(cards("Applied")).toEqual(["Backend Engineer"]);
  expect(cards("Interviewing")).toEqual(["Staff Engineer"]);
  expect(column("Offer").getByText("Your first offer lands here.")).toBeTruthy();
  expect(column("Applied").getByRole("button").textContent).toContain("Sent Nov 28");
  expect(screen.getByText("2 in progress")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Applications", current: "page" }).textContent).toBe("Applications2");
});

test("ui.md section 4.5: a card narrower than the board draws has its title below the avatar and the score, where a long word fits", async () => {
  const { card, ...rest } = application("Forward Deployed Engineer");
  await launch(fakeCore({ applications: [{ ...rest, card: { ...card, score: 88 } }] }));
  const score = await screen.findByTitle("How well the job fits you, of 100");
  const title = screen.getByText("Forward Deployed Engineer").parentElement;
  expect([...(score.closest("button")?.classList ?? [])]).toContain("@container");
  expect([...(score.parentElement?.classList ?? [])]).toContain("flex-wrap");
  expect([...(title?.classList ?? [])]).toEqual(expect.arrayContaining(["order-last", "basis-full", "@min-[182px]:order-none", "@min-[182px]:flex-1"]));
  expect([...score.classList]).toContain("ms-auto");
});

test("ui.md section 4.5: a company's name that the card cuts is whole in its tooltip", async () => {
  const { card, ...rest } = application("Forward Deployed Engineer");
  const company = "The Very Long Company of Northern Instruments";
  await launch(fakeCore({ applications: [{ ...rest, card: { ...card, company } }] }));
  expect((await screen.findByTitle(company)).textContent).toBe(company);
});

test("ui.md section 4.5: the badge of a job with no score stands where a score stands", async () => {
  await launch(fakeCore({ applications: [application("Forward Deployed Engineer")] }));
  const badge = within(await screen.findByRole("button", { name: /Forward Deployed Engineer/ })).getByTitle("Not scored. You logged this one yourself");
  expect([...badge.classList]).toContain("ms-auto");
});

test.each([
  ["a stage", "offer", null, /^Offer · /],
  ["a coding test", "interviewing", { kind: "assessment", received_at: 0, due_on: "2026-12-23" }, /^Coding test, due /],
  ["a reply", "interviewing", { kind: "interview", received_at: 0, due_on: null }, /^Replied /],
] as const)("ui.md section 4.5: %s with a date of another year wraps on a narrow card, and its date stays whole", async (_what, stage, news, words) => {
  const { card, ...rest } = application("Forward Deployed Engineer");
  await launch(fakeCore({ applications: [{ ...rest, card: { ...card, stage, news } }] }));
  const next = await within(screen.getByRole("main")).findByText(words);
  expect([...next.classList]).not.toContain("truncate");
});

test("SRI-82: a rejected application stays in sight, and Hide rejected says how many it hides, also in a search", async () => {
  const { user } = await launch(three());
  const hide = await screen.findByRole("switch", { name: "Hide rejected" });
  expect(hide.getAttribute("aria-checked")).toBe("false");
  expect(cards("Rejected")).toEqual(["Data Engineer"]);
  const detail = await openCard(user, "Backend Engineer");
  await user.selectOptions(await detail.findByRole("combobox", { name: "Where it stands" }), "Rejected");
  await waitFor(() => expect(cards("Rejected")).toEqual(["Backend Engineer", "Data Engineer"]));
  await user.click(detail.getByRole("button", { name: "Close" }));
  await user.click(hide);
  expect(screen.queryByRole("region", { name: "Rejected" })).toBeNull();
  expect(screen.getByText("Rejected, not shown: 2")).toBeTruthy();
  await user.type(screen.getByRole("searchbox"), "data");
  expect(screen.getByText("Rejected, not shown: 1")).toBeTruthy();
});

test("Seeking referral shows while it is empty, and holds each application that waits for a referral", async () => {
  await launch(three());
  await screen.findByRole("region", { name: "Applied" });
  expect(column("Seeking referral").getByText("Nothing waiting on a referral.")).toBeTruthy();
  cleanUp();
  await launch(fakeCore({ applications: [application("Staff Engineer", "Lumen Health", "seeking_referral")] }));
  await screen.findByRole("region", { name: "Seeking referral" });
  expect(cards("Seeking referral")).toEqual(["Staff Engineer"]);
});

function unsent(): FakeCore {
  const made = application("Backend Engineer", "Tideline", "queued");
  return fakeCore({ applications: [{ ...made, card: { ...made.card, origin: "discovered", applied_at: null, is_sent: false } }, application("Staff Engineer", "Lumen Health", "interviewing")] });
}

test("SRI-81: an application started by mistake goes with 1 press, and Undo brings it back", async () => {
  const { core, user } = await launch(unsent());
  const detail = await openCard(user, "Backend Engineer");
  await user.click(await detail.findByRole("button", { name: "Remove" }));
  expect(await screen.findByText("Backend Engineer at Tideline is back in Discover. Nothing was sent.")).toBeTruthy();
  await waitFor(() => expect(cards("Queued")).toEqual([]));
  expect(screen.queryByRole("dialog", { name: "Application" })).toBeNull();
  expect(sent(core, "applications.remove")).toEqual([{ id: "Backend Engineer" }]);
  expect(await violations()).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Undo" }));
  await waitFor(() => expect(cards("Queued")).toEqual(["Backend Engineer"]));
  expect(screen.queryByText("Backend Engineer at Tideline is back in Discover. Nothing was sent.")).toBeNull();
});

test("SRI-218: an Undo says that the application comes back while the core works on it, and a refused one says so", async () => {
  const core = unsent();
  const { user } = await launch(core);
  const detail = await openCard(user, "Backend Engineer");
  await user.click(await detail.findByRole("button", { name: "Remove" }));
  const undo = await screen.findByRole("button", { name: "Undo" });
  const answer = hold(core, "applications.restore");
  core.refusals.set("applications.restore", { code: "store_failed", detail: "" });
  await user.click(undo);
  const line = screen.getByText("Coming back.").closest<HTMLElement>("[role=status]");
  expect(line?.textContent).toBe("Coming back. Backend Engineer at Tideline.");
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  expect(await violations()).toEqual([]);
  answer();
  const alert = within(await screen.findByRole("alert"));
  expect(alert.getByRole("heading", { name: "The application did not come back" })).toBeTruthy();
  expect(screen.queryByText("Coming back.")).toBeNull();
  core.refusals.clear();
  await user.click(alert.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(cards("Queued")).toEqual(["Backend Engineer"]));
  expect(screen.queryByText("Coming back.")).toBeNull();
});

test("a removal the core refuses says so, and the card stays", async () => {
  const core = unsent();
  core.refusals.set("applications.remove", { code: "already_sent", detail: "" });
  const { user } = await launch(core);
  const detail = await openCard(user, "Backend Engineer");
  await user.click(await detail.findByRole("button", { name: "Remove" }));
  const alert = within(await screen.findByRole("alert"));
  expect(alert.getByRole("heading", { name: "The application did not go away" })).toBeTruthy();
  expect(cards("Queued")).toEqual(["Backend Engineer"]);
  core.refusals.clear();
  await user.click(alert.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(cards("Queued")).toEqual([]));
});

test("SRI-81: an application that went out is archived, never removed, and Show archived finds it again", async () => {
  const { core, user } = await launch(unsent());
  const detail = await openCard(user, "Staff Engineer");
  const archive = await detail.findByRole("button", { name: "Archive" });
  expect(detail.queryByRole("button", { name: "Remove" })).toBeNull();
  expect(screen.queryByRole("switch", { name: "Show archived" })).toBeNull();
  await user.click(archive);
  await waitFor(() => expect(cards("Interviewing")).toEqual([]));
  expect(screen.getByText("1 in progress")).toBeTruthy();
  await user.click(screen.getByRole("switch", { name: "Show archived" }));
  expect(cards("Interviewing")).toEqual(["Staff Engineer"]);
  expect(column("Interviewing").getByText("Archived")).toBeTruthy();
  const again = await openCard(user, "Staff Engineer");
  await user.click(await again.findByRole("button", { name: "Bring back" }));
  expect(await again.findByRole("button", { name: "Archive" })).toBeTruthy();
  expect(sent(core, "applications.restore")).toEqual([{ id: "Staff Engineer" }]);
  await waitFor(() => expect(column("Interviewing").queryByText("Archived")).toBeNull());
});

test("a resume saved elsewhere shows on the board, because the screen asks again each time it opens", async () => {
  const { core, user } = await launch(unsent());
  await screen.findByRole("region", { name: "Queued" });
  await user.click(screen.getByRole("button", { name: /^My resume/ }));
  const before = sent(core, "applications.list").length;
  await user.click(screen.getByRole("button", { name: /^Applications/ }));
  await waitFor(() => expect(sent(core, "applications.list")).toHaveLength(before + 1));
});

test("the search keeps the applications whose title or company holds the words, in any case", async () => {
  const { user } = await launch(three());
  await user.type(await screen.findByRole("searchbox", { name: "Search applications by title or company" }), " lumen ");
  expect(cards("Interviewing")).toEqual(["Staff Engineer"]);
  expect(cards("Applied")).toEqual([]);
  expect(column("Applied").getByText("No match here.")).toBeTruthy();
  await user.clear(screen.getByRole("searchbox"));
  await user.type(screen.getByRole("searchbox"), "BACKEND");
  expect(cards("Applied")).toEqual(["Backend Engineer"]);
});

test("a list that does not open says why, and Try again opens it", async () => {
  const core = three();
  core.refusals.set("applications.list", broke);
  const { user } = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "Your applications did not open" })).toBeTruthy();
  core.refusals.clear();
  await user.click(within(alert).getByRole("button", { name: "Try again" }));
  expect(await screen.findByRole("region", { name: "Applied" })).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});

/** The button that ends the form for an application of the user's own. */
function last(): HTMLButtonElement {
  return within(screen.getByRole("dialog")).getByRole("button", { name: "Add application" });
}

test("the user logs an application with its link, stage and date, and its card stands under that stage", async () => {
  const { core, user } = await launch();
  await user.click(await screen.findByRole("button", { name: "Add application" }));
  expect(document.activeElement).toBe(field("Link to the posting, or paste the text below"));
  const log = last();
  expect(log.disabled).toBe(true);
  await user.type(field("Link to the posting, or paste the text below"), "https://tideline.example/jobs/7");
  await user.type(field("Job title"), "Backend Engineer");
  expect(log.disabled).toBe(true);
  await user.type(field("Company"), "Tideline");
  const stage = screen.getByRole<HTMLSelectElement>("combobox", { name: "Where it stands" });
  expect([...stage.options].map(({ text }) => text)).toEqual(["Applied", "Interviewing", "Offer", "Rejected"]);
  await user.selectOptions(stage, "Interviewing");
  fireEvent.change(screen.getByLabelText("Date you sent it"), { target: { value: "2026-11-28" } });
  await user.type(field("Notes, if any"), "Asha sent me the link.");
  await user.click(log);
  await waitFor(() => expect(cards("Interviewing")).toEqual(["Backend Engineer"]));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(sent(core, "applications.add_manual")).toEqual([
    {
      title: "Backend Engineer",
      company: "Tideline",
      stage: "interviewing",
      applied_at: new Date(2026, 10, 28).getTime(),
      url: "https://tideline.example/jobs/7",
      text: "",
      notes: "Asha sent me the link.",
    },
  ]);
});

test.each([
  ["no date", ""],
  ["a day that has not come", "2999-01-01"],
])("with %s, the last button stays off", async (_what, date) => {
  const { user } = await launch();
  await user.click(await screen.findByRole("button", { name: "Add application" }));
  await user.type(field("Job title"), "Backend Engineer");
  await user.type(field("Company"), "Tideline");
  const log = last();
  expect(log.disabled).toBe(false);
  fireEvent.change(screen.getByLabelText("Date you sent it"), { target: { value: date } });
  expect(log.disabled).toBe(true);
});

test("a rejected application the user logs shows at once", async () => {
  const { user } = await launch(three());
  await user.click(await screen.findByRole("button", { name: "Add application" }));
  await user.type(field("Job title"), "Platform Engineer");
  await user.type(field("Company"), "Northwind");
  await user.selectOptions(screen.getByRole("combobox", { name: "Where it stands" }), "Rejected");
  await user.click(last());
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(cards("Rejected")).toEqual(["Platform Engineer", "Data Engineer"]);
});

test("an application the core refuses keeps the form and its words, and names the reason", async () => {
  const core = fakeCore();
  core.refusals.set("applications.add_manual", { code: "no_identity", detail: "neither" });
  const { user } = await launch(core);
  await user.click(await screen.findByRole("button", { name: "Add application" }));
  await user.type(field("Job title"), "Backend Engineer");
  await user.type(field("Company"), "Tideline");
  await user.click(last());
  expect((await screen.findByRole("alert")).textContent).toContain("Nothing here names the job.");
  expect(field("Job title").value).toBe("Backend Engineer");
  core.refusals.clear();
  await user.type(field("The posting's text"), "We build tide tables.");
  await user.click(last());
  await waitFor(() => expect(cards("Applied")).toEqual(["Backend Engineer"]));
});

test("Cancel, Close and the Escape key each leave the form with nothing logged", async () => {
  const { core, user } = await launch();
  for (const leave of ["Cancel", "Close", "Escape"]) {
    await user.click(await screen.findByRole("button", { name: "Add application" }));
    const dialog = screen.getByRole("dialog");
    if (leave === "Escape") fireEvent(dialog, new Event("cancel", { cancelable: true }));
    else await user.click(within(dialog).getByRole("button", { name: leave }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  }
  expect(sent(core, "applications.add_manual")).toEqual([]);
});

test("an application opens with its company, place and history, and its posting opens in the browser", async () => {
  const { core, user } = await launch(three());
  const detail = await openCard(user, "Backend Engineer");
  expect(await detail.findByText("Tideline · Pune · you logged it on Nov 30, 2026")).toBeTruthy();
  expect(detail.getAllByRole("listitem").map((event) => event.querySelector("p")?.textContent)).toEqual(["You logged this application"]);
  await user.click(detail.getByRole("button", { name: "Open posting" }));
  await waitFor(() => expect(sent(core, "app.open_external")).toEqual([{ url: "https://tideline.example/jobs/7" }]));
});

test("a posting the browser does not open says so in the application", async () => {
  const core = three();
  core.refusals.set("app.open_external", { code: "link_not_opened", detail: "no browser" });
  const { user } = await launch(core);
  const detail = await openCard(user, "Backend Engineer");
  await user.click(await detail.findByRole("button", { name: "Open posting" }));
  expect(within(await detail.findByRole("alert")).getByRole("heading", { name: "The posting did not open" })).toBeTruthy();
});

test("R12.23: each reply to a referral ask is 1 row of the history, with who wrote it and their first line", async () => {
  const made = application();
  const event = { kind: "person_replied", from_stage: null, to_stage: null, made_by: "app", mail: null, form: null, answer: null } as const;
  const core = fakeCore({ applications: [{ ...made, history: [{ ...event, at: 9, reply: { name: "Mira K.", quote: "Happy to refer you.", answer: "yes" } }, ...made.history] }] });
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  const detail = await openCard(user, "Backend Engineer");
  await detail.findByText("Mira K. said yes to a referral");
  expect(detail.getAllByRole("listitem")[0]?.textContent).toContain('They replied: "Happy to refer you."The app');
  const history = [
    { ...event, at: 11, reply: { name: "Dev P.", quote: "Which role?", answer: "other" } },
    { ...event, at: 10, reply: { name: "Ada W.", quote: "Sorry, we are not hiring.", answer: "no" } },
    ...made.history,
  ] as const;
  core.answers.set("applications.get", { ...made, history });
  await emit(eventChannel, { type: "operation.changed", id: "reply-1", kind: "referral_reply", state: "succeeded", progress: null, progress_note: null, error_code: null } satisfies Event);
  await detail.findByText("Dev P. wrote back about a referral");
  expect(detail.getByText("Ada W. said no to a referral")).toBeTruthy();
});

test("R11.38: the history says what the form that went out said of a referral, and that another job gets No", async () => {
  const made = application();
  const event = { kind: "referral_answered", from_stage: null, to_stage: null, made_by: "app", mail: null, form: null, reply: null, at: 9 } as const;
  const core = fakeCore({ applications: [{ ...made, history: [{ ...event, answer: { question: "Were you referred by an employee?", answer: "Yes, Mira K." } }, ...made.history] }] });
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Applications" }));
  const detail = await openCard(user, "Backend Engineer");
  await detail.findByText('Answered "Were you referred by an employee?": Yes, Mira K.');
  expect(detail.getByText(`From this job's referral record. Another job at ${made.card.company} gets No until someone says yes to it.`)).toBeTruthy();
});

test("a new stage moves the card and adds a line to the history", async () => {
  const { core, user } = await launch(three());
  const detail = await openCard(user, "Backend Engineer");
  const stage = await detail.findByRole<HTMLSelectElement>("combobox", { name: "Where it stands" });
  await user.selectOptions(stage, "Offer");
  await waitFor(() => expect(detail.getAllByRole("listitem")).toHaveLength(2));
  const [moved] = detail.getAllByRole("listitem");
  expect(moved?.textContent).toContain("Moved to Offer");
  expect(moved?.textContent).toContain("From Applied");
  expect(stage.value).toBe("offer");
  expect(sent(core, "applications.move")).toEqual([{ id: "Backend Engineer", stage: "offer" }]);
  await user.click(detail.getByRole("button", { name: "Close" }));
  expect(cards("Offer")).toEqual(["Backend Engineer"]);
  expect(cards("Applied")).toEqual([]);
});

test("a move the core refuses puts the old stage back, and Save again moves it", async () => {
  const core = three();
  core.refusals.set("applications.move", broke);
  const { user } = await launch(core);
  const detail = await openCard(user, "Backend Engineer");
  const stage = await detail.findByRole<HTMLSelectElement>("combobox", { name: "Where it stands" });
  await user.selectOptions(stage, "Offer");
  const alert = within(await detail.findByRole("alert"));
  expect(alert.getByRole("heading", { name: "Where it stands did not save" })).toBeTruthy();
  expect(stage.value).toBe("applied");
  core.refusals.clear();
  await user.click(alert.getByRole("button", { name: "Save again" }));
  await waitFor(() => expect(stage.value).toBe("offer"));
  expect(detail.queryByRole("alert")).toBeNull();
});

test("notes save as the user writes, in 1 call for all the words written while a save runs", async () => {
  const core = three();
  const release = hold(core, "applications.update");
  const { user } = await launch(core);
  const detail = await openCard(user, "Backend Engineer");
  const notes = await detail.findByRole<HTMLTextAreaElement>("textbox", { name: "Your notes" });
  await user.type(notes, "Call");
  expect(notes.value).toBe("Call");
  core.holds.clear();
  release();
  await detail.findByText(/^Saved /);
  expect(sent(core, "applications.update")).toEqual([
    { id: "Backend Engineer", notes: "C" },
    { id: "Backend Engineer", notes: "Call" },
  ]);
});

test("notes that did not save stay on the screen after the application closes, and Save again keeps them", async () => {
  const core = three();
  core.refusals.set("applications.update", broke);
  const { user } = await launch(core);
  let detail = await openCard(user, "Backend Engineer");
  await user.type(await detail.findByRole("textbox", { name: "Your notes" }), "Call Rahul");
  await detail.findByRole("alert");
  await user.click(detail.getByRole("button", { name: "Close" }));
  detail = await openCard(user, "Backend Engineer");
  expect((await detail.findByRole<HTMLTextAreaElement>("textbox", { name: "Your notes" })).value).toBe("Call Rahul");
  core.refusals.clear();
  await user.click(within(detail.getByRole("alert")).getByRole("button", { name: "Save again" }));
  await detail.findByText(/^Saved /);
  expect(sent(core, "applications.update").at(-1)).toEqual({ id: "Backend Engineer", notes: "Call Rahul" });
});

test("an application the app no longer has says so when it opens", async () => {
  const core = three();
  core.refusals.set("applications.get", { code: "unknown_application", detail: "gone" });
  const { user } = await launch(core);
  const detail = await openCard(user, "Backend Engineer");
  expect((await detail.findByRole("alert")).textContent).toContain("The app no longer has this application.");
  expect(detail.queryByRole("textbox")).toBeNull();
});

test("an application that answers after the user opened another one does not take its place", async () => {
  const core = three();
  const release = hold(core, "applications.get");
  const { user } = await launch(core);
  const first = await openCard(user, "Backend Engineer");
  await user.click(first.getByRole("button", { name: "Close" }));
  const second = await openCard(user, "Staff Engineer");
  release();
  expect(await second.findByText(/^Lumen Health · Pune/)).toBeTruthy();
  expect(second.queryByText(/Tideline/)).toBeNull();
});

test.each([
  ["en", "Applications"],
  ["ar", "طلبات التوظيف"],
] as const)("R1.18: axe finds no WCAG 2.2 AA violation on the board, an application and the form in %s", async (language, nav) => {
  const core = fakeCore({ settings: { language }, applications: [application(), application("Staff Engineer", "Lumen Health", "offer")] });
  const { user } = await launch(core, nav);
  await screen.findAllByRole("region");
  expect(await violations()).toEqual([]);
  await user.click(screen.getByRole("button", { name: /Backend Engineer/ }));
  await screen.findByRole("textbox");
  expect(await violations()).toEqual([]);
  await user.click(within(screen.getByRole("dialog")).getAllByRole("button").at(-1) as HTMLElement);
  await user.click(within(screen.getByRole("main")).getAllByRole("button")[0] as HTMLElement);
  await screen.findByRole("dialog");
  expect(await violations()).toEqual([]);
});
