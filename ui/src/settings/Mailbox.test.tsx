/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel } from "../api/types";
import { violations } from "../tests/axe";
import { mail } from "../tests/fake-mail";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";
import { payers, pays } from "../tests/payers";
import { application } from "../tests/tracker";

const password = "abcd efgh ijkl mnop";

async function launch(core: FakeCore = fakeCore()) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await openSettings(user);
  await user.click(screen.getByRole("button", { name: "Mailbox" }));
  return { core, user };
}

function connected(...how: Parameters<FakeCore["mail"]["connected"]>): FakeCore {
  const core = fakeCore({ applications: [application(), application("Data Engineer", "Corvid Labs")] });
  core.mail.connected(...how);
  return core;
}

function press(user: UserEvent, name: string): Promise<void> {
  return screen.findByRole("button", { name }).then((button) => user.click(button));
}

function asked(core: FakeCore, name: string): unknown[] {
  return core.sent.filter((call) => call.name === name).map(({ input }) => input);
}

async function connect(user: UserEvent): Promise<void> {
  await user.type(await screen.findByLabelText("Email address"), "asha@example.com");
  await user.type(screen.getByLabelText("IMAP server"), "imap.example.com");
  await user.type(screen.getByLabelText("App password"), password);
  await press(user, "Connect and check");
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("the launch and General ask nothing about the mailbox", async () => {
  const core = fakeCore();
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  await openSettings(userEvent.setup());
  expect(core.sent.filter(({ name }) => name.startsWith("mail."))).toEqual([]);
});

test("R10.2: before the user agrees, the screen says what the app reads, keeps and sends, and no form asks for a password", async () => {
  const { core, user } = await launch();
  await screen.findByRole("heading", { name: "Let the app read your job mail" });
  expect(screen.getAllByRole("term").map(({ textContent }) => textContent)).toEqual([
    "What it reads",
    "What it keeps",
    "What leaves this computer",
    "How to stop it",
    "Which mailbox",
  ]);
  expect(screen.queryByLabelText("App password")).toBeNull();
  expect(await violations()).toEqual([]);
  await press(user, "Let the app read my mail");
  expect(await screen.findByLabelText("App password")).toBeTruthy();
  expect(asked(core, "mail.enable")).toHaveLength(1);
});

test("a connected mailbox waits until the user picks what the app may read", async () => {
  const { core, user } = await launch();
  await press(user, "Let the app read my mail");
  await connect(user);
  await screen.findByText("Waiting for your pick");
  expect(asked(core, "mail.connect")).toEqual([{ address: "asha@example.com", host: "imap.example.com", port: 993, password }]);
  expect(screen.getAllByRole<HTMLInputElement>("radio").map(({ checked }) => checked)).toEqual([false, false]);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Check now" }).disabled).toBe(true);
  expect(document.body.innerHTML).not.toContain(password);
  await user.click(screen.getByRole("radio", { name: "All mail" }));
  await screen.findByText("Working");
  expect(asked(core, "mail.settings.set")).toEqual([{ reads: { folder: null } }]);
  expect(asked(core, "mail.folders")).toEqual([]);
});

test("a server that refuses the password keeps the form and what the user typed, and names the reason", async () => {
  const core = fakeCore();
  core.refusals.set("mail.connect", { code: "mail_refused", detail: "asha@example.com" });
  const { user } = await launch(core);
  await press(user, "Let the app read my mail");
  await connect(user);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The mail server refused the address or the app password.");
  expect(alert.textContent).not.toContain("asha@example.com");
  expect(screen.getByLabelText<HTMLInputElement>("Email address").value).toBe("asha@example.com");
  core.refusals.clear();
  await press(user, "Connect and check");
  expect(await screen.findByText("Waiting for your pick")).toBeTruthy();
});

test("R10.4b: the user lets the app read 1 folder, by the name they know", async () => {
  const { core, user } = await launch(connected());
  await user.click(await screen.findByRole("radio", { name: "1 folder or label" }));
  await user.selectOptions(await screen.findByRole("combobox", { name: "Folder or label" }), "Jobs Ü");
  await waitFor(() => expect(asked(core, "mail.settings.set")).toEqual([{ reads: { folder: "Jobs &ANw-" } }]));
  await waitFor(() => expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Folder or label" }).value).toBe("Jobs &ANw-"));
  expect(screen.getByRole<HTMLInputElement>("radio", { name: "1 folder or label" }).checked).toBe(true);
});

test("folders that do not load say why, and Try again loads them", async () => {
  const core = connected();
  core.refusals.set("mail.folders", { code: "mail_unreachable", detail: "no route" });
  const { user } = await launch(core);
  await user.click(await screen.findByRole("radio", { name: "1 folder or label" }));
  await screen.findByRole("heading", { name: "The folders did not load" });
  core.refusals.clear();
  await press(user, "Try again");
  expect(await screen.findByRole("combobox", { name: "Folder or label" })).toBeTruthy();
});

test("a folder the server no longer has stays on the screen under its own name", async () => {
  await launch(connected({ reads: { folder: "Old", label: "Old" } }));
  const menu = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Folder or label" });
  expect(menu.selectedOptions[0]?.textContent).toBe("Old");
});

test("Check now shows that the app reads, and the mails it kept show when it is done", async () => {
  const { core, user } = await launch(connected());
  await screen.findByText("Not read yet.");
  await press(user, "Check now");
  await screen.findByText("Reading");
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Check now" }).disabled).toBe(true);
  await emit(eventChannel, core.mail.end([mail()]));
  await screen.findByText("Working");
  const [row] = within(screen.getByRole("list", { name: "Mail the app kept" })).getAllByRole("listitem");
  expect(row?.textContent).toMatch(/^Your application to TidelineRejection · Dec 9, .* · TidelineIt fits no application/);
  expect(screen.getByText(/^Last read Dec 9/)).toBeTruthy();
  expect(await violations()).toEqual([]);
});

test("R10.15: a mailbox that refuses the password says so and offers Reconnect, and no check runs until then", async () => {
  const { core, user } = await launch(connected({ error_code: "mail_refused" }));
  expect((await screen.findByRole("alert")).textContent).toContain("mail_refused");
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Check now" }).disabled).toBe(true);
  await press(user, "Reconnect");
  expect(screen.getByLabelText<HTMLInputElement>("Email address").value).toBe("asha@example.com");
  await user.type(screen.getByLabelText("App password"), password);
  await press(user, "Connect and check");
  await screen.findByText("Working");
  expect(asked(core, "mail.connect")).toHaveLength(1);
});

test("R10.17: a mail that fits no application goes to the one the user picks", async () => {
  const { core, user } = await launch(connected({}, [mail()]));
  await screen.findByText("It fits no application.");
  const lists = asked(core, "applications.list").length;
  await user.selectOptions(screen.getByRole("combobox", { name: 'Attach "Your application to Tideline" to an application' }), "Backend Engineer · Tideline");
  await waitFor(() => expect(screen.queryByText("It fits no application.")).toBeNull());
  expect(asked(core, "mail.attach")).toEqual([{ mail_id: "mail-1", application_id: "Backend Engineer" }]);
  expect(screen.queryByRole("combobox", { name: /^Attach/ })).toBeNull();
  await waitFor(() => expect(asked(core, "applications.list").length).toBe(lists + 1));
});

test("a mail that fits 2 applications names both and offers the pick", async () => {
  const beside = ["Backend Engineer", "Data Engineer"].map((title) => ({ id: title, title, company: "Tideline" }));
  await launch(connected({}, [mail({ beside })]));
  await screen.findByText("This mail fits more than 1 application, so it moved none of them.");
  expect(screen.getByText("Data Engineer · Tideline")).toBeTruthy();
  expect(screen.getByRole("combobox", { name: /^Attach/ })).toBeTruthy();
});

test("R10.13: AI sorts unclear mail only once the user turns that on", async () => {
  const { core, user } = await launch(connected());
  const choice = await screen.findByRole<HTMLInputElement>("switch", { name: /^Let AI sort unclear mail/ });
  expect(choice.checked).toBe(false);
  await user.click(choice);
  await waitFor(() => expect(screen.getByRole<HTMLInputElement>("switch", { name: /^Let AI sort unclear mail/ }).checked).toBe(true));
  expect(asked(core, "mail.settings.set")).toEqual([{ uses_model: true }]);
});

test("Turn off brings back the consent, and Disconnect forgets the mailbox and its mails", async () => {
  const { core, user } = await launch(connected({}, [mail()]));
  await press(user, "Turn off");
  await screen.findByRole("heading", { name: "Let the app read your job mail" });
  await press(user, "Let the app read my mail");
  await press(user, "Disconnect");
  await screen.findByLabelText("App password");
  expect(screen.queryByText("Your application to Tideline")).toBeNull();
  expect(asked(core, "mail.disconnect")).toHaveLength(1);
});

test("a change the core refuses says so, and the settings stay as they were", async () => {
  const core = connected();
  core.refusals.set("mail.disconnect", { code: "keychain_unavailable", detail: "locked" });
  const { user } = await launch(core);
  await press(user, "Disconnect");
  expect((await screen.findByRole("alert")).textContent).toContain("keychain_unavailable");
  expect(screen.getByText("asha@example.com")).toBeTruthy();
});

test("settings that do not open say why, and Try again opens them", async () => {
  const core = connected();
  core.refusals.set("mail.status", { code: "store_failed", detail: "the disk is full" });
  const { user } = await launch(core);
  await screen.findByRole("heading", { name: "Your mailbox settings did not open" });
  core.refusals.clear();
  await press(user, "Try again");
  expect(await screen.findByText("asha@example.com")).toBeTruthy();
});

test("the help for an app password opens in the browser", async () => {
  const url = "https://support.google.com/accounts/answer/185833";
  const core = fakeCore();
  core.answers.set("app.open_external", { url });
  const { user } = await launch(core);
  await press(user, "Let the app read my mail");
  await press(user, "How to make one for Gmail");
  expect(asked(core, "app.open_external")).toEqual([{ url }]);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("the mailbox asks again who pays each time it opens, because a plan can be used up since the start", async () => {
  const core = connected();
  await pays(core, { connects: { provider: "claude" } });
  const { user } = await launch(core);
  await screen.findByText(/Each call uses your plan\./);
  await press(user, "General");
  core.models.usedUp.add("claude");
  await press(user, "Mailbox");
  expect(await screen.findByText(/Each call likely costs less than \$0\.02\./)).toBeTruthy();
});

test.each(payers("$0.02"))("beside the switch that lets AI sort mail, with %s, the app says that each such mail is a call and what it costs", async (_, input, words) => {
  const core = connected();
  await pays(core, input);
  await launch(core);
  await screen.findByRole("switch", { name: /^Let AI sort unclear mail/ });
  await waitFor(() => expect(screen.getByText(/Each such mail is 1 call to your AI model\./).textContent).toContain(`Each such mail is 1 call to your AI model. ${words}`));
});
