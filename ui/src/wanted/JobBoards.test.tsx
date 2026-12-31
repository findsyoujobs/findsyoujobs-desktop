/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { SearchedBoard, Sources } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";

const read = new Date(2026, 11, 31, 10, 48).getTime();
const naukri: SearchedBoard = { source: "naukri", countries: ["IN"], is_enabled: true, last_read: { at: read, jobs: 80, not_wanted: 0, failure: null } };
const reed: SearchedBoard = { source: "reed", countries: ["GB"], is_enabled: true, last_read: { at: read, jobs: 0, not_wanted: 0, failure: "board_refused" } };
const xing: SearchedBoard = { source: "xing", countries: ["AT", "CH", "DE"], is_enabled: false, last_read: null };

function sources(...boards: SearchedBoard[]): Sources {
  return { sources: [], job_boards: boards, missing: [], last_scan: null, scan_every: "day", next_scan_at: null };
}

async function launch(...boards: SearchedBoard[]) {
  const core: FakeCore = fakeCore({ prefs: { titles: ["Cook"] } });
  core.answers.set("sources.list", sources(...boards));
  core.answers.set("sources.set_enabled", {});
  mockIPC(core.answer);
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await openSettings(user);
  await user.click(screen.getByRole("button", { name: "Job search" }));
  await screen.findByRole("radiogroup", { name: "Look for new jobs" });
  return { core, user };
}

async function openBoards(user: Awaited<ReturnType<typeof launch>>["user"]) {
  await user.click(screen.getByRole("button", { name: "Change, Job boards" }));
  return within(screen.getByRole("dialog", { name: "Where the app looks" }));
}

function turned(core: FakeCore): unknown[] {
  return core.sent.filter(({ name }) => name === "sources.set_enabled").map(({ input }) => input);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("R5.26: the job search names the boards that are on, and the window says what the last scan got from each", async () => {
  const { user } = await launch(naukri, reed, xing);
  expect(screen.getByText("2 of 3 on: Naukri and Reed")).toBeTruthy();
  const dialog = await openBoards(user);
  expect(dialog.getByText("Boards come from your countries. A change counts from the next scan.")).toBeTruthy();
  const rows = [
    "Naukri India 80 jobs, read Dec 31, 10:48 AM",
    "Reed United Kingdom 0 jobs, read Dec 31, 10:48 AM This job board refused the app.",
    "XING Austria, Switzerland, and Germany",
  ];
  expect(rows.map((name) => dialog.getByRole("switch", { name }))).toEqual(dialog.getAllByRole("switch"));
  expect(dialog.getAllByRole<HTMLInputElement>("switch").map(({ checked }) => checked)).toEqual([true, true, false]);
  expect(await violations()).toEqual([]);
});

test("R5.26: a board turns off at once, before the core answers, and turns on again", async () => {
  const { core, user } = await launch(naukri);
  const dialog = await openBoards(user);
  let answer = (): void => undefined;
  core.holds.set("sources.set_enabled", new Promise<void>((resolve) => (answer = resolve)));
  const naukriSwitch = dialog.getByRole<HTMLInputElement>("switch", { name: /^Naukri/ });
  await user.click(naukriSwitch);
  expect(naukriSwitch.checked).toBe(false);
  expect(screen.getByText("All of them are off")).toBeTruthy();
  expect(turned(core)).toEqual([{ source: "naukri", is_enabled: false }]);

  core.answers.set("sources.list", sources({ ...naukri, is_enabled: false }));
  answer();
  await user.click(naukriSwitch);
  expect(turned(core).slice(1)).toEqual([{ source: "naukri", is_enabled: true }]);
});

test("a board that the core did not change goes back, and the window says why", async () => {
  const { core, user } = await launch(naukri, reed);
  const dialog = await openBoards(user);
  core.refusals.set("sources.set_enabled", { code: "store_failed", message: "the disk is full" });
  await user.click(dialog.getByRole("switch", { name: /^Naukri/ }));
  expect((await dialog.findByRole("alert")).textContent).toContain("Naukri did not change");
  await vi.waitFor(() => expect(dialog.getByRole<HTMLInputElement>("switch", { name: /^Naukri/ }).checked).toBe(true));
  expect(screen.getByText("2 of 2 on: Naukri and Reed")).toBeTruthy();
});

test("with no job board in the user's countries, the job search says nothing of boards", async () => {
  await launch();
  expect(screen.queryByText("Where it looks")).toBeNull();
});
