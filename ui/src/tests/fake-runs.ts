import type { Input } from "../api/client";
import type { RunKind, RunLine, Runs, Used } from "../api/types";

export const unused: Used = { calls: 0, paid: 0, plan: 0, local: 0, unpriced: 0, tokens_in: 0, tokens_out: 0, spend_usd: 0 };

/** A run that the app started by itself a day ago, that took 38 seconds and that did its work. */
export function ran(kind: RunKind, more: Partial<RunLine> = {}): RunLine {
  return {
    id: kind,
    kind,
    runs: 1,
    application_id: null,
    title: null,
    company: null,
    person: null,
    chat_id: null,
    chat: null,
    started_by: "app",
    at: new Date(2026, 11, 14, 9, 42).getTime(),
    took_ms: 38_000,
    ended: "done",
    code: null,
    used: unused,
    ...more,
  };
}

/** A form that the employer of `company` has. */
export function filled(company: string, more: Partial<RunLine> = {}): RunLine {
  return ran("apply", { id: `form of ${company}`, company, title: "AI Engineer", application_id: `application of ${company}`, ...more });
}

/** The core's list of what ran, which it filters and cuts into pages. */
export function fakeRuns() {
  let all: readonly RunLine[] = [];
  return {
    hold(...lines: readonly RunLine[]): void {
      all = lines;
    },
    list({ kinds = null, ended = null, offset, limit }: Input<"runs.list">): Runs {
      const through = all.filter((line) => (kinds === null || kinds.includes(line.kind)) && (ended === null || ended.includes(line.ended)));
      const first = offset ?? 0;
      return { total: through.length, site: "LinkedIn", lines: through.slice(first, first + (limit ?? 50)) };
    },
  };
}
