/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel } from "../api/types";
import { chat, message } from "../tests/fake-chats";
import { type FakeCore, fakeCore, hold } from "../tests/fakes";
import { type ChatsState, startChats } from "./chats";

const sees = { screen: "discover", job_id: null, application_id: null };

async function launch(core: FakeCore = fakeCore()) {
  mockIPC(core.answer, { shouldMockEvents: true });
  const store = startChats();
  await vi.waitFor(() => expect(store.read().list.phase).not.toBe("loading"));
  return { core, store };
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function texts({ opened }: ChatsState): string[] | undefined {
  return opened?.detail.phase === "found" ? opened.detail.chat.messages.map(({ text }) => text) : undefined;
}

function two(): FakeCore {
  const core = fakeCore();
  core.chats.keep(chat("Referral asks", {}, [message("Ask Rhea.")]), chat("Resume edits", {}, [message("Cut page 2.")]));
  return core;
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("R13.12: the window opens on the newest chat, and later on the one it last showed", async () => {
  const { store } = await launch(two());
  store.open();
  await vi.waitFor(() => expect(texts(store.read())).toEqual(["Ask Rhea."]));
  store.select("Resume edits");
  store.close();
  expect(store.read().isOpen).toBe(false);
  store.open();
  await vi.waitFor(() => expect(texts(store.read())).toEqual(["Cut page 2."]));
});

test("with no chat yet, the window opens a new one, also when the list did not load before", async () => {
  const core = fakeCore();
  core.refusals.set("chats.list", { code: "store_failed", detail: "the disk is full" });
  const { store } = await launch(core);
  expect(store.read().list.phase).toBe("unopened");
  core.refusals.clear();
  store.open();
  await vi.waitFor(() => expect(texts(store.read())).toEqual([]));
  expect(store.read().opened?.id).toBe("chat-1");
});

test("R13.16: a chat turns read when the user has it on the screen, and not before", async () => {
  const core = two();
  const { store } = await launch(core);
  store.open();
  await vi.waitFor(() => expect(texts(store.read())).toEqual(["Ask Rhea."]));
  store.close();
  await emit(eventChannel, core.chats.say("Referral asks", "Rhea said yes."));
  await vi.waitFor(() => expect(texts(store.read())).toEqual(["Ask Rhea.", "Rhea said yes."]));
  expect(store.read().list).toMatchObject({ unread: 1 });
  expect(sent(core, "chats.read")).toEqual([]);
  store.open();
  await vi.waitFor(() => expect(sent(core, "chats.read")).toEqual([{ id: "Referral asks" }]));
});

test("a message goes out with what the screen shows, and a word typed meanwhile stays", async () => {
  const core = two();
  const { store } = await launch(core);
  store.open();
  store.write("Referral asks", "Ask Dev too.");
  const answer = hold(core, "chats.send");
  store.send("Referral asks", sees);
  await vi.waitFor(() => expect(sent(core, "chats.send")).toEqual([{ id: "Referral asks", text: "Ask Dev too.", sees }]));
  store.write("Referral asks", "And Neel.");
  store.write("Resume edits", "Shorter.");
  answer();
  await emit(eventChannel, { type: "chat.changed", id: "Referral asks" });
  await vi.waitFor(() => expect(texts(store.read())).toEqual(["Ask Rhea.", "Ask Dev too."]));
  expect([...store.read().drafts]).toEqual([["Referral asks", "And Neel."], ["Resume edits", "Shorter."]]);
});

test("a message the core refuses stays typed, with the reason, until the next one goes out", async () => {
  const core = two();
  const { store } = await launch(core);
  store.open();
  core.refusals.set("chats.send", { code: "no_model", detail: "no model does the work chat" });
  store.write("Referral asks", "Ask Dev too.");
  store.send("Referral asks", sees);
  await vi.waitFor(() => expect(store.read().failed?.error).toMatchObject({ code: "no_model" }));
  expect(store.read().drafts.get("Referral asks")).toBe("Ask Dev too.");
  expect(core.reported).toHaveLength(1);
  core.refusals.clear();
  store.send("Referral asks", sees);
  await vi.waitFor(() => expect(store.read().failed).toBeUndefined());
  expect(store.read().drafts.get("Referral asks")).toBe("");
});

test("a new chat takes the place of the old one at once, so no word typed after it goes to the old one", async () => {
  const core = two();
  const { store } = await launch(core);
  store.open();
  await vi.waitFor(() => expect(texts(store.read())).toEqual(["Ask Rhea."]));
  core.refusals.set("chats.send", { code: "store_failed", detail: "the disk is full" });
  store.write("Referral asks", "Ask Omar.");
  store.send("Referral asks", sees);
  await vi.waitFor(() => expect(store.read().failed).toBeDefined());
  store.start();
  expect(store.read()).toMatchObject({ opened: undefined, failed: undefined });
  await vi.waitFor(() => expect(texts(store.read())).toEqual([]));
});

test("a chat that is slow to open never takes the place of the one the user picked after it", async () => {
  const core = two();
  const { store } = await launch(core);
  const answer = hold(core, "chats.get");
  store.select("Resume edits");
  store.select("Referral asks");
  answer();
  await vi.waitFor(() => expect(texts(store.read())).toEqual(["Ask Rhea."]));
  expect(store.read().opened?.id).toBe("Referral asks");
});

const rhea = { id: "7", title: "Data Engineer", company: "Kestrel Data" };

test("ui.md section 4.8: a chat about a job opens over the screen, and the same one again", async () => {
  const core = two();
  core.chats.know(rhea);
  const { store } = await launch(core);
  core.refusals.set("chats.new", { code: "store_failed", detail: "the disk is full" });
  store.about(rhea.id);
  expect(store.read()).toMatchObject({ isOpen: true, opened: undefined });
  await vi.waitFor(() => expect(store.read().failed?.error).toMatchObject({ code: "store_failed" }));
  core.refusals.clear();
  store.again();
  await vi.waitFor(() => expect(store.read().opened?.detail).toMatchObject({ phase: "found", chat: { card: { job: rhea } } }));
  store.select("Resume edits");
  store.about(rhea.id);
  await vi.waitFor(() => expect(store.read().opened).toMatchObject({ id: "chat-3", detail: { phase: "found" } }));
  expect(sent(core, "chats.new")).toEqual([{ job_id: "7" }, { job_id: "7" }, { job_id: "7" }]);
});

test("a deleted chat is gone, the newest one takes its place, and a delete the core refuses leaves it open", async () => {
  const core = two();
  const { store } = await launch(core);
  store.open();
  core.refusals.set("chats.delete", { code: "store_failed", detail: "the disk is full" });
  store.remove("Referral asks");
  await vi.waitFor(() => expect(store.read().failed?.error).toMatchObject({ code: "store_failed" }));
  expect(texts(store.read())).toEqual(["Ask Rhea."]);
  core.refusals.clear();
  store.remove("Referral asks");
  await vi.waitFor(() => expect(texts(store.read())).toEqual(["Cut page 2."]));
  expect(store.read().list).toMatchObject({ total: 1, chats: [{ id: "Resume edits" }] });
  expect(store.read().failed).toBeUndefined();
});

test("the list asks for older chats a page at a time, and keeps them when one changes", async () => {
  const core = fakeCore();
  core.chats.keep(...Array.from({ length: 62 }, (_, at) => chat(`Chat ${at}`)));
  const { store } = await launch(core);
  const listed = (): number | undefined => (({ list }) => (list.phase === "listed" ? list.chats.length : undefined))(store.read());
  expect(store.read().list).toMatchObject({ total: 62 });
  expect(listed()).toBe(30);
  store.more();
  await vi.waitFor(() => expect(listed()).toBe(60));
  store.more();
  await vi.waitFor(() => expect(listed()).toBe(62));
  core.sent.length = 0;
  store.rename("Chat 61", "The first one");
  await emit(eventChannel, { type: "chat.changed", id: "Chat 61" });
  await vi.waitFor(() => expect(sent(core, "chats.list")).toEqual([{}, { offset: 30 }, { offset: 60 }]));
  await vi.waitFor(() => expect(store.read().list).toMatchObject({ chats: { 61: { title: "The first one" } } }));
});

async function ended(kind: string, state: "succeeded" | "failed" | "running"): Promise<void> {
  await emit(eventChannel, { type: "operation.changed", id: `a-${kind}`, kind, state, progress: null, progress_note: null, error_code: null });
}

test("the open chat loads again as the work that it queued goes on after a wait, and at no other work", async () => {
  const core = fakeCore();
  const scoring = (state: "waiting" | "done") => message("I score it.", { role: "tool", step: { tool: "scoring.run", state, error_code: null } });
  core.chats.keep(chat("Today", {}, [scoring("waiting")]));
  const { store } = await launch(core);
  store.open();
  await vi.waitFor(() => expect(store.read().opened?.detail.phase).toBe("found"));
  const loads = (): number => sent(core, "chats.get").length;
  const before = loads();
  core.chats.keep(chat("Today", {}, [scoring("done")]));
  await ended("score", "succeeded");
  await vi.waitFor(() => expect(store.read().opened?.detail).toMatchObject({ chat: { messages: [{ step: { state: "done" } }] } }));
  expect(loads()).toBe(before + 1);
  await ended("score", "succeeded");
  await emit(eventChannel, { type: "chat.changed", id: "Today" });
  await vi.waitFor(() => expect(loads()).toBe(before + 2));
});

test("R13.13: the app asks for a nudge as the bubble comes, and when a scan or a check of the mail has worked", async () => {
  const { core, store } = await launch();
  await ended("scan", "succeeded");
  const chats = (): number => sent(core, "chats.list").length;
  const nudges = (): number => sent(core, "nudges.next").length;
  store.start();
  await vi.waitFor(() => expect(sent(core, "chats.new")).toHaveLength(1));
  expect([chats(), nudges()], "onboarding shows no bubble").toEqual([1, 0]);
  store.appear(document.createElement("div"));
  await vi.waitFor(() => expect(nudges()).toBe(1));
  core.answers.set("nudges.next", { nudge: { type: "new_jobs", number: 3 } });
  for (const [kind, state] of [["scan", "running"], ["scan", "failed"], ["score", "succeeded"], ["mail_check", "succeeded"]] as const) await ended(kind, state);
  await vi.waitFor(() => expect(store.read().nudge).toEqual({ type: "new_jobs", number: 3 }));
  expect(nudges()).toBe(2);
  core.answers.delete("nudges.next");
  await ended("scan", "succeeded");
  store.rename("chat-1", "Today");
  await vi.waitFor(() => expect(sent(core, "chats.rename")).toHaveLength(1));
  expect(nudges()).toBe(3);
  expect(store.read().nudge, "no news leaves the one on the screen").toEqual({ type: "new_jobs", number: 3 });
});

test("R13.13: a nudge that did not come shows nothing, and the next one still can", async () => {
  const { core, store } = await launch();
  core.refusals.set("nudges.next", { code: "store_failed", detail: "the disk is full" });
  store.appear(document.createElement("div"));
  await vi.waitFor(() => expect(core.reported).toHaveLength(1));
  expect([store.read().nudge, store.read().failed]).toEqual([undefined, undefined]);
  core.refusals.clear();
  core.answers.set("nudges.next", { nudge: { type: "new_jobs", number: 3 } });
  await ended("scan", "succeeded");
  await vi.waitFor(() => expect(store.read().nudge).toEqual({ type: "new_jobs", number: 3 }));
});
