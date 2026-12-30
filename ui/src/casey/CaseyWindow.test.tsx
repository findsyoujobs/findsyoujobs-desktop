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
import { application } from "../tests/tracker";

async function launch(core: FakeCore = fakeCore()) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  return { core, user: userEvent.setup(), bubble: await screen.findByRole("button", { name: "Open Casey" }) };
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
  return [...casey.getByRole("log").querySelectorAll("p")].map(({ textContent }) => textContent);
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
});
