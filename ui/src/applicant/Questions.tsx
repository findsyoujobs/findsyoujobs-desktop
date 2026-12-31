import { useId } from "react";
import type { AskedQuestion, FormQuestion } from "../api/types";
import { Select } from "../Select";
import { strong } from "../settings/controls";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import type { Sends } from "./store";

/** The name of a fact that forms ask for. */
export const factName = "text-13.5 leading-1.4 font-semibold";

type Asked = FormQuestion & Partial<Pick<AskedQuestion, "refused" | "is_open">>;
type Props = { shell: Ready; keep: (key: string, answer: string) => void; sent?: Sends | undefined };

function Question({ shell: { t, settings }, keep, sent, question: { key, label, kind, options, answer, refused, is_open = false, sends } }: Props & { question: Asked }) {
  const id = useId();
  const why = refused && is_open ? `${id}-why` : undefined;
  const going = sent?.key === key ? sent.companies : [];
  const goes = sends.length > 0 && String(sends) !== String(going) ? `${id}-goes` : undefined;
  const about = [why, goes].filter(Boolean).join(" ") || undefined;
  const names = (companies: readonly string[]) => t("applicant.sends", { companies: new Intl.ListFormat(settings.language).format(companies) });
  const field = {
    name: "answer",
    required: true,
    "aria-labelledby": id,
    "aria-describedby": about,
    "aria-invalid": why !== undefined,
    defaultValue: answer ?? refused?.answer ?? "",
    className: "min-w-0 flex-1 resize-y rounded-[9px] bg-fill px-3 py-2 text-13 leading-1.5",
  };
  return (
    <li data-asks={is_open || undefined} className="flex flex-col gap-1.5">
      <p id={id} dir="auto" className={`wrap-anywhere ${factName}`}>
        {label}
      </p>
      {refused && why !== undefined && (
        <p id={why} dir="auto" className="text-12.5 leading-1.45 font-semibold text-bad wrap-anywhere">
          {`${t("sending.not_filled")}: ${refused.answer}`}
          {refused.error !== "" && <span className="block font-normal">{refused.error}</span>}
        </p>
      )}
      {options.length > 0 ? (
        <Select labelledBy={id} describedBy={about} value={answer ?? ""} pick={(picked) => keep(key, picked)}>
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
          {kind === "text" ? <textarea {...field} dir="auto" rows={2} maxLength={2000} /> : <input {...field} type={kind} step="any" />}
          <button type="submit" aria-label={`${t("applicant.keep")}, ${label}`} className={strong}>
            {t("applicant.keep")}
          </button>
        </form>
      )}
      {goes !== undefined && (
        <p id={goes} className="text-12.5 leading-1.45 text-ink2 wrap-anywhere">
          {names(sends)}
        </p>
      )}
      {going.length > 0 && <p role="status" className="text-12.5 leading-1.45 font-semibold text-accText wrap-anywhere">{joined(names(going), t("sending.step.queued"))}</p>}
    </li>
  );
}

/** Questions of forms that only the candidate can answer, in the order they come in. */
export function Questions({ shell, keep, sent, questions }: Props & { questions: readonly Asked[] }) {
  const { t } = shell;
  return (
    <ul aria-label={t("applicant.questions")} className="flex flex-col gap-4">
      {questions.map((question) => (
        <Question key={question.key} shell={shell} keep={keep} sent={sent} question={question} />
      ))}
    </ul>
  );
}
