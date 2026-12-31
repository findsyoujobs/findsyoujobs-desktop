/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { FollowedSource, SearchedBoard, Sources } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, hold, openPage, openSettings } from "../tests/fakes";

const read = new Date(2026, 11, 31, 10, 48).getTime();
const naukri: SearchedBoard = { source: "naukri", countries: ["IN"], is_enabled: true, last_read: { at: read, jobs: 80, not_wanted: 0, failure: null } };
const indeed: SearchedBoard = { source: "indeed", countries: ["IN"], is_enabled: true, last_read: { at: read, jobs: 15, not_wanted: 0, failure: "board_refused" } };
const xing: SearchedBoard = { source: "xing", countries: ["AT", "CH", "DE"], is_enabled: false, last_read: null };
const hackerNews: SearchedBoard = { source: "hackernews", countries: [], is_enabled: true, last_read: null };
const feed: FollowedSource = { url: "https://jobicy.com/?feed=job_feed", source: "rss", company: null, last_read: null };
const acme: FollowedSource = { url: "https://jobs.lever.co/acme", source: "lever", company: "Acme", last_read: null };

function sources(job_boards: SearchedBoard[], more: Partial<Sources> = {}): Sources {
  return { sources: [], job_boards, turned_off: [], company_systems: 11, missing: [], last_scan: null, scan_every: "day", next_scan_at: null, ...more };
}

