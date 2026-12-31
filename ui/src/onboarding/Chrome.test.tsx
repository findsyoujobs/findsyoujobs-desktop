/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type Prefs, type WantedPlace } from "../api/types";
import { violations } from "../tests/axe";
import { asked, button, card, foot, heading, press } from "../tests/card";
import { chrome, type FakeCore, fakeCore, fakeDisplay, hold, openPage } from "../tests/fakes";

const without = "Continue without Chrome for now";
const looking = "Looking for it on this computer.";
const broken = { code: "browser_failed", detail: "launch_failed: exit status: 3" };
const old = { ...chrome, needs: "159.0.8154.107" };
const kept = { settings: { country: "IN" }, prefs: { titles: ["Cook"] } };

async function launch(core: FakeCore) {
  vi.spyOn(navigator, "language", "get").mockReturnValue("en-US");
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  return userEvent.setup();
}

/** A core on a computer with no Google Chrome. */
function bare(more: Parameters<typeof fakeCore>[0] = {}): FakeCore {
  const core = fakeCore({ ...kept, ...more });
  core.answers.set("browser.status", { chrome: null });
  return core;
}

function install(core: FakeCore, found_at_start = false): Promise<void> {
  core.answers.set("browser.status", { chrome: { ...chrome, found_at_start } });
  return emit(eventChannel, { type: "browser.status_changed" });
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("Change on a Chrome the app found shows its version and its place, and Continue goes back to the user's own step", async () => {
  const core = fakeCore({ ...kept, step: "model" });
  const user = await launch(core);
  await heading("Set up your job search. 2 of 6 ready.", 1);
  await press(user, "Change, Google Chrome");
  await heading("Google Chrome");
  expect(screen.getByText("Step 5 of 6")).toBeTruthy();
  expect(card().slice(0, 2)).toEqual(["Language and country | English · India | Change", "2 | AI model | You are here"]);
  expect(screen.getByText("Google Chrome 143.0.7499.110")).toBeTruthy();
  expect(screen.getByText("/Applications/Google Chrome.app").parentElement?.textContent).toBe("/Applications/Google Chrome.app · found when the app started");
  expect(screen.getByText("Ready")).toBeTruthy();
  expect(screen.getByText("Chrome runs in the background on a profile of its own. Your own windows, tabs and sign-ins stay as they are.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
  await press(user, "Continue");
  await heading("AI model");
  expect(asked(core, "onboarding.complete")).toEqual([]);
  expect(asked(core, "browser.status")).toEqual([{}]);
});

test("with no Chrome the user stops at step 5, which says so, opens the download and asks again on a press", async () => {
  const core = bare({ step: "wanted" });
  const user = await launch(core);
  await heading("What you want");
  expect(card()[4]).toBe("5 | Google Chrome");
  await vi.waitFor(() => expect(button("Continue").disabled).toBe(false));
  await press(user, "Continue");

  await heading("Google Chrome");
  expect(card()[3]).toBe("What you want | 1 title · 1 place · all job types | Change");
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain("Google Chrome isn't on this Mac.");
  expect(alert.textContent).toContain("Install Chrome, and this step checks itself. Other browsers don't work yet.");
  expect(screen.getByText("Applications start once Chrome is found.")).toBeTruthy();
  expect(asked(core, "onboarding.complete")).toEqual([{ step: "wanted" }]);

  core.answers.set("app.open_external", { url: "https://www.google.com/chrome/" });
  await user.click(within(alert).getByRole("button", { name: "Download Chrome" }));
  expect(asked(core, "app.open_external")).toEqual([{ url: "https://www.google.com/chrome/" }]);
  await user.click(within(alert).getByRole("button", { name: "Check again" }));
  await vi.waitFor(() => expect(asked(core, "browser.status")).toHaveLength(2));
  expect(await screen.findByText("Google Chrome isn't on this Mac.")).toBeTruthy();

  await press(user, without);
  await heading("Job-search mailbox");
  expect(asked(core, "onboarding.complete")).toEqual([{ step: "wanted" }, { step: "chrome" }]);
});

test("a Chrome installed while step 5 waits shows by itself, and Continue goes on", async () => {
  const core = bare({ step: "chrome" });
  const user = await launch(core);
  await screen.findByRole("alert");
  await install(core);
  expect((await screen.findByText("/Applications/Google Chrome.app")).parentElement?.textContent).toBe("/Applications/Google Chrome.app");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(asked(core, "onboarding.complete")).toEqual([]);
  await press(user, "Continue");
  await press(user, "Skip this step");
  await heading("Discover", 1);
});

test("a Chrome installed during an earlier step marks its row, and the setup then passes step 5 over", async () => {
  const core = bare({ step: "wanted" });
  const user = await launch(core);
  await heading("Set up your job search. 2 of 6 ready, 1 skipped.", 1);
  await install(core);
  await heading("Set up your job search. 3 of 6 ready, 1 skipped.", 1);
  expect(card()[4]).toBe("Google Chrome | Found on this Mac · version 143 | Change");
  await press(user, "Continue");
  await press(user, "Skip this step");
  await heading("Discover", 1);
});

test("a save on an earlier row never ends the setup for a user at step 5", async () => {
  const core = fakeCore({ ...kept, step: "chrome" });
  const user = await launch(core);
  await screen.findByText("Google Chrome 143.0.7499.110");
  await press(user, "Change, Language and country");
  await heading("Language and country");
  expect(card()[4]).toBe("5 | Google Chrome | You are here");
  await press(user, "Save");
  await heading("Google Chrome");
  expect(asked(core, "onboarding.complete")).toEqual([{ step: "language" }]);
});

test("while the app looks, step 5 says so, and the user can go on once it knows", async () => {
  const core = fakeCore({ ...kept, step: "chrome" });
  const answer = hold(core, "browser.status");
  await launch(core);
  await heading("Google Chrome");
  expect(screen.getByText(looking)).toBeTruthy();
  expect(button("Continue").disabled).toBe(true);
  answer();
  await screen.findByText("Google Chrome 143.0.7499.110");
  expect(screen.queryByText(looking)).toBeNull();
  expect(button("Continue").disabled).toBe(false);
});

test("a Chrome that does not start says so in place of missing, and Check again asks once more", async () => {
  const core = fakeCore({ ...kept, step: "chrome" });
  core.refusals.set("browser.status", broken);
  const user = await launch(core);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("Google Chrome did not start");
  expect(alert.textContent).toContain("Open Chrome once yourself. If it does not open either, install it again.");
  expect(alert.textContent).toContain("browser_failed");
  expect(alert.textContent).not.toContain("PDF");
  expect(button(without).disabled).toBe(false);
  core.refusals.clear();
  await press(user, "Check again");
  await screen.findByText("Google Chrome 143.0.7499.110");
  expect(screen.queryByRole("alert")).toBeNull();
});

test("R9.9: a Chrome that is too old stops step 5, which names both versions, and an updated one is ready after Check again", async () => {
  const core = fakeCore({ ...kept, step: "wanted" });
  core.answers.set("browser.status", { chrome: old });
  const user = await launch(core);
  await heading("What you want");
  await vi.waitFor(() => expect(card()[4]).toBe("5 | Google Chrome"));
  await press(user, "Continue");

  await heading("Google Chrome");
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain("Google Chrome 143.0.7499.110 is too old for the app.");
  expect(alert.textContent).toContain("The app needs version 159.0.8154.107 or newer. Update Chrome or download it again, then check again.");
  expect(within(alert).getByRole("button", { name: "Download Chrome" })).toBeTruthy();
  expect(screen.getByText("Applications start once Chrome is updated.")).toBeTruthy();
  expect(screen.queryByText("Ready")).toBeNull();
  expect(button(without).disabled).toBe(false);

  core.answers.set("browser.status", { chrome: { ...chrome, version: "159.0.8154.107" } });
  await user.click(within(alert).getByRole("button", { name: "Check again" }));
  await screen.findByText("Google Chrome 159.0.8154.107");
  expect(screen.queryByRole("alert")).toBeNull();
  await press(user, "Continue");
  await heading("Job-search mailbox");
});

test("an old answer never hides a Chrome that a later question found", async () => {
  const core = bare({ step: "chrome" });
  const answer = hold(core, "browser.status");
  const user = await launch(core);
  await heading("Google Chrome");
  await vi.waitFor(() => expect(asked(core, "browser.status")).toHaveLength(1));
  core.holds.clear();
  await install(core);
  await screen.findByText("Google Chrome 143.0.7499.110");
  core.answers.set("browser.status", { chrome: null });
  answer();
  await user.tab();
  expect(screen.getByText("Google Chrome 143.0.7499.110")).toBeTruthy();
});

test("a download page that does not open says why", async () => {
  const core = bare({ step: "chrome" });
  core.refusals.set("app.open_external", { code: "link_not_opened", detail: "no browser" });
  const user = await launch(core);
  await press(user, "Download Chrome");
  const alert = await within(foot(without)).findByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("The link did not open");
  expect(alert.textContent).toContain("link_not_opened");
});

test.each([
  ["windows", "PC"],
  ["linux", "computer"],
])("on %s the step and its row name a %s", async (os, computer) => {
  await launch(bare({ step: "chrome", info: { os } }));
  expect(await screen.findByText(`Google Chrome isn't on this ${computer}.`)).toBeTruthy();
  await launch(fakeCore({ ...kept, step: "language", info: { os } }));
  await vi.waitFor(() => expect(card()[4]).toBe(`Google Chrome | Found on this ${computer} · version 143 | Change`));
});

const berlin: WantedPlace = { geonames_id: 2950159, label: "Berlin, Germany", kind: "city" };

test.each<[string, Partial<Prefs>]>([
  ["1 title · 2 places · Full time and Contract", { titles: ["Cook"], places: [berlin, { ...berlin, geonames_id: 1 }], job_types: ["full_time", "contract"] }],
  ["2 titles · any place · all job types", { titles: ["Cook", "Baker"], places: [] }],
])("the row of a finished job search reads %s", async (line, prefs) => {
  await launch(fakeCore({ ...kept, step: "chrome", prefs }));
  await vi.waitFor(() => expect(card()[3]).toBe(`What you want | ${line} | Change`));
});

test("a job search that did not open says so on its row", async () => {
  const core = fakeCore({ ...kept, step: "chrome" });
  core.refusals.set("prefs.get", { code: "store_failed", detail: "disk full" });
  await launch(core);
  await vi.waitFor(() => expect(card()[3]).toBe("What you want | Your job search did not open | Change"));
});

test("a user who finished the setup is never asked for Chrome again", async () => {
  const core = bare({ step: "done" });
  await launch(core);
  await heading("Discover", 1);
  await openPage();
  await heading("Discover", 1);
  expect(asked(core, "browser.status")).toEqual([]);
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation in any state of step 5 in %s", async (language) => {
  const core = fakeCore({ ...kept, settings: { country: "IN", language }, step: "chrome" });
  const answer = hold(core, "browser.status");
  await launch(core);
  await vi.waitFor(() => expect(document.querySelectorAll("li[aria-current=step] h2[tabindex]")).toHaveLength(1));
  expect(await violations()).toEqual([]);
  answer();
  await screen.findByText(/143\.0\.7499\.110/);
  expect(await violations()).toEqual([]);
  core.answers.set("browser.status", { chrome: null });
  await emit(eventChannel, { type: "browser.status_changed" });
  await screen.findByRole("alert");
  expect(await violations()).toEqual([]);
  core.answers.set("browser.status", { chrome: old });
  await emit(eventChannel, { type: "browser.status_changed" });
  await screen.findByText(/159\.0\.8154\.107/);
  expect(await violations()).toEqual([]);
  core.refusals.set("browser.status", broken);
  await emit(eventChannel, { type: "browser.status_changed" });
  await screen.findByText("browser_failed");
  expect(await violations()).toEqual([]);
});
