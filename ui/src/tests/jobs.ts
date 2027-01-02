import type { CallPrice, Fit, Job, JobList, JobRow } from "../api/types";

const day = 86_400_000;
const now = Date.now();

/** A model that takes 8 cents for each call. */
export const key8: CallPrice = { provider: "openai", model: "gpt-6.3-astra", each_usd: 0.08 };

/** An open job in Berlin that nothing has scored. */
export function row(id: string, title: string, more: Partial<JobRow> = {}): JobRow {
  return {
    id,
    title,
    company: "Halcyon Labs",
    location: "Berlin",
    names_place: true,
    workplace: "hybrid",
    posted_at: now - 2 * day,
    source: "greenhouse",
    pay: null,
    is_new: false,
    is_older: false,
    is_closed: false,
    is_trashed: false,
    misses: null,
    is_place_unclear: false,
    is_place_unread: false,
    text_error: null,
    is_text_short: false,
    is_duplicate: false,
    score: null,
    is_score_old: false,
    has_score_failed: false,
    is_scoring: false,
    ...more,
  };
}

export function jobList(jobs: JobRow[], more: Partial<JobList> = {}): JobList {
  const waiting = jobs.filter((job) => job.is_older).length;
  const older = waiting === jobs.length ? 0 : waiting;
  const unclear = jobs.filter((job) => job.is_place_unclear).length;
  return { counts: { all: jobs.length - older, new: 1, closed: waiting, trashed: 0, left_out: 0 }, older, hidden: 0, unclear, unclear_unread: 0, to_score: [], price: key8, gave_up: 0, gave_up_by: null, unfiltered: jobs.length, jobs, ...more };
}

/** The first job, as the pane shows it. */
export function job(more: Partial<Job> = {}): Job {
  return {
    id: "1",
    url: "https://boards.greenhouse.io/halcyon/jobs/1",
    title: "AI Engineer",
    company: "Halcyon Labs",
    location: "Berlin",
    names_place: true,
    workplace: "hybrid",
    description: "Build the agents.\n- Write Rust\n- Ship weekly\nApply in English.",
    is_unread: false,
    posted_at: now - 2 * day,
    source: "greenhouse",
    pay: { min: 90_000, max: 120_000, currency: "EUR", text: "€90,000 to €120,000" },
    last_seen_at: now,
    closed_at: null,
    trashed_at: null,
    misses: null,
    is_place_unclear: false,
    is_place_unread: false,
    by_hand_on: null,
    duplicates: [],
    is_tracked: false,
    can_score: true,
    fit: null,
    scoring: null,
    score_error: null,
    price: key8,
    referrer: null,
    ...more,
  };
}

export const fit: Fit = {
  score: 86,
  reasons: [
    { kind: "gap", text: "Your resume names no Go", quote: "and Go" },
    { kind: "fit", text: "You ran a billing service", quote: "own the billing service" },
  ],
  factors: [
    { axis: "nice_to_haves", value: 0.2, evidence: "No Kafka" },
    { axis: "hard_requirements", value: 0.75, evidence: "Python and SQL" },
    { axis: "years", value: 0.5, evidence: "3 of 5 years" },
  ],
  breakdown_md: "The gap is **Go**.\n[Apply here](https://evil.example)",
  model: "claude-haiku-5.5",
  scored_at: now,
  out_of_date: null,
};
