import type { Input } from "../api/client";
import type { SentAct, Sends } from "../api/types";

/** A form that the app sent a day ago and that the employer's page confirmed. */
export function form(company: string, more: Partial<SentAct> = {}): SentAct {
  return {
    id: `form of ${company}`,
    action: "submit",
    application_id: `application of ${company}`,
    title: "AI Engineer",
    company,
    person: null,
    started_by: "app",
    sent_at: new Date(2026, 11, 14, 9, 42).getTime(),
    settled: "sent",
    settled_at: new Date(2026, 11, 14, 9, 43).getTime(),
    status: "submitted",
    evidence_from: "page",
    words: "Thank you for applying.",
    code: null,
    why: null,
    accepted_at: null,
    ...more,
  };
}

/** An invite with a note that the app sent and then saw on the site. */
export function invite(person: string, more: Partial<SentAct> = {}): SentAct {
  return form("Northwind Robotics", { id: `invite of ${person}`, action: "invite_with_note", person, status: null, evidence_from: null, words: "", ...more });
}

/** The core's list of what went out, which it filters and cuts into pages. */
export function fakeSends() {
  let all: readonly SentAct[] = [];
  return {
    hold(...acts: readonly SentAct[]): void {
      all = acts;
    },
    list({ action = null, settled = null, offset, limit }: Input<"sends.list">): Sends {
      const through = all.filter((act) => (action === null || act.action === action) && (settled === null || act.settled === settled));
      const first = offset ?? 0;
      return { total: through.length, site: "LinkedIn", sends: through.slice(first, first + (limit ?? 50)) };
    },
  };
}
