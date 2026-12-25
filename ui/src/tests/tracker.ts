import type { Input } from "../api/client";
import type { Application, ApplicationEvent, ApplicationStage } from "../api/types";

type Change = Pick<ApplicationEvent, "kind" | "from_stage" | "to_stage">;

/** An application as `applications.get` answers it: an Applied one, sent at noon UTC on Nov 28 2026 and logged 2 days later. */
export function application(title = "Backend Engineer", company = "Tideline", stage: ApplicationStage = "applied"): Application {
  const at = Date.UTC(2026, 10, 30, 12);
  return {
    card: { id: title, title, company, stage, origin: "manual", applied_at: Date.UTC(2026, 10, 28, 12), stage_since: at, score: null, resume: null, news: null, has_new_mail: false },
    url: "https://tideline.example/jobs/7",
    location: "Pune",
    notes: "",
    history: [{ kind: "logged", from_stage: null, to_stage: stage, made_by: "user", at, mail: null }],
    mails: [],
  };
}

/** The applications of a fake core. An action it does not hold answers undefined. */
export function fakeTracker(applications: Application[]) {
  let kept = applications;

  function change(id: string, next: Partial<Application>, event: Change): Application {
    const found = find(id);
    const at = Date.now();
    const changed = { ...found, ...next, history: [{ ...event, made_by: "user" as const, at, mail: null }, ...found.history] };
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
        return { applications: kept.map(({ card }) => card) };
      case "applications.get":
        return find((input as Input<"applications.get">).id);
      case "mail.seen": {
        const found = find((input as Input<"mail.seen">).id);
        kept = kept.map((one) => (one === found ? { ...found, card: { ...found.card, has_new_mail: false } } : one));
        return {};
      }
      case "applications.add_manual":
        return add(input as Input<"applications.add_manual">);
      case "applications.move": {
        const { id, stage } = input as Input<"applications.move">;
        const { card } = find(id);
        return change(id, { card: { ...card, stage, stage_since: Date.now() } }, { kind: "stage_change", from_stage: card.stage, to_stage: stage });
      }
      case "applications.update": {
        const { id, notes } = input as Input<"applications.update">;
        return change(id, { notes }, { kind: "notes", from_stage: null, to_stage: null });
      }
    }
  };
}