async function launch(listed: Sources) {
  const core: FakeCore = fakeCore({ prefs: { titles: ["Cook"] } });
  core.answers.set("sources.list", listed);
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

async function openBoards(user: Awaited<ReturnType<typeof launch>>["user"], button: string) {
  await user.click(screen.getByRole("button", { name: button }));
  const dialog = within(screen.getByRole("dialog", { name: "Where the app looks" }));
  const board = (name: RegExp) => dialog.getByRole<HTMLInputElement>("switch", { name });
  return { dialog, board };
}

function turned(core: FakeCore): unknown[] {
  return core.sent.filter(({ name }) => name === "sources.set_enabled").map(({ input }) => input);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("R5.40: the row counts the sources that are on, of each kind", async () => {
  await launch(sources([naukri, indeed, xing, hackerNews], { sources: [feed, acme] }));
  expect(screen.getByText("Where it looks")).toBeTruthy();
  expect(screen.getByText("Sources")).toBeTruthy();
  expect(screen.getByText("15 of 16 are on. Company board systems: 11 · Job boards: 3 · RSS feeds: 1")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Change the 15" })).toBeTruthy();
});

test("R5.40: with no feed and each job board off, the row names no feeds and counts 0 job boards", async () => {
  await launch(sources([xing], { sources: [acme] }));
  expect(screen.getByText("11 of 12 are on. Company board systems: 11 · Job boards: 0")).toBeTruthy();
});

test("R5.40: the window says what the last scan got from each board, and what else the app reads", async () => {
  const { user } = await launch(sources([naukri, indeed, xing, hackerNews], { sources: [feed] }));
  const { dialog } = await openBoards(user, "Change the 15");
  expect(dialog.getByText("Boards come from your countries. A change counts from the next scan.")).toBeTruthy();
  const list = within(dialog.getByRole("list", { name: "Job boards" }));
  const rows = [
    "Naukri India 80 jobs, read Dec 31, 10:48 AM",
    "Indeed India 15 jobs, read Dec 31, 10:48 AM This job board refused the app.",
    "XING Austria, Switzerland, and Germany",
    "Hacker News Every country Not read yet",
  ];
  expect(rows.map((name) => list.getByRole("switch", { name }))).toEqual(list.getAllByRole("switch"));
  expect(list.getAllByRole<HTMLInputElement>("switch").map(({ checked }) => checked)).toEqual([true, true, false, true]);
  expect(dialog.getByText("Company board systems: 11")).toBeTruthy();
  expect(dialog.getByText("RSS feeds: 1")).toBeTruthy();
  expect(await violations()).toEqual([]);
});

test("R5.39: the boards that the app can't read yet come last, 1 row a board, with no switch", async () => {
  const missing = [
    { country: "IN", boards: ["linkedin"] },
    { country: "DE", boards: ["indeed", "linkedin", "stepstone"] },
  ];
  const { user } = await launch(sources([naukri, indeed, xing], { missing }));
  const { dialog } = await openBoards(user, "Change the 13");
  const rows = dialog.getAllByRole("listitem").map(({ textContent }) => textContent);
  expect(rows.slice(3)).toEqual(["LinkedInIndia and GermanyThe app can't read it yet", "IndeedGermanyThe app can't read it yet", "StepStoneGermanyThe app can't read it yet"]);
  expect(dialog.getAllByRole("switch")).toHaveLength(3);
  expect(await violations()).toEqual([]);
});

test("R5.40: a board turns off at once, before the core answers, and turns on again after it", async () => {
  const { core, user } = await launch(sources([naukri]));
  const { board } = await openBoards(user, "Change the 12");
  const answer = hold(core, "sources.set_enabled");
  await user.click(board(/^Naukri/));
  expect(board(/^Naukri/).checked).toBe(false);
  expect(screen.getByText("11 of 12 are on. Company board systems: 11 · Job boards: 0")).toBeTruthy();
  const off = { source: "naukri", is_enabled: false };
  expect(turned(core)).toEqual([off]);

  await user.click(board(/^Naukri/));
  expect(board(/^Naukri/).checked).toBe(true);
  expect(turned(core), "the core gets 1 change at a time, in the order of the clicks").toEqual([off]);
  core.holds.clear();
  answer();
  await vi.waitFor(() => expect(turned(core)).toEqual([off, { source: "naukri", is_enabled: true }]));
  expect(board(/^Naukri/).checked).toBe(true);
});

test("R5.40: a board that the user just turned off stays off while the core is still busy with another", async () => {
  const { core, user } = await launch(sources([naukri, indeed]));
  const { board } = await openBoards(user, "Change the 13");
  const answers = [hold(core, "sources.set_enabled")];
  await user.click(board(/^Naukri/));
  await user.click(board(/^Indeed/));
  answers.push(hold(core, "sources.set_enabled"));
  core.answers.set("sources.list", sources([{ ...naukri, is_enabled: false }, indeed]));
  const asked = core.sent.filter(({ name }) => name === "sources.list").length;
  answers[0]?.();
  await vi.waitFor(() => expect(core.sent.filter(({ name }) => name === "sources.list").length).toBeGreaterThan(asked));
  await vi.waitFor(() => expect(turned(core)).toHaveLength(2));
  expect([board(/^Naukri/).checked, board(/^Indeed/).checked]).toEqual([false, false]);
  core.answers.set("sources.list", sources([naukri, indeed].map((each) => ({ ...each, is_enabled: false }))));
  answers[1]?.();
  await vi.waitFor(() => expect(screen.getByText("11 of 13 are on. Company board systems: 11 · Job boards: 0")).toBeTruthy());
});

test("R5.40: a board that the core did not change goes back, and the window says why", async () => {
  const { core, user } = await launch(sources([naukri, indeed]));
  const { dialog, board } = await openBoards(user, "Change the 13");
  core.refusals.set("sources.set_enabled", { code: "store_failed", message: "the disk is full" });
  await user.click(board(/^Naukri/));
  expect((await dialog.findByRole("alert")).textContent).toContain("Naukri did not change");
  await vi.waitFor(() => expect(board(/^Naukri/).checked).toBe(true));
  expect(screen.getByText("13 of 13 are on. Company board systems: 11 · Job boards: 2")).toBeTruthy();

  core.refusals.clear();
  core.answers.set("sources.list", sources([{ ...naukri, is_enabled: false }, indeed]));
  await user.click(board(/^Naukri/));
  await vi.waitFor(() => expect(dialog.queryByRole("alert")).toBeNull());
  expect(board(/^Naukri/).checked).toBe(false);
});
