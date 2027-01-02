/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { PeopleAccount, Settings } from "../api/types";
import { violations } from "../tests/axe";
import { asked, card, foot, heading, press } from "../tests/card";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "../tests/fakes";

const yes = "Yes, apply for me";
const no = "No, only when I press Apply now";
const finish = "Finish setup";

async function launch(core: FakeCore) {
  vi.spyOn(navigator, "language", "get").mockReturnValue("en-US");
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  return userEvent.setup();
}

function atAutopilot(settings: Partial<Settings> = {}): FakeCore {
  return fakeCore({ settings: { country: "IN", autopilot_apply: false, ...settings }, prefs: { titles: ["Cook"] }, step: "autopilot" });
}

function answer(name: string): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("radio", { name });
}

function ends(core: FakeCore): unknown[] {
  return core.sent.filter(({ name }) => name === "settings.update" || name === "onboarding.complete").map(({ name, input }) => [name, input]);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("R4.24: step 8 asks 1 question, has Yes chosen beforehand, and turns autopilot on before the setup ends", async () => {
  const core = atAutopilot({ autopilot_min_score: 80 });
  const user = await launch(core);
  await heading("Autopilot");
  await heading("Set up your job search. 4 of 8 ready, 3 skipped.", 1);
  expect(screen.getByText("Step 8 of 8")).toBeTruthy();
  const question = within(screen.getByRole("group", { name: "Should the app apply to jobs by itself?" }));
  expect(question.getAllByRole("radio")).toEqual([answer(yes), answer(no)]);
  expect([answer(yes).checked, answer(no).checked]).toEqual([true, false]);
  expect(question.getByText("When a job scores 80 or more, the app writes your resume for it and sends the application under your name. You can stop each one.")).toBeTruthy();
  expect(question.getByText("That press writes your resume for the job and sends the application in 1 go.")).toBeTruthy();
  expect(within(foot(finish)).getAllByRole("button")).toHaveLength(1);
  expect(ends(core)).toEqual([]);

  await press(user, finish);
  await heading("Discover", 1);
  expect(ends(core)).toEqual([["settings.update", { autopilot_apply: true }], ["onboarding.complete", { step: "autopilot" }]]);
  expect(core.reported).toEqual([]);
});

test("R4.24: No keeps autopilot off, and it stays picked while the user changes another step", async () => {
  const core = atAutopilot();
  const user = await launch(core);
  await heading("Autopilot");
  await user.click(answer(no));
  expect([answer(yes).checked, answer(no).checked]).toEqual([false, true]);
  await press(user, "Change, Language and country");
  await heading("Language and country");
  expect(card()[7]).toBe("8 | Autopilot | You are here");
  await press(user, "Save");
  await heading("Autopilot");
  expect(answer(no).checked).toBe(true);
  await press(user, finish);
  await heading("Discover", 1);
  expect(asked(core, "settings.update").at(-1)).toEqual({ autopilot_apply: false });
  expect(core.settings().autopilot_apply).toBe(false);
});

test("R4.24: an answer that did not save keeps the setup open and says so above the button", async () => {
  const core = atAutopilot();
  core.refusals.set("settings.update", { code: "store_failed", detail: "disk full" });
  const user = await launch(core);
  await press(user, finish);
  const alert = await within(foot(finish)).findByRole("alert");
  expect(within(alert).getByRole("heading").textContent).toBe("Submit on autopilot did not save");
  expect(asked(core, "onboarding.complete")).toEqual([]);
  expect(core.settings().autopilot_apply).toBe(false);

  core.refusals.clear();
  await press(user, finish);
  await heading("Discover", 1);
  expect(core.settings().autopilot_apply).toBe(true);
});

test.each<[string, Partial<PeopleAccount> | null, string]>([
  ["a skipped one", null, "LinkedIn | Optional | Skipped · no referral asks | Set up"],
  ["a connected one", {}, "LinkedIn | Optional | Connected as Asha Raman | Change"],
  ["a signed-out one", { state: "signed_out" }, "LinkedIn | Optional | Paused | Change"],
])("at step 8 the row of LinkedIn names %s", async (_, account, row) => {
  const core = atAutopilot();
  if (account) core.referrals.hold(account);
  await launch(core);
  await heading("Autopilot");
  await vi.waitFor(() => expect(card()[6]).toBe(row));
});

test("at step 8 the row of LinkedIn says that the account did not load", async () => {
  const core = atAutopilot();
  core.refusals.set("referrals.list", { code: "store_failed", detail: "disk full" });
  await launch(core);
  await vi.waitFor(() => expect(card()[6]).toBe("LinkedIn | Optional | Your referrals did not open | Set up"));
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation at step 8 in %s", async (language) => {
  await launch(atAutopilot({ language }));
  await vi.waitFor(() => expect(screen.getAllByRole("radio")).toHaveLength(2));
  expect(await violations()).toEqual([]);
});
