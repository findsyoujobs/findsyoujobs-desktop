/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen } from "@testing-library/dom";
import { afterEach, expect, test, vi } from "vitest";
import type { Operation, Scoring } from "../api/types";
import { fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { job, jobList, row } from "../tests/jobs";
import { laidOut, pageNow, type Window } from "../tests/laid-out";

const languages = ["ar", "de", "en", "es", "fr", "hi", "it", "ja", "nl", "pl", "pt", "ru", "zh"] as const;
const sizes = { wide: { width: 1280, height: 800 }, narrow: { width: 1024, height: 680 } } as const;
type Language = (typeof languages)[number];
type Size = keyof typeof sizes;

const jobs = Array.from({ length: 1333 }, (_, at) => `job-${at}`);
const each_usd = 0.0761;
const going = { scored: 312, total: jobs.length, most_usd: each_usd * jobs.length, waits_for: null, is_resumed: false };
const idle = { missing: null, run: null, ended: null };
const states = {
  "no model": { scoring: { ...idle, missing: "model" }, to_score: jobs },
  "no resume": { scoring: { ...idle, missing: "resume" }, to_score: jobs },
  "no model in a run": { scoring: { ...idle, missing: "model", run: going }, to_score: [] },
  "no resume in a run": { scoring: { ...idle, missing: "resume", run: going }, to_score: [] },
  ready: { scoring: idle, to_score: jobs },
  "in a run": { scoring: { ...idle, run: going }, to_score: [] },
} satisfies Record<string, { scoring: Scoring; to_score: string[] }>;

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

async function discover(language: Language, size: Size, answers: Record<string, unknown>): Promise<Window> {
  const core = fakeCore({ settings: { language, spend_limit_day_usd: null, spend_limit_month_usd: null } });
  core.answers.set("jobs.get", job());
  core.answers.set("jobs.list", jobList([row("1", "AI Engineer")]));
  for (const [name, answer] of Object.entries(answers)) core.answers.set(name, answer);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay({ width: sizes[size].width });
  await openPage();
  await screen.findByRole("article");
  return { ...sizes[size], html: pageNow() };
}

test.each([
  ["wide", 76],
  ["narrow", 88],
] as const)("in each language, the bar in a %s window is as tall as its words while no run can start, and keeps %i px from a press to the end of the run", async (size, kept) => {
  const windows = new Map<string, Window>();
  for (const language of languages) {
    for (const [state, { scoring, to_score }] of Object.entries(states)) {
      const list = jobList([row("1", "AI Engineer")], { to_score, price: { provider: "openai", model: "gpt-9", each_usd } });
      windows.set(`${language}, ${state}`, await discover(language, size, { "jobs.list": list, "scoring.status": scoring }));
    }
  }
  const bars = await laidOut(windows, (page) => {
    const bar = page.querySelector("main section") as Element;
    const { height: tall, bottom } = bar.getBoundingClientRect();
    return { tall, under: bottom - (bar.lastElementChild as Element).getBoundingClientRect().bottom };
  });
  const wrong = [...bars].filter(([state, { tall, under }]) => (/no (model|resume)$/.test(state) ? Math.abs(under - 8) >= 0.5 : tall !== kept));
  expect(wrong).toEqual([]);
}, 120_000);

test.each(["wide", "narrow"] as const)("in each language, the list of jobs in a %s window starts at most 335 px from the top, with the bar that starts a run over it", async (size) => {
  const windows = new Map<string, Window>();
  const list = jobList([row("1", "AI Engineer")], { to_score: jobs, price: { provider: "openai", model: "gpt-9", each_usd } });
  for (const language of languages) windows.set(language, await discover(language, size, { "jobs.list": list }));
  const tops = await laidOut(windows, (page) => (page.querySelector("main li") as Element).getBoundingClientRect().top);
  expect([...tops].filter(([, top]) => top > 335)).toEqual([]);
}, 120_000);

test("in a narrow window, a long word in a job's title breaks, so the title does not end in the middle of a letter", async () => {
  const windows = new Map([["long", await discover("en", "narrow", { "jobs.list": jobList([row("1", "Data Engineer 4 (Python/Scala/AWS/Pyspark)")]) })]]);
  const titles = await laidOut(windows, (page) => {
    const { scrollWidth, clientWidth } = page.querySelector("main li button [dir=auto]") as Element;
    return { scrollWidth, clientWidth };
  });
  const { scrollWidth, clientWidth } = titles.get("long") ?? { scrollWidth: 1, clientWidth: 0 };
  expect(scrollWidth).toBeLessThanOrEqual(clientWidth);
}, 120_000);

const at = (day: number, hour: number): number => new Date(2026, 11, day, hour).getTime();
const scan = (finished_at: number, more: Partial<Operation> = {}): Operation => ({
  id: "scan-1",
  kind: "scan",
  state: "succeeded",
  requested_by: "user",
  created_at: finished_at,
  started_at: finished_at,
  finished_at,
  progress: null,
  progress_note: null,
  error_code: null,
  retried_as: null,
  application_id: null,
  contact_id: null,
  job_id: null,
  ...more,
});
const headers = {
  "both scans today": [scan(at(31, 10)), at(31, 22)],
  "the last one on an earlier day": [scan(at(28, 17)), at(31, 22)],
  "the next one on a later day": [scan(at(31, 10)), at(32, 10)],
  "a scan that failed": [scan(at(28, 17), { state: "failed", error_code: "network" }), at(31, 22)],
} as const satisfies Record<string, [Operation, number]>;

test("R5.20: in each language, the line of the last and the next scan is 1 line in the narrow window", async () => {
  const windows = new Map<string, Window>();
  for (const language of languages) {
    for (const [state, [last, next_scan_at]] of Object.entries(headers)) {
      const sources = { sources: [], job_boards: [], company_systems: 0, missing: [], last_scan: null, scan_every: "day", next_scan_at };
      windows.set(`${language}, ${state}`, await discover(language, "narrow", { "operations.list": { operations: [last], total: 1 }, "sources.list": sources }));
    }
  }
  const lines = await laidOut(windows, (page) => {
    const line = page.createRange();
    line.selectNodeContents(page.querySelector("main p[role=status]") as Element);
    return new Set([...line.getClientRects()].map(({ bottom }) => Math.round(bottom))).size;
  });
  expect([...lines].filter(([, count]) => count !== 1)).toEqual([]);
}, 120_000);

test("R5.39: in each language, what the app did not read is 1 line in the narrow window", async () => {
  const windows = new Map<string, Window>();
  const unread = Array.from({ length: 1200 }, (_, at) => ({ url: `https://jobs.lever.co/acme${at}`, source: "lever", company: null, failure: "board_unreachable" }));
  const missing = [{ country: "DE", boards: ["linkedin", "stepstone"] }];
  const last_scan = { read: 2, new_jobs: 3, unread, read_none: false, not_wanted: 0, is_search_old: false, empty_titles: [] };
  for (const language of languages) {
    const sources = { sources: [], job_boards: [], company_systems: 0, missing, last_scan, scan_every: "day", next_scan_at: at(31, 22) };
    windows.set(language, await discover(language, "narrow", { "operations.list": { operations: [scan(at(31, 10))], total: 1 }, "sources.list": sources }));
  }
  const lines = await laidOut(windows, (page) => {
    const words = page.createRange();
    words.selectNodeContents(page.querySelector("main button.bg-warnSoft > span") as Element);
    return new Set([...words.getClientRects()].map(({ bottom }) => Math.round(bottom))).size;
  });
  expect([...lines].filter(([, count]) => count !== 1)).toEqual([]);
}, 120_000);
