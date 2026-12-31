import type { Input } from "../api/client";
import type { Applicant, ApplicationForm, CodeWanted, Facts, FormQuestion, Operation } from "../api/types";

const nothing: Facts = {
  first_name: "",
  last_name: "",
  preferred_name: "",
  email: "",
  phone: "",
  street: "",
  city: "",
  region: "",
  postal_code: "",
  country: "",
  linkedin: "",
  github: "",
  website: "",
  work_rights: [],
  notice: null,
  current_pay: null,
};

export function formOf(id: string, more: Partial<ApplicationForm> = {}): ApplicationForm {
  return { application_id: id, going: null, code: null, runs: [], questions: [], answers: [], refused: null, is_taken_over: false, ...more };
}

/** A code of 8 characters that the site mailed at 9:08, and that the form waits for until 9:28, with no mailbox to read. */
export function codeOf(more: Partial<CodeWanted> = {}): CodeWanted {
  const at = new Date(2026, 11, 30, 9, 8, 2).getTime();
  return { sent_to: "asha@example.com", length: 8, refused: null, mailbox: "off", mail_error: null, pressed_at: at, gives_up_at: at + 20 * 60_000, ...more };
}

/** The run that fills a form, at the step `progress_note`. */
export function runOf(id: string, progress_note: string | null = null): Operation {
  return {
    id, kind: "apply", state: "running", requested_by: "user", created_at: 1, started_at: 1, finished_at: null, progress: null, progress_note,
    error_code: null, retried_as: null, application_id: null, contact_id: null, job_id: null,
  };
}

/** The applicant details of a fake core, and a form for each application that nobody opened yet. */
export function fakeApplying() {
  let facts = nothing;
  let questions: FormQuestion[] = [];
  let from_resume: Facts = { ...nothing, first_name: "Asha", last_name: "Raman" };

  function applicant(): Applicant {
    return { facts, from_resume, questions };
  }

  return {
    facts: () => facts,
    resumeSays(more: Partial<Facts>): void {
      from_resume = { ...from_resume, ...more };
    },
    ask(...asked: FormQuestion[]): void {
      questions = asked;
    },
    run(name: string, input: unknown): unknown {
      switch (name) {
        case "applicant.get":
          return applicant();
        case "applicant.save":
          facts = input as Facts;
          return applicant();
        case "applicant.answer": {
          const { key, answer, sends } = input as Input<"applicant.answer">;
          const waiting = questions.find((question) => question.key === key)?.sends ?? [];
          questions = questions.map((question) => (question.key === key ? { ...question, answer, ready: sends ? [] : waiting } : question));
          return { applicant: applicant(), sends: sends ? waiting : [] };
        }
        case "apply.get":
        case "apply.start":
        case "apply.take_over":
          return formOf((input as Input<"apply.get">).id);
        case "apply.code":
          return formOf((input as Input<"apply.code">).id, { going: { operation_id: "op-1", state: "running", waits_for: null } });
        case "operations.get":
        case "operations.cancel":
          return runOf((input as Input<"operations.get">).id);
        default:
          return undefined;
      }
    },
  };
}
