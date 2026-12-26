import { useId } from "react";
import type { AskedQuestion, FormQuestion } from "../api/types";
import type { Translate } from "../i18n/i18n";
import { Select } from "../Select";

type Asked = FormQuestion & Partial<Pick<AskedQuestion, "refused">>;
type Props = { t: Translate; keep: (key: string, answer: string) => void };

function Question({ t, keep, question: { key, label, options, answer, refused } }: Props & { question: Asked }) {
  const id = useId();
  const why = refused && answer === null ? `${id}-why` : undefined;
  return (
    <li className="flex flex-col gap-1.5">
      <p id={id} dir="auto" className="text-[13px] leading-[1.45] font-semibold wrap-anywhere">
        {label}
      </p>
      {refused && why !== undefined && (
        <p id={why} dir="auto" className="text-[12.5px] leading-[1.45] font-semibold text-bad wrap-anywhere">
          {`${t("sending.not_filled")}: ${refused.answer}`}
          {refused.error !== "" && <span className="block font-normal">{refused.error}</span>}
        </p>
      )}
      {options.length > 0 ? (
        <Select labelledBy={id} describedBy={why} value={answer ?? ""} pick={(picked) => keep(key, picked)}>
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
            if (typeof typed === "string" && typed.trim() !== "") keep(key, typed);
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
            aria-describedby={why}
            aria-invalid={why !== undefined}
            defaultValue={answer ?? refused?.answer ?? ""}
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

/** Questions of forms that only the candidate can answer, in the order they come in. */
export function Questions({ t, keep, questions }: Props & { questions: readonly Asked[] }) {
  return (
    <ul aria-label={t("applicant.questions")} className="flex flex-col gap-4">
      {questions.map((question) => (
        <Question key={question.key} t={t} keep={keep} question={question} />
      ))}
    </ul>
  );
}
