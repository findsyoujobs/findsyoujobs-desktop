/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen } from "@testing-library/dom";
import { afterEach, expect, test, vi } from "vitest";
import type { Scoring } from "../api/types";
import { fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { job, jobList, row } from "../tests/jobs";
import { laidOut, pageNow, type Window } from "../tests/laid-out";

const going = { scored: 1, total: 3, most_usd: 0.24, waits_for: null, is_resumed: false };
const states = {
  "no model": { missing: "model", run: null, ended: null },
  "no resume": { missing: "resume", run: null, ended: null },
  "no model in a run": { missing: "model", run: going, ended: null },
  "no resume in a run": { missing: "resume", run: going, ended: null },
  ready: { missing: null, run: null, ended: null },
} satisfies Record<string, Scoring>;

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

async function discover(language: "en" | "de" | "ar", scoring: Scoring, width: number, height: number): Promise<Window> {
  const core = fakeCore({ settings: { language } });
  core.answers.set("jobs.list", jobList([row("1", "AI Engineer")], { to_score: ["1", "2"] }));
  core.answers.set("jobs.get", job());
  core.answers.set("scoring.status", scoring);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay({ width });
  await openPage();
  await screen.findByRole("article");
  return { width, height, html: pageNow() };
}

test.each([
  ["en", 1280, 800, 156],
  ["de", 1280, 800, 156],
  ["ar", 1280, 800, 156],
  ["en", 1024, 680, 176],
  ["de", 1024, 680, 176],
  ["ar", 1024, 680, 176],
] as const)("in %s at %i x %i, the bar over the jobs is as tall as its words while no run can start, and keeps its height in every other state", async (language, width, height, kept) => {
  const windows = new Map<string, Window>();
  for (const [state, scoring] of Object.entries(states)) windows.set(state, await discover(language, scoring, width, height));
  const bars = await laidOut(windows, (page) => {
    const bar = page.querySelector("main section") as Element;
    const { height: tall, bottom } = bar.getBoundingClientRect();
    return { tall, under: bottom - (bar.lastElementChild as Element).getBoundingClientRect().bottom };
  });
  for (const state of ["no model", "no resume"]) {
    expect(bars.get(state)?.under, state).toBeCloseTo(8, 0);
    expect(bars.get(state)?.tall, state).toBeLessThan(kept);
  }
  for (const state of ["no model in a run", "no resume in a run", "ready"]) expect(bars.get(state)?.tall, state).toBeGreaterThanOrEqual(kept);
}, 120_000);
