import { useId, useSyncExternalStore } from "react";
import type { FormQuestion, RightToWork } from "../api/types";
import { countryName } from "../countries";
import { Failure } from "../Failure";
import { Select } from "../Select";
import type { Ready } from "../shell";
import type { ApplicantStore } from "./store";

type Props = { shell: Ready; store: ApplicantStore };

function Question({ shell: { t, settings }, store, question: { key, label, options, answer, country } }: Props & { question: FormQuestion }) {
  const id = useId();
  return (
    <li className="flex flex-col gap-1.5">
      <p id={id} dir="auto" className="text-[13px] leading-[1.45] font-semibold wrap-anywhere">
        {country === null ? label : [t("applicant.rights"), countryName(settings.language, country)].join(" · ")}
      </p>
      {options.length > 0 ? (
        <Select labelledBy={id} value={answer ?? ""} pick={(picked) => store.answer(key, picked)}>
          <option value="" disabled>
            {t("applicant.pick")}
          </option>
          {options.map((option) => (
            <option key={option} value={option}>
              {country === null ? option : t(`applicant.right.${option as RightToWork}`)}
            </option>
          ))}
        </Select>
      ) : (
        <form
          key={answer}
          onSubmit={(event) => {
            event.preventDefault();
            const typed = new FormData(event.currentTarget).get("answer");
            if (typeof typed === "string" && typed.trim() !== "") store.answer(key, typed);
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
          <button id={`${id}-keep`} type="submit" aria-labelledby={`${id}-keep ${id}`} className="min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white">
            {t("applicant.keep")}
          </button>
        </form>
      )}
    </li>
  );
}

/** Questions of forms that only the candidate can answer, those of 1 application when `of` names it. */
export function Questions({ shell, store, of }: Props & { of?: string }) {
  const { t } = shell;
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
          <Question key={question.key} shell={shell} store={store} question={question} />
        ))}
      </ul>
    </>
  );
}
