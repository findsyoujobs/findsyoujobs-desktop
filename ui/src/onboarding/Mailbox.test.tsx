/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { violations } from "../tests/axe";
import { asked, button, card, foot, heading, press } from "../tests/card";
import { goodbye } from "../tests/fake-mail";
import { type FakeCore, fakeCore, fakeDisplay, hold, openPage } from "../tests/fakes";

const skip = "Skip this step";
const reads = { folder: null };
const onResume = "asha.raman.jobs@gmail.com";
const google = { provider: "google", address: onResume, host: null, port: null } as const;

async function launch(core: FakeCore) {
  vi.spyOn(navigator, "language", "get").mockReturnValue("en-US");
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  return userEvent.setup();
}

/** A core whose user is at step 6, with `email` on their resume. */
function atMailbox(email = onResume, language: "en" | "ar" | "de" = "en"): FakeCore {
  const core = fakeCore({ settings: { country: "IN", language }, prefs: { titles: ["Cook"] }, step: "mailbox" });
  core.applying.resumeSays({ email });
  return core;
}

function text(words: string): HTMLElement {
  return screen.getByText((_, element) => element?.tagName === "P" && element.textContent === words);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("R4.23, R4.29: step 6 says what the mailbox is for, advises a new address, names the resume's address and what a skip costs", async () => {
  const core = atMailbox();
  const user = await launch(core);
  await heading("Job-search mailbox");
  await heading("Set up your job search. 4 of 7 ready, 1 skipped.", 1);
  expect(screen.getByText("Step 6 of 7")).toBeTruthy();
  expect(screen.getAllByText("Optional")).toHaveLength(2);
  expect(await screen.findByText("The app types sign-in codes for you, confirms each application from its receipt, and moves an application when the employer replies. The app only reads. It opens a mail only when the sender or the subject looks like an answer to an application.")).toBeTruthy();
  expect(text("Best: a new address only for your job search.")).toBeTruthy();
  await vi.waitFor(() => expect(text(`Put it on your resume too, or sign in to ${onResume}, the one it shows now.`)).toBeTruthy());
  const row = document.querySelector<HTMLElement>("li[aria-current=step]");
  expect(within(row as HTMLElement).getAllByRole("button").map(({ textContent }) => textContent)).toEqual(["Make a Gmail address", "Sign in with Google", "Sign in with Microsoft", "Other mailbox", skip]);
  expect(foot(skip).textContent).toContain("Skip, and you type sign-in codes yourself and move each application by hand.");
  expect(asked(core, "mail.enable")).toEqual([]);

  core.answers.set("app.open_external", { url: "https://accounts.google.com/signup" });
  await press(user, "Make a Gmail address");
  expect(asked(core, "app.open_external")).toEqual([{ url: "https://accounts.google.com/signup" }]);
  await press(user, skip);
  await heading("LinkedIn");
  expect(asked(core, "onboarding.complete")).toEqual([{ step: "mailbox" }]);
  expect(asked(core, "mail.enable")).toEqual([]);
});

test("with no address on the resume, step 6 advises a new address and names none", async () => {
  const core = atMailbox("");
  core.applying.resumeSays({ email: undefined });
  await launch(core);
  await heading("Job-search mailbox");
  const best = (await screen.findByText("Best: a new address only for your job search.")).parentElement;
  await vi.waitFor(() => expect(asked(core, "applicant.get")).not.toEqual([]));
  expect(best?.textContent).toBe("Best: a new address only for your job search.");
});

test("a sign-in with Google turns the reading of all mail on, shows the mailbox, and Continue goes to step 7", async () => {
  const core = atMailbox("asha.jobs@gmail.com");
  const yes = hold(core, "mail.sign_in");
  const user = await launch(core);
  await press(user, "Sign in with Google");
  await screen.findByRole("heading", { name: "Waiting for Google" });
  expect(screen.queryByText("Make a Gmail address")).toBeNull();
  yes();
  expect((await screen.findByText("asha.jobs@gmail.com")).closest("div")?.textContent).toBe("asha.jobs@gmail.comGmail");
  expect(screen.getByRole("status").textContent).toBe("Working");
  expect(asked(core, "mail.enable")).toHaveLength(1);
  expect(asked(core, "mail.sign_in")).toEqual([{ provider: "google", reads, goodbye }]);
  expect(screen.queryByText(/^Your resume says/)).toBeNull();
  expect(screen.queryByRole("button", { name: skip })).toBeNull();
  expect(asked(core, "onboarding.complete")).toEqual([]);
  await press(user, "Continue");
  await heading("LinkedIn");
});

test("a sign-in with Microsoft shows the mailbox with the name of its provider, and the resume's other address", async () => {
  const core = atMailbox();
  const user = await launch(core);
  await press(user, "Sign in with Microsoft");
  const address = "asha.jobs@outlook.com";
  expect((await screen.findByText(address)).closest("div")?.textContent).toBe(`${address}Microsoft`);
  expect(screen.getByRole("status").textContent).toBe("Working");
  expect(asked(core, "mail.sign_in")).toEqual([{ provider: "microsoft", reads, goodbye }]);
  expect(screen.getByText(/^Your resume says/)).toBeTruthy();
  await press(user, "Continue");
  await heading("LinkedIn");
  expect(screen.getByText(`${address} · Microsoft`)).toBeTruthy();
});

test("a skip while Google waits ends the sign-in too", async () => {
  const core = atMailbox();
  hold(core, "mail.sign_in");
  const user = await launch(core);
  await press(user, "Sign in with Google");
  await screen.findByRole("heading", { name: "Waiting for Google" });
  await press(user, skip);
  await heading("LinkedIn");
  expect(asked(core, "mail.cancel_sign_in")).toHaveLength(1);
});

test("a mailbox at another provider connects by an app password, and step 6 warns that the resume says another address", async () => {
  const core = atMailbox();
  const answer = hold(core, "mail.connect");
  const user = await launch(core);
  await press(user, "Other mailbox");
  const form = await screen.findByRole("form", { name: "Other mailbox, with an app password" });
  await user.type(within(form).getByLabelText("Email address"), "asha.raman@fastmail");
  expect(screen.queryByText(onResume)).toBeNull();
  await user.type(within(form).getByLabelText("Email address"), ".com");
  const warning = `Your resume says ${onResume}. Put this address on your resume, or sign in to that Gmail instead.`;
  expect(text(warning)).toBeTruthy();
  await user.type(within(form).getByLabelText("IMAP server"), "imap.fastmail.com");
  await user.type(within(form).getByLabelText("App password"), "abcdabcdabcdabcd");
  await press(user, "Connect and check");
  await vi.waitFor(() => expect(button(skip).disabled).toBe(true));
  expect(button("Connecting…").disabled).toBe(true);
  answer();
  expect((await screen.findByText("asha.raman@fastmail.com")).closest("div")?.textContent).toBe("asha.raman@fastmail.comimap.fastmail.com");
  expect(asked(core, "mail.connect")).toEqual([{ address: "asha.raman@fastmail.com", host: "imap.fastmail.com", port: 993, password: "abcdabcdabcdabcd", reads }]);
  expect(text(warning)).toBeTruthy();
  expect(button("Continue").disabled).toBe(false);
});

test.each([
  ["ASHA.Raman.jobs@gmail.com", onResume, ""],
  ["asha@example.com", "Asha@Example.com", ""],
  ["asha@example.com", "asha@work.example", "Your resume says asha@work.example. Put this address on your resume, or sign in to that mailbox instead."],
  ["asha@example.com", "", ""],
])("with %s typed and %s on the resume, the warning is \"%s\"", async (typed, email, warning) => {
  const user = await launch(atMailbox(email));
  await press(user, "Other mailbox");
  await user.type(screen.getByLabelText("Email address"), typed);
  expect(screen.queryByText(/^Your resume says/)?.textContent ?? "").toBe(warning);
});

test("Sign out at step 6 forgets the mailbox and brings the ways to connect back", async () => {
  const core = atMailbox();
  core.mail.connected(google);
  const user = await launch(core);
  await press(user, "Sign out");
  await screen.findByRole("button", { name: "Sign in with Google" });
  expect(asked(core, "mail.disconnect")).toHaveLength(1);
  expect(button(skip)).toBeTruthy();
});

test("a mailbox that the app could not read says why, and the user can still go on", async () => {
  const core = atMailbox();
  core.mail.connected({ ...google, error_code: "mail_unreachable" });
  await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("The app could not read your mailbox");
  expect(alert.textContent).toContain("The app could not reach the mail server.");
  expect(button("Continue").disabled).toBe(false);
});

test("a change that the core refuses says so above the button", async () => {
  const core = atMailbox();
  core.mail.connected(google);
  core.refusals.set("mail.disconnect", { code: "keychain_unavailable", detail: "locked" });
  const user = await launch(core);
  await press(user, "Sign out");
  const alert = await within(foot("Continue")).findByRole("alert");
  expect(alert.textContent).toContain("keychain_unavailable");
});

test("a mailbox state that did not open says why, and a skip still goes to step 7", async () => {
  const core = atMailbox();
  core.refusals.set("mail.status", { code: "store_failed", detail: "disk full" });
  const user = await launch(core);
  await screen.findByRole("heading", { name: "Your mailbox settings did not open" });
  core.refusals.clear();
  await press(user, "Try again");
  await screen.findByRole("button", { name: "Sign in with Google" });
  await press(user, skip);
  await heading("LinkedIn");
});

test("the row of step 6 keeps its line until the user is there, and waits for them while they change an earlier step", async () => {
  const user = await launch(atMailbox());
  await press(user, "Change, Language and country");
  await heading("Language and country");
  expect(card()[5]).toBe("6 | Job-search mailbox | Optional | You are here");
  await press(user, "Save");
  await heading("Job-search mailbox");
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation in any state of step 6 in %s", async (language) => {
  const core = atMailbox(onResume, language);
  hold(core, "mail.sign_in");
  const user = await launch(core);
  const inStep = () => [...(document.querySelector("li[aria-current=step]")?.querySelectorAll("button") ?? [])];
  await vi.waitFor(() => expect(inStep()).toHaveLength(5));
  expect(await violations()).toEqual([]);
  await user.click(inStep()[3] as HTMLElement);
  await user.type(screen.getAllByRole("textbox")[0] as HTMLElement, "asha@example.com");
  expect(await violations()).toEqual([]);
  await user.clear(screen.getAllByRole("textbox")[0] as HTMLElement);
  await user.type(screen.getAllByRole("textbox")[0] as HTMLElement, onResume);
  expect(await violations()).toEqual([]);
  await user.keyboard("{Enter}");
  await vi.waitFor(() => expect(asked(core, "mail.sign_in")).toHaveLength(1));
  expect(await violations()).toEqual([]);
});

test("the user's browser gets the same words for a failure as the app shows, in the user's language", async () => {
  const core = atMailbox(onResume, "de");
  const user = await launch(core);
  await press(user, "Mit Google anmelden");
  const [{ goodbye: shown }] = asked(core, "mail.sign_in") as [{ goodbye: typeof goodbye }];
  expect(shown.connected).toBe("Dein Postfach ist verbunden");
  expect(shown.reasons).toContainEqual({ code: "mail_denied", words: "Du hast der App nicht erlaubt, deine Mails zu lesen. Deshalb ist kein Postfach verbunden." });
});
