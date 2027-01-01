/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel } from "../api/types";
import { violations } from "../tests/axe";
import { goodbye, mail } from "../tests/fake-mail";
import { type FakeCore, fakeCore, fakeDisplay, hold, openPage, openSettings } from "../tests/fakes";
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

/** Opens the form for a mailbox of another provider, and fills it in. */
async function connect(user: UserEvent): Promise<void> {
  await press(user, "Other mailbox");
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

test("R10.2: until a mailbox is connected, the screen says what the app reads, keeps and sends, and only the press that connects one agrees to it", async () => {
  const { core, user } = await launch();
  await screen.findByRole("heading", { name: "Let the app read your job mail" });
  expect(screen.getAllByRole("term").map(({ textContent }) => textContent)).toEqual([
    "What it reads",
    "What it keeps",
    "What leaves this computer",
    "Which mailbox",
  ]);
  expect(screen.getByText("The app only reads. It opens a mail only when the sender or the subject looks like an answer to an application.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Let the app read my mail" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Turn off" })).toBeNull();
  expect(await violations()).toEqual([]);
  await press(user, "Other mailbox");
  expect(await violations()).toEqual([]);
  expect(asked(core, "mail.enable")).toEqual([]);
  await press(user, "Use Google or Microsoft instead");
  await connect(user);
  await screen.findByText("Waiting for your pick");
  expect(asked(core, "mail.enable")).toHaveLength(1);
  expect(screen.queryByRole("heading", { name: "Let the app read your job mail" })).toBeNull();
});

test("a connected mailbox waits until the user picks what the app may read", async () => {
  const { core, user } = await launch();
  await connect(user);
  await screen.findByText("Waiting for your pick");
  expect(asked(core, "mail.connect")).toEqual([{ address: "asha@example.com", host: "imap.example.com", port: 993, password }]);
  expect(screen.getAllByRole<HTMLInputElement>("radio").map(({ checked }) => checked)).toEqual([false, false]);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Check now" }).disabled).toBe(true);
  expect(document.body.innerHTML).not.toContain(password);
  await user.click(screen.getByRole("radio", { name: "All mail" }));
  await within(screen.getByRole("main")).findByText("Working");
  expect(asked(core, "mail.settings.set")).toEqual([{ reads: { folder: null } }]);
  expect(asked(core, "mail.folders")).toEqual([]);
});

test("a server that refuses the password keeps the form and what the user typed, and names the reason", async () => {
  const core = fakeCore();
  core.refusals.set("mail.connect", { code: "mail_refused", detail: "asha@example.com" });
  const { user } = await launch(core);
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

test("R10.4b: a picked label that got a new name says that it is gone, and the list offers the new name", async () => {
  const { core, user } = await launch(connected({ reads: { folder: "Jobs", label: "Jobs" } }));
  const menu = () => screen.findByRole<HTMLSelectElement>("combobox", { name: "Folder or label" });
  expect((await menu()).selectedOptions[0]?.textContent).toBe("Jobs");
  core.mail.has([{ name: "Work", label: "Work" }]);
  await press(user, "Check now");
  await emit(eventChannel, core.mail.end("mail_folder_gone"));
  const words = "Your mailbox no longer has the folder or label that the app reads. Pick another one.";
  expect(within(await screen.findByRole("alert")).getByText(words)).toBeTruthy();
  await screen.findByRole("option", { name: "Work" });
  expect((await menu()).selectedOptions[0]?.textContent).toBe("Jobs");
  await user.selectOptions(await menu(), "Work");
  await waitFor(() => expect(asked(core, "mail.settings.set")).toEqual([{ reads: { folder: "Work" } }]));
});

test("Check now shows that the app reads, and the mails it kept show when it is done", async () => {
  const { core, user } = await launch(connected());
  await screen.findByText("Not read yet.");
  await press(user, "Check now");
  await screen.findByText("Reading");
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Check now" }).disabled).toBe(true);
  await emit(eventChannel, core.mail.end([mail()]));
  await within(screen.getByRole("main")).findByText("Working");
  const [row] = within(screen.getByRole("list", { name: "Mail the app kept" })).getAllByRole("listitem");
  expect(row?.textContent).toMatch(/^Your application to TidelineRejection · Dec 9, .* · TidelineIt fits no application/);
  expect(screen.getByText(/^Last read Dec 9/)).toBeTruthy();
  expect(await violations()).toEqual([]);
});

test("R10.13: a kept mail that no try could sort says why, and what the user can do", async () => {
  await launch(connected({}, [mail({ kind: "unknown", gave_up_by: "mail_unparseable" })]));
  const why = "The AI model's answer about this mail was not in the form the app can read.";
  const kept = within(await screen.findByRole("list", { name: "Mail the app kept" }));
  expect(kept.getByText(`${why} The app stopped trying. If you know what this mail says, move the application yourself.`)).toBeTruthy();
});

test("R10.15: a mailbox that refuses the password says so and offers Reconnect, and no check runs until then", async () => {
  const { core, user } = await launch(connected({ error_code: "mail_refused" }));
  expect((await screen.findByRole("alert")).textContent).toContain("mail_refused");
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Check now" }).disabled).toBe(true);
  await press(user, "Reconnect");
  expect(screen.getByLabelText<HTMLInputElement>("Email address").value).toBe("asha@example.com");
  await user.type(screen.getByLabelText("App password"), password);
  await press(user, "Connect and check");
  await within(screen.getByRole("main")).findByText("Working");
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

test("Turn off brings back the consent, and Sign out forgets the mailbox and its mails", async () => {
  const { core, user } = await launch(connected({}, [mail()]));
  await press(user, "Turn off");
  await screen.findByRole("heading", { name: "Let the app read your job mail" });
  await press(user, "Let the app read my mail");
  await press(user, "Sign out");
  await screen.findByRole("button", { name: "Sign in with Google" });
  expect(screen.queryByRole("button", { name: "Turn off" })).toBeNull();
  expect(screen.queryByText("Your application to Tideline")).toBeNull();
  expect(asked(core, "mail.disconnect")).toHaveLength(1);
});

test("a change the core refuses says so, and the settings stay as they were", async () => {
  const core = connected();
  core.refusals.set("mail.disconnect", { code: "keychain_unavailable", detail: "locked" });
  const { user } = await launch(core);
  await press(user, "Sign out");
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

test.each([
  ["", "https://www.google.com/search?q=IMAP%20app%20password"],
  ["asha@gmail.com", "https://support.google.com/accounts/answer/185833"],
  ["asha@fastmail.com", "https://www.fastmail.help/hc/en-us/articles/360058752854"],
  ["asha@example.com", "https://www.google.com/search?q=example.com%20IMAP%20app%20password"],
])("the help for an app password of \"%s\" opens in the browser", async (address, url) => {
  const core = fakeCore();
  core.answers.set("app.open_external", { url });
  const { user } = await launch(core);
  await press(user, "Other mailbox");
  if (address !== "") await user.type(screen.getByLabelText("Email address"), address);
  const own = screen.queryByRole("button", { name: "Use an app password instead" });
  if (own) await user.click(own);
  await press(user, "How to make one");
  expect(asked(core, "app.open_external")).toEqual([{ url }]);
  expect(screen.queryByRole("alert")).toBeNull();
});

const waiting = { name: "Waiting for Google" };

test("R10.4: the user signs in with Google in their own browser, and the app waits for them", async () => {
  const core = fakeCore();
  const yes = hold(core, "mail.sign_in");
  const { user } = await launch(core);
  await press(user, "Sign in with Google");
  const title = await screen.findByRole("heading", waiting);
  expect(document.activeElement).toBe(title);
  expect(screen.queryByRole("button", { name: "Sign in with Google" })).toBeNull();
  expect(await violations()).toEqual([]);
  yes();
  await screen.findByText("asha.jobs@gmail.com");
  expect(asked(core, "mail.sign_in")).toEqual([{ provider: "google", goodbye }]);
  expect(screen.queryByRole("button", { name: "Reconnect" })).toBeNull();
  expect(screen.queryByRole("heading", waiting)).toBeNull();
});

test("a news of the core during the wait does not hide the mailbox that the user then signs in to", async () => {
  const core = fakeCore();
  const yes = hold(core, "mail.sign_in");
  const { user } = await launch(core);
  await press(user, "Sign in with Google");
  await screen.findByRole("heading", waiting);
  await emit(eventChannel, core.mail.end([]));
  yes();
  expect(await screen.findByText("asha.jobs@gmail.com")).toBeTruthy();
});

test("Cancel ends the wait for Google with no error, and the address the user typed stays", async () => {
  const core = fakeCore();
  const end = hold(core, "mail.sign_in");
  core.refusals.set("mail.sign_in", { code: "cancelled", detail: "the sign-in was cancelled" });
  const { user } = await launch(core);
  await press(user, "Other mailbox");
  await user.type(screen.getByLabelText("Email address"), "asha@gmail.com");
  await press(user, "Sign in with Google");
  await screen.findByRole("heading", waiting);
  await press(user, "Cancel");
  await waitFor(() => expect(asked(core, "mail.cancel_sign_in")).toHaveLength(1));
  end();
  expect((await screen.findByLabelText<HTMLInputElement>("Email address")).value).toBe("asha@gmail.com");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(core.reported).toEqual([]);
});

test.each([
  ["mail_denied", "access_denied", "You did not let the app read your mail, so no mailbox is connected."],
  ["mail_app_refused", "invalid_request: client_secret is missing.", "The mail provider refused this copy of the app, not your account."],
  ["mail_unregistered", "this build of the app has no FINDSYOUJOBS_GOOGLE_CLIENT_SECRET", "This version of the app can't sign in with this provider yet."],
])("a sign-in that ends in %s says why, and every way stays open", async (code, detail, words) => {
  const core = fakeCore();
  core.refusals.set("mail.sign_in", { code, detail });
  const { user } = await launch(core);
  const scrolled = vi.spyOn(HTMLElement.prototype, "scrollIntoView");
  await press(user, "Sign in with Google");
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The mailbox did not connect");
  expect(alert.textContent).toContain(words);
  expect(scrolled.mock.contexts).toContain(alert.parentElement);
  expect(alert.textContent.includes(detail)).toBe(code !== "mail_denied");
  expect(screen.getByRole("button", { name: "Sign in with Google" })).toBeTruthy();
  await press(user, "Other mailbox");
  expect(screen.getByLabelText("App password")).toBeTruthy();
  await press(user, "Use Google or Microsoft instead");
  expect(screen.queryByRole("alert")).toBeNull();
});

test.each([
  ["asha@gmail.com", "Google", "google"],
  [" Asha@GoogleMail.com ", "Google", "google"],
  ["asha@outlook.com", "Microsoft", "microsoft"],
  ["asha@hotmail.co.uk", "Microsoft", "microsoft"],
])("the address %s that the user types goes to the sign-in at %s", async (address, name, provider) => {
  const { core, user } = await launch();
  await press(user, "Other mailbox");
  await user.type(screen.getByLabelText("Email address"), address);
  expect(screen.getByText(`This address is at ${name}. Sign in there, and you need no app password.`)).toBeTruthy();
  expect(screen.queryByLabelText("App password")).toBeNull();
  await user.keyboard("{Enter}");
  await waitFor(() => expect(asked(core, "mail.sign_in")).toEqual([{ provider, address: address.trim(), goodbye }]));
});

test("a Gmail user who wants an app password gets the form, with Gmail's server in it", async () => {
  const { core, user } = await launch();
  await press(user, "Other mailbox");
  await user.type(screen.getByLabelText("Email address"), "asha@gmail.com");
  await press(user, "Use an app password instead");
  expect(screen.getByLabelText<HTMLInputElement>("IMAP server").value).toBe("imap.gmail.com");
  await user.type(screen.getByLabelText("App password"), password);
  await press(user, "Connect and check");
  await screen.findByText("Waiting for your pick");
  expect(asked(core, "mail.connect")).toEqual([{ address: "asha@gmail.com", host: "imap.gmail.com", port: 993, password }]);
});

test("a Gmail user who then types an address elsewhere sends no app password to Gmail", async () => {
  const { core, user } = await launch();
  await press(user, "Other mailbox");
  const typed = screen.getByLabelText("Email address");
  await user.type(typed, "asha@gmail.com");
  await press(user, "Use an app password instead");
  await user.type(screen.getByLabelText("App password"), password);
  await user.clear(typed);
  await user.type(typed, "asha@fastmail.com");
  expect(screen.getByLabelText<HTMLInputElement>("IMAP server").value).toBe("");
  expect(screen.getByLabelText<HTMLInputElement>("App password").value).toBe("");
  await user.clear(typed);
  await user.type(typed, "asha@outlook.com");
  expect(screen.getByRole("button", { name: "Sign in with Microsoft" })).toBeTruthy();
  expect(screen.queryByLabelText("App password")).toBeNull();
  await user.clear(typed);
  await user.type(typed, "asha@gmail.com");
  expect(screen.getByLabelText<HTMLInputElement>("IMAP server").value).toBe("imap.gmail.com");
  expect(asked(core, "mail.connect")).toEqual([]);
});

test("a kept Gmail mailbox that the user connects again under another address leaves Gmail's server out", async () => {
  const { user } = await launch(connected({ address: "asha@gmail.com", host: "imap.gmail.com", error_code: "mail_refused" }));
  await press(user, "Reconnect");
  const typed = screen.getByLabelText("Email address");
  expect(screen.getByLabelText<HTMLInputElement>("IMAP server").value).toBe("imap.gmail.com");
  await user.clear(typed);
  await user.type(typed, "asha@fastmail.com");
  expect(screen.getByLabelText<HTMLInputElement>("IMAP server").value).toBe("");
});

test("a Google that signed the app out says so, and the sign-in names the same mailbox", async () => {
  const google = { provider: "google", address: "asha@gmail.com", host: null, port: null } as const;
  const { core, user } = await launch(connected({ ...google, error_code: "mail_refused" }));
  expect((await screen.findByRole("alert")).textContent).toContain("Google signed the app out.");
  await press(user, "Sign in with Google");
  await within(screen.getByRole("main")).findByText("Working");
  expect(asked(core, "mail.sign_in")).toEqual([{ provider: "google", address: "asha@gmail.com", goodbye }]);
  expect(screen.queryByRole("button", { name: "Sign in with Google" })).toBeNull();
});

test("the mailbox asks again who pays each time it opens, because a plan can be used up since the start", async () => {
  const core = connected();
  await pays(core, { connects: { provider: "claude" } });
  const { user } = await launch(core);
  await screen.findByText(/On your plan\./);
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
  await waitFor(() => expect(screen.getByText(/Each such mail is 1 call to your AI model\./).textContent).toContain(`Each such mail is 1 call to your AI model. The app can repeat a failed call. ${words}`));
});
