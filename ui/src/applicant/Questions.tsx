import { useId, useState, useSyncExternalStore } from "react";
import type { FormQuestion } from "../api/types";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Select } from "../Select";
import { strong } from "../settings/controls";
import type { ApplicantStore } from "./store";

/** The name of a fact that forms ask for. */
export const factName = "text-13.5 leading-1.4 font-semibold";

type Props = { t: Translate; store: ApplicantStore };

function Several({ t, store, labelledBy, question: { key, options, answer } }: Props & { labelledBy: string; question: FormQuestion }) {
  const [ticked, tick] = useState(options.filter((option) => answer?.split("\n").includes(option)));
  return (
    <form
      role="group"
      aria-labelledby={labelledBy}
      onSubmit={(event) => {
        event.preventDefault();
        store.answer(key, options.filter((option) => ticked.includes(option)).join("\n"));
      }}
      className="flex flex-col items-start gap-2"
    >
      {options.map((option) => (
        <label key={option} className="flex items-start gap-2 text-13 leading-1.45">
          <input
            type="checkbox"
            required={ticked.length === 0}
            checked={ticked.includes(option)}
            onChange={({ target }) => tick(target.checked ? [...ticked, option] : ticked.filter((one) => one !== option))}
            className="relative mt-px size-4 shrink-0 appearance-none rounded-[5px] border-[1.5px] border-ringStrong bg-panel before:absolute before:inset-0 before:m-auto before:h-[9px] before:w-[5px] before:-translate-y-px before:rotate-45 before:border-r-2 before:border-b-2 before:border-white not-checked:before:hidden checked:border-acc checked:bg-acc"
          />
          <span dir="auto" className="wrap-anywhere">
            {option}
          </span>
        </label>
      ))}
      <button type="submit" className={strong}>
        {t("applicant.keep")}
      </button>
    </form>
  );
}

function Question({ t, store, question }: Props & { question: FormQuestion }) {
  const { key, label, options, several, answer } = question;
  const id = useId();
  return (
    <li className="flex flex-col gap-1.5">
      <p id={id} dir="auto" className={`wrap-anywhere ${factName}`}>
        {label}
      </p>
      {several && options.length > 0 ? (
        <Several key={answer} t={t} store={store} labelledBy={id} question={question} />
      ) : options.length > 0 ? (
        <Select labelledBy={id} value={answer ?? ""} pick={(picked) => store.answer(key, picked)}>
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
            className="min-w-0 flex-1 resize-y rounded-[9px] bg-fill px-3 py-2 text-13 leading-1.5"
          />
          <button type="submit" className={strong}>
            {t("applicant.keep")}
          </button>
        </form>
      )}
    </li>
  );
}

/** Questions of forms that only the candidate can answer, those of 1 application when `of` names it. */
export function Questions({ t, store, of }: Props & { of?: string }) {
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
          <Question key={question.key} t={t} store={store} question={question} />
        ))}
      </ul>
    </>
  );
}
