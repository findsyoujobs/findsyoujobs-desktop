/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel } from "../api/types";
import { Casey, type Pose } from "../Casey";
import { violations } from "../tests/axe";
import { chat, message } from "../tests/fake-chats";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { fit, job, jobList, row } from "../tests/jobs";
import { application } from "../tests/tracker";

async function launch(core: FakeCore = fakeCore()) {
  mockIPC(core.answer, { shouldMockEvents: true });
  const shown = fakeDisplay();
  await openPage();
  return { core, shown, user: userEvent.setup(), bubble: await screen.findByRole("button", { name: "Open Casey" }) };
}

async function openWindow(core?: FakeCore) {
  const { bubble, ...rest } = await launch(core);
  await rest.user.click(bubble);
  return { ...rest, bubble, casey: within(await screen.findByRole("dialog", { name: "Casey" })) };
}

type Window = ReturnType<typeof within>;

function box(casey: Window): HTMLInputElement {
  return casey.getByRole("textbox", { name: "Message Casey" });
}

function said(casey: Window): string[] {
  return [...casey.getByRole("log").querySelectorAll(":scope > p[dir=auto]")].map(({ textContent }) => textContent);
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function mouth(host: Element): string | null | undefined {
  return host.querySelector("svg")?.innerHTML;
}

function drawn(pose: Pose): string | null | undefined {
  const host = document.createElement("div");
  host.innerHTML = renderToStaticMarkup(<Casey width={46} pose={pose} />);
  return mouth(host);
}

function two(): FakeCore {
  const core = fakeCore();
  core.chats.keep(chat("Referral asks", { face: 0 }, [message("Ask Rhea."), message("Rhea said yes.", { role: "casey" })]), chat("Resume edits", { face: 7 }, [message("Cut page 2.")]));
  return core;
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("R13.16: the bubble counts the chats the user has not read, and Casey winks from it", async () => {
  const core = fakeCore();
  core.chats.keep(chat("Referral asks", { is_unread: true }), chat("Today", { is_unread: true }), chat("Resume edits"));
  const { bubble } = await launch(core);
  expect(await screen.findByText("2 unread Casey chats")).toBeTruthy();
  expect(mouth(bubble)).toBe(drawn("wink"));
  await emit(eventChannel, { type: "chat.changed", id: "Today" });
  core.chats.run("chats.read", { id: "Today" });
  await emit(eventChannel, { type: "chat.changed", id: "Today" });
  expect(await screen.findByText("1 unread Casey chat")).toBeTruthy();
});

test.each<[string, Pose, Parameters<typeof chat>[1]]>([
  ["thinks while a turn runs", "think", { turn: { operation_id: "turn-1", state: "running" }, mood: "think" }],
  ["is glad of a plan that is done, until the user has read it", "joy", { mood: "joy", is_unread: true }],
  ["winks once they have", "wink", { mood: "joy" }],
])("the bubble's Casey %s", async (_what, pose, card) => {
  const core = fakeCore();
  core.chats.keep(chat("Today", card));
  const { bubble } = await launch(core);
  await waitFor(() => expect(mouth(bubble)).toBe(drawn(pose)));
});

test("ui.md section 4.8: the bubble opens a new chat, which takes the keyboard, and Escape or a click beside it closes it", async () => {
  const { user, casey, bubble } = await openWindow();
  expect(await casey.findByText("A new chat. Ask me anything about your search.")).toBeTruthy();
  expect(casey.getByRole("heading", { name: "New chat" })).toBeTruthy();
  expect(casey.getByText("Casey · nothing running")).toBeTruthy();
  expect(document.activeElement).toBe(box(casey));
  screen.getByRole("dialog").dispatchEvent(new Event("cancel", { cancelable: true }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await user.click(bubble);
  await user.click(await screen.findByRole("dialog"));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await user.click(bubble);
  await user.click(await screen.findByRole("button", { name: "Minimize Casey" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a chat shows what each side said, and why Casey stopped in the user's words", async () => {
  const core = fakeCore();
  core.chats.keep(chat("Today", {}, [message("Find jobs."), message("", { role: "casey", error_code: "too_many_calls" })]));
  const { casey } = await openWindow(core);
  await waitFor(() => expect(said(casey)).toEqual(["Find jobs.", "Casey stopped after 8 actions in 1 turn. Tell it to go on."]));
});

test("each chat has its own face, its name and state, and what the user typed in it", async () => {
  const core = two();
  core.chats.keep(chat("Referral asks", { face: 0 }, [message("Ask Rhea.")]), chat("Today", { face: 5, turn: { operation_id: "turn-1", state: "running" } }), chat("Berlin", { face: 3, is_unread: true }), chat("Resume edits", { face: 7 }, [message("Cut page 2.")]));
  const { user, casey } = await openWindow(core);
  const faces = ["Referral asks, open", "Today, working", "Berlin, unread", "Resume edits"];
  expect(faces.map((name) => casey.getByRole("button", { name }).querySelector("span")?.style.getPropertyValue("--hue"))).toEqual(["15", "165", "105", "225"]);
  await user.type(box(casey), "Ask Dev too.");
  await user.click(casey.getByRole("button", { name: "Resume edits" }));
  await waitFor(() => expect(said(casey)).toEqual(["Cut page 2."]));
  expect(box(casey).value).toBe("");
  await user.click(casey.getByRole("button", { name: "Referral asks" }));
  expect(box(casey).value).toBe("Ask Dev too.");
});

test("ui.md section 8.8: a message goes out with the screen, Casey works on it for a counted time, and Stop ends the turn", async () => {
  vi.spyOn(Date, "now").mockReturnValue(Date.UTC(2026, 11, 31, 10));
  const { core, user, casey } = await openWindow();
  await casey.findByText("A new chat. Ask me anything about your search.");
  await user.click(casey.getByRole("button", { name: "Send" }));
  await user.type(box(casey), "  ");
  await user.keyboard("{Enter}");
  expect(sent(core, "chats.send")).toEqual([]);
  await user.clear(box(casey));
  await user.type(box(casey), "Find jobs in Pune.{Enter}");
  await emit(eventChannel, { type: "chat.changed", id: "chat-1" });
  expect(sent(core, "chats.send")).toEqual([{ id: "chat-1", text: "Find jobs in Pune.", sees: { screen: "discover", job_id: null, application_id: null } }]);
  await waitFor(() => expect(said(casey)).toEqual(["Find jobs in Pune."]));
  expect(casey.getByText("Casey · working for", { exact: false }).querySelector<HTMLElement>(".seconds")?.style.getPropertyValue("--since")).toBe("0s");
  expect(box(casey).placeholder).toBe("Casey is working. Type to add something.");
  await user.type(box(casey), "Remote is fine too.{Enter}");
  await waitFor(() => expect(sent(core, "chats.send")).toHaveLength(2));
  core.answers.set("operations.cancel", {});
  await user.click(casey.getByRole("button", { name: "Stop Casey" }));
  await waitFor(() => expect(sent(core, "operations.cancel")).toEqual([{ id: "turn-chat-1" }]));
  await emit(eventChannel, core.chats.stop("chat-1"));
  expect(await casey.findByRole("button", { name: "Send" })).toBeTruthy();
  expect(casey.getByRole("button", { name: "Find jobs in Pune., open" })).toBeTruthy();
  expect(casey.getByText("Casey · nothing running")).toBeTruthy();
});

test("a message that does not go out stays typed, and the window says why", async () => {
  const core = two();
  const { user, casey } = await openWindow(core);
  core.refusals.set("chats.send", { code: "no_model", detail: "no model does the work chat" });
  await user.type(box(casey), "Ask Dev too.{Enter}");
  expect((await casey.findByRole("alert")).textContent).toBe("No AI model is connected.");
  expect(box(casey).value).toBe("Ask Dev too.");
});

test("a chat that does not open says why and opens again, and so does a new one", async () => {
  const core = fakeCore();
  core.refusals.set("chats.new", { code: "store_failed", detail: "the disk is full" });
  const { user, casey } = await openWindow(core);
  expect(await casey.findByText("This chat did not open")).toBeTruthy();
  expect(box(casey).readOnly).toBe(true);
  core.refusals.clear();
  core.refusals.set("chats.get", { code: "store_failed", detail: "the disk is full" });
  await user.click(casey.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(box(casey).readOnly).toBe(false));
  await casey.findByText("This chat did not open");
  core.refusals.clear();
  await user.click(casey.getByRole("button", { name: "Try again" }));
  expect(await casey.findByText("A new chat. Ask me anything about your search.")).toBeTruthy();
});

test("Casey says what it sees: the application the user opened, or the screen alone", async () => {
  const { core, user, bubble } = await launch(fakeCore({ applications: [application()] }));
  await user.click(screen.getByRole("button", { name: /^Applications/ }));
  await user.click(await screen.findByRole("button", { name: /Backend Engineer/ }));
  await user.click(bubble);
  const casey = within(await screen.findByRole("dialog", { name: "Casey" }));
  expect(await casey.findByText("Casey sees: Applications, Backend Engineer at Tideline")).toBeTruthy();
  await waitFor(() => expect(box(casey).readOnly).toBe(false));
  await user.type(box(casey), "Is it stuck?{Enter}");
  await waitFor(() => expect(sent(core, "chats.send")).toMatchObject([{ sees: { screen: "applications", application_id: "Backend Engineer", job_id: null } }]));
  await user.click(casey.getByRole("button", { name: "Minimize Casey" }));
  await user.click(screen.getByRole("button", { name: "Settings" }));
  await user.click(bubble);
  expect(await screen.findByText("Casey sees: Settings")).toBeTruthy();
});

test.each([
  [true, "Autopilot submits once every field is filled and read back. Change it in Settings, Applying."],
  [false, "Submit on autopilot is off, so an application waits for your click. Change it in Settings, Applying."],
])("R13.15: with Submit on autopilot %s, the footer says so", async (autopilot_apply, line) => {
  const { casey } = await openWindow(fakeCore({ settings: { autopilot_apply } }));
  expect(casey.getByText(line)).toBeTruthy();
});

const day = 86_400_000;
const engineer = { id: "1", title: "AI Engineer", company: "Halcyon Labs" };

/** A core whose Discover opens on the AI Engineer job at Halcyon Labs. */
function hiring(more: Parameters<typeof job>[0] = {}): FakeCore {
  const core = fakeCore();
  core.answers.set("jobs.list", jobList([row("1", "AI Engineer")]));
  core.answers.set("jobs.get", job(more));
  core.chats.know(engineer);
  return core;
}

function rows(casey: Window): (string | null)[] {
  return casey.getAllByRole("button").filter((button: HTMLElement) => button.hasAttribute("aria-current")).map((button: HTMLElement) => button.getAttribute("aria-label"));
}

test("ui.md section 4.8: the window grows to the whole width, goes back with its list of chats, and folds the list to faces", async () => {
  const { user, casey } = await openWindow(two());
  await casey.findByText("Rhea said yes.");
  expect(rows(casey)).toEqual(["Referral asks, open", "Resume edits"]);
  expect(casey.queryByRole("heading", { name: "Chats" })).toBeNull();
  await user.click(casey.getByRole("button", { name: "Expand Casey" }));
  expect(casey.getByRole("heading", { name: "Chats" })).toBeTruthy();
  await user.click(casey.getByRole("button", { name: "Shrink Casey back to the side" }));
  expect(casey.getByRole("heading", { name: "Chats" })).toBeTruthy();
  expect(casey.getByRole("button", { name: "Expand Casey" })).toBeTruthy();
  await user.click(casey.getByRole("button", { name: "Collapse the chat list" }));
  expect(casey.queryByRole("heading", { name: "Chats" })).toBeNull();
});

test("a window that turns narrow shows the faces alone and nothing to grow", async () => {
  const { user, shown, casey } = await openWindow(two());
  await user.click(casey.getByRole("button", { name: "Expand Casey" }));
  shown.change({ width: 1000 });
  await waitFor(() => expect(rows(casey)).toEqual(["Referral asks, open", "Resume edits"]));
  expect(casey.queryByRole("button", { name: "Expand Casey" })).toBeNull();
  expect(casey.queryByRole("heading", { name: "Chats" })).toBeNull();
});

test("the list says of each chat what came last, which one works, and which is about the job on the screen", async () => {
  const core = hiring();
  core.chats.keep(
    chat("Today", { turn: { operation_id: "turn-1", state: "running" }, last_text: "I look for jobs." }, [message("Find jobs.")]),
    chat("Halcyon", { title: "", job: engineer, last_text: "The pay is fair." }),
    chat("Berlin", { is_unread: true, last_error: "too_many_calls" }, [message("Find jobs in Berlin.")]),
  );
  const { user, bubble } = await launch(core);
  await screen.findByRole("heading", { name: "AI Engineer", level: 2 });
  await user.click(bubble);
  const casey = within(await screen.findByRole("dialog", { name: "Casey" }));
  await user.click(casey.getByRole("button", { name: "Expand Casey" }));
  await user.click(casey.getByRole("button", { name: "New chat" }));
  await casey.findByRole("heading", { name: "New chat" });
  await emit(eventChannel, { type: "chat.changed", id: "chat-4" });
  await waitFor(() => expect(rows(casey)[0]).toBe("New chat, open"));
  expect(rows(casey).slice(1)).toEqual([
    "Today, working, I look for jobs.",
    "AI Engineer at Halcyon Labs, Halcyon Labs · The pay is fair.",
    "Berlin, unread, Casey stopped after 8 actions in 1 turn. Tell it to go on.",
  ]);
  expect(within(casey.getByRole("button", { name: /^Today/ })).getByText("Working")).toBeTruthy();
  expect(within(casey.getByRole("button", { name: /^AI Engineer/ })).getByText("This job")).toBeTruthy();
});

test("chats that nothing changed for 3 days wait under their count, and the next page comes on request", async () => {
  const core = fakeCore();
  const old = Array.from({ length: 33 }, (_, at) => chat(`Old ${at}`, { updated_at: Date.now() - 4 * day, is_unread: at === 0 }));
  core.chats.keep(chat("Today", {}, [message("Find jobs.")]), chat("Yesterday", { updated_at: Date.now() - day }), ...old);
  const { user, casey } = await openWindow(core);
  expect(rows(casey)).toEqual(["Today, open", "Yesterday", "Old 0, unread"]);
  const older = casey.getByRole("button", { name: "Show older conversations" });
  expect(older.textContent).toBe("32");
  await user.click(older);
  expect(rows(casey)).toHaveLength(30);
  await user.click(casey.getAllByRole("button", { name: "Show older conversations" })[1]);
  await waitFor(() => expect(rows(casey)).toHaveLength(35));
  expect(casey.getAllByRole("button", { name: "Show older conversations" })).toHaveLength(1);
  await user.click(casey.getByRole("button", { name: "Expand Casey" }));
  await user.click(casey.getByRole("button", { name: /^Old 32/ }));
  await waitFor(() => expect(casey.getByRole("heading", { name: "Old 32" })).toBeTruthy());
});

test("R13.1: the user renames a chat, and deletes one after a question", async () => {
  const core = two();
  const { user, casey } = await openWindow(core);
  await casey.findByText("Rhea said yes.");
  await user.click(casey.getByRole("button", { name: "Expand Casey" }));
  const more = casey.getByRole("button", { name: "More: rename, delete" });
  await user.click(more);
  await user.click(casey.getByRole("button", { name: "Rename" }));
  const rename = within(screen.getByRole("dialog", { name: "Rename" }));
  const name = rename.getByRole<HTMLInputElement>("textbox", { name: "The chat's name" });
  expect(name.value).toBe("Referral asks");
  await user.clear(name);
  await user.type(name, "  ");
  await user.click(rename.getByRole("button", { name: "Save" }));
  expect(sent(core, "chats.rename")).toEqual([]);
  await user.type(name, " Rhea {Enter}");
  await waitFor(() => expect(sent(core, "chats.rename")).toEqual([{ id: "Referral asks", title: "Rhea" }]));
  await emit(eventChannel, { type: "chat.changed", id: "Referral asks" });
  expect(await casey.findByRole("heading", { name: "Rhea" })).toBeTruthy();
  await user.click(more);
  await user.click(casey.getByRole("button", { name: "Delete" }));
  await user.click(within(screen.getByRole("dialog", { name: "Delete" })).getByRole("button", { name: "Cancel" }));
  expect(sent(core, "chats.delete")).toEqual([]);
  await user.click(more);
  await user.click(casey.getByRole("button", { name: "Delete" }));
  const question = within(screen.getByRole("dialog", { name: "Delete" }));
  expect(question.getByText("Delete “Rhea” for good? What Casey did for you stays.")).toBeTruthy();
  await user.click(question.getByRole("button", { name: "Delete" }));
  await waitFor(() => expect(said(casey)).toEqual(["Cut page 2."]));
  expect(rows(casey)).toHaveLength(1);
});

test("ui.md section 4.4: Ask Casey opens the chat about the job, which says so and has no name of its own", async () => {
  const core = hiring();
  const { user } = await launch(core);
  await user.click(await screen.findByRole("button", { name: "Ask Casey" }));
  const casey = within(await screen.findByRole("dialog", { name: "Casey" }));
  expect(await casey.findByText("This chat is about AI Engineer at Halcyon Labs. Ask me for a plan, or for something of your own.")).toBeTruthy();
  expect(casey.getByRole("heading", { name: "AI Engineer" })).toBeTruthy();
  expect(casey.getByText("Halcyon Labs · a chat about this job")).toBeTruthy();
  expect(sent(core, "chats.new")).toEqual([{ job_id: "1" }]);
  await emit(eventChannel, { type: "chat.changed", id: "chat-1" });
  await user.click(casey.getByRole("button", { name: "Expand Casey" }));
  await user.click(casey.getByRole("button", { name: "More: rename, delete" }));
  expect(casey.queryByRole("button", { name: "Rename" })).toBeNull();
  expect(casey.getByRole("button", { name: "Delete" })).toBeTruthy();
});

test.each<[string, Parameters<typeof job>[0], string[]]>([
  ["a scored job", { fit }, ["Find new jobs that fit me", "Why did Halcyon Labs score 86?", "Apply to Halcyon Labs now", "What did this week cost?"]],
  ["a job without a score", {}, ["Find new jobs that fit me", "Apply to Halcyon Labs now", "What did this week cost?"]],
  ["a job the user applied to", { is_tracked: true }, ["Find new jobs that fit me", "What did this week cost?"]],
  ["a closed job", { closed_at: 1 }, ["Find new jobs that fit me", "What did this week cost?"]],
])("a new chat over %s offers what fits it, and a press types it and sends nothing", async (_what, more, chips) => {
  const core = hiring(more);
  const { user, bubble } = await launch(core);
  await screen.findByRole("heading", { name: "AI Engineer", level: 2 });
  await user.click(bubble);
  const casey = within(await screen.findByRole("dialog", { name: "Casey" }));
  const first = await casey.findByRole("button", { name: chips[0] });
  expect([...(first.parentElement?.children ?? [])].map(({ textContent }) => textContent)).toEqual(chips);
  await user.click(casey.getByRole("button", { name: chips.at(-1) }));
  expect(box(casey).value).toBe(chips.at(-1));
  expect(document.activeElement).toBe(box(casey));
  expect(sent(core, "chats.send")).toEqual([]);
});

test("R1.18: the bubble and the window break no accessibility rule, also from right to left", async () => {
  const core = fakeCore({ settings: { language: "ar" } });
  core.chats.keep(chat("Referral asks", { is_unread: true }, [message("Ask Rhea."), message("Rhea said yes.", { role: "casey" })]), chat("Resume edits"));
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const bubble = await screen.findByRole("button", { name: "فتح Casey" });
  expect(await violations()).toEqual([]);
  await userEvent.setup().click(bubble);
  const casey = within(await screen.findByRole("dialog"));
  await casey.findByText("Rhea said yes.");
  expect(await violations()).toEqual([]);
  await userEvent.setup().click(casey.getByRole("button", { name: "تكبير Casey" }));
  await userEvent.setup().click(casey.getByRole("button", { name: "المزيد: إعادة التسمية، الحذف" }));
  expect(await violations()).toEqual([]);
});
