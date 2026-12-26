import { useId, useSyncExternalStore } from "react";
import type { FormQuestion } from "../api/types";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Select } from "../Select";
import type { ApplicantStore } from "./store";

/** `kept` hears that the core has a new answer. */
type Props = { t: Translate; store: ApplicantStore; kept?: (() => void) | undefined };

function Question({ t, store, kept, question: { key, label, options, answer } }: Props & { question: FormQuestion }) {
  const id = useId();
  return (
    <li className="flex flex-col gap-1.5">
      <p id={id} dir="auto" className="text-[13px] leading-[1.45] font-semibold wrap-anywhere">
        {label}
      </p>
      {options.length > 0 ? (
        <Select labelledBy={id} value={answer ?? ""} pick={(picked) => store.answer(key, picked, kept)}>
          <option value="" disabled>
            {t("applicant.pick")}
          </option>
          {options.map((option) => (
            <option key={option} value={option}>
              {option}
            </option>
          ))}
        </Select>
      ) : (
        <form
          key={answer}
          onSubmit={(event) => {
            event.preventDefault();
            const typed = new FormData(event.currentTarget).get("answer");
            if (typeof typed === "string" && typed.trim() !== "") store.answer(key, typed, kept);
          }}
          className="flex items-end gap-2"
        >
          <textarea
            name="answer"
            dir="auto"
            rows={2}
            required
            maxLength={2000}
            aria-labelledby={id}
            defaultValue={answer ?? ""}
            className="min-w-0 flex-1 resize-y rounded-[9px] bg-fill px-3 py-2 text-[13px] leading-[1.45]"
          />
          <button type="submit" className="min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white">
            {t("applicant.keep")}
          </button>
        </form>
      )}
    </li>
  );
}

/** Questions of forms that only the candidate can answer, those of 1 application when `of` names it. */
export function Questions({ t, store, kept, of }: Props & { of?: string }) {
  const state = useSyncExternalStore(store.subscribe, store.read);
  if (state.phase !== "known") return null;
  const { applicant, unanswered } = state;
  const questions = applicant.questions.filter(({ application_id }) => of === undefined || application_id === of);
  if (questions.length === 0) return null;
  return (
    <>
      {unanswered && <Failure t={t} title={t("applicant.unanswered")} error={unanswered.error} again={t("unsaved.retry")} retry={unanswered.retry} />}
      <ul aria-label={t("applicant.questions")} className="flex flex-col gap-4">
        {questions.map((question) => (
          <Question key={question.key} t={t} store={store} kept={kept} question={question} />
        ))}
      </ul>
    </>
  );
}
