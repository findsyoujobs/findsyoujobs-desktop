import type { Input } from "../api/client";
import type { Application, ApplicationEvent, ApplicationStage } from "../api/types";

type Change = Pick<ApplicationEvent, "kind" | "from_stage" | "to_stage">;

/** An application as `applications.get` answers it: an Applied one, sent at noon UTC on Nov 28 2026 and logged 2 days later. */
export function application(title = "Backend Engineer", company = "Tideline", stage: ApplicationStage = "applied"): Application {
  const at = Date.UTC(2026, 10, 30, 12);
  return {
    card: { id: title, job_id: title, title, company, stage, origin: "manual", applied_at: Date.UTC(2026, 10, 28, 12), is_sent: true, is_archived: false, needs_user: false, is_settled: false, stage_since: at, score: null, resume: null, form: null, run_wants: null, waits_for: null, open_questions: 0, news: null, has_new_mail: false, mail_to_answer: null },
    url: "https://tideline.example/jobs/7",
    location: "Pune",
    notes: "",
    history: [{ kind: "logged", from_stage: null, to_stage: stage, made_by: "user", at, mail: null, form: null, reply: null, answer: null, picked: null }],
    mails: [],
  };
}

/** The applications of a fake core. An action it does not hold answers undefined. */
export function fakeTracker(applications: Application[]) {
  let kept = applications;
  let removed: Application[] = [];

  function change(id: string, next: Partial<Application>, event: Change): Application {
    const found = find(id);
    const at = Date.now();
    const changed = { ...found, ...next, history: [{ ...event, made_by: "user" as const, at, mail: null, form: null, reply: null, answer: null, picked: null }, ...found.history] };
    kept = [changed, ...kept.filter((other) => other !== found)];
    return changed;
  }

  function find(id: string): Application {
    const found = kept.find(({ card }) => card.id === id);
    if (found === undefined) throw new Error(`the fake core has no application ${id}`);
    return found;
  }

  function add({ title, company, stage, applied_at, url, notes }: Input<"applications.add_manual">): Application {
    const added = application(title, company, stage);
    kept = [{ ...added, card: { ...added.card, applied_at }, url: url ?? null, notes: notes ?? "" }, ...kept];
    return find(title);
  }

  return function run(name: string, input: unknown): unknown {
    switch (name) {
      case "applications.list":
        return { applications: kept.map(({ card }) => card), autopilot: null };
      case "applications.get":
        return find((input as Input<"applications.get">).id);
      case "mail.seen": {
        const found = find((input as Input<"mail.seen">).id);
        kept = kept.map((one) => (one === found ? { ...found, card: { ...found.card, has_new_mail: false, mail_to_answer: null, needs_user: found.card.needs_user && found.card.mail_to_answer === null } } : one));
        return {};
      }
      case "applications.add_manual":
        return add(input as Input<"applications.add_manual">);
      case "applications.move": {
        const { id, stage } = input as Input<"applications.move">;
        const { card } = find(id);
        return change(id, { card: { ...card, stage, stage_since: Date.now() } }, { kind: "stage_change", from_stage: card.stage, to_stage: stage });
      }
      case "applications.remove": {
        const gone = find((input as Input<"applications.remove">).id);
        removed = [gone, ...removed];
        kept = kept.filter((one) => one !== gone);
        return {};
      }
      case "applications.archive":
      case "applications.restore": {
        const { id } = input as Input<"applications.archive">;
        kept = [...removed.filter(({ card }) => card.id === id), ...kept];
        removed = removed.filter(({ card }) => card.id !== id);
        const found = find(id);
        const put = { ...found, card: { ...found.card, is_archived: name === "applications.archive" } };
        kept = kept.map((one) => (one === found ? put : one));
        return put;
      }
      case "applications.set_settled": {
        const { id, is_settled } = input as Input<"applications.set_settled">;
        const found = find(id);
        const put = { ...found, card: { ...found.card, is_settled } };
        kept = kept.map((one) => (one === found ? put : one));
        return put;
      }
      case "applications.update": {
        const { id, notes } = input as Input<"applications.update">;
        return change(id, { notes }, { kind: "notes", from_stage: null, to_stage: null });
      }
    }
  };
}
