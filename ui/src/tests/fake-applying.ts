import type { Input } from "../api/client";
import type { Applicant, ApplicationForm, Facts, FormQuestion } from "../api/types";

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
  return { application_id: id, going: null, runs: [], questions: [], answers: [], refused: null, is_taken_over: false, ...more };
}

/** The applicant details of a fake core, and a form for each application that nobody opened yet. */
export function fakeApplying() {
  let facts = nothing;
  let questions: FormQuestion[] = [];

  function applicant(): Applicant {
    return { facts, from_resume: { ...nothing, first_name: "Asha", last_name: "Raman" }, questions };
  }

  return {
    facts: () => facts,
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
          const { key, answer } = input as Input<"applicant.answer">;
          questions = questions.map((question) => (question.key === key ? { ...question, answer } : question));
          return { applicant: applicant(), sends: questions.find((question) => question.key === key)?.sends ?? [] };
        }
        case "apply.get":
        case "apply.take_over":
          return formOf((input as Input<"apply.get">).id);
        default:
          return undefined;
      }
    },
  };
}
