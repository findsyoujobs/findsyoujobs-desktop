import { useId } from "react";
import type { ApplicationCard, ApplicationForm, AskedQuestion } from "../api/types";
import { standing, Ticks } from "../applicant/Questions";
import type { SendingStore } from "../applications/forms";
import { Hint } from "../Hint";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";

type Props = { shell: Ready; store: SendingStore; card: ApplicationCard; form: ApplicationForm };

const field = "min-h-9 w-full rounded-[9px] bg-fill px-[11px] py-2 text-13 leading-1.5";

/** Few short answers stand side by side. */
function isShort(options: readonly string[]): boolean {
  return options.length < 4 && options.join("").length < 25;
}

function Answer({ t, name, labelledBy, describedBy, question, draft }: { t: Ready["t"]; name: string; labelledBy: string; describedBy: string | undefined; question: AskedQuestion; draft: (words: string) => void }) {
  const { kind, options, refused } = question;
  const was = standing(question);
  const onChange = ({ target }: { target: { value: string } }) => draft(target.value);
  const about = { name, required: true, "aria-labelledby": labelledBy, "aria-describedby": describedBy, "aria-invalid": refused !== null };
  if (kind === "choices") return <div role="group" aria-labelledby={labelledBy} aria-describedby={describedBy} className="flex flex-col gap-2"><Ticks name={name} options={options} kept={was} keep={draft} /></div>;
  if (options.length > 0 && isShort(options)) {
    return (
      <div role="radiogroup" aria-labelledby={labelledBy} aria-describedby={describedBy} className="flex flex-wrap gap-1.5">
        {options.map((option) => (
          <label key={option} className="relative grid min-h-[34px] place-items-center rounded-[9px] bg-fill px-4 text-13 font-semibold outline-offset-2 outline-acc has-checked:bg-acc has-checked:text-white has-focus-visible:outline-2">
            <input type="radio" name={name} value={option} required checked={option === was} onChange={onChange} className="absolute inset-0 appearance-none outline-none" />
            <span dir="auto">{option}</span>
          </label>
        ))}
      </div>
    );
  }
  if (options.length > 0) {
    return (
      <div className="relative">
        <select {...about} value={options.includes(was) ? was : ""} onChange={onChange} className={`${field} appearance-none truncate pe-8 font-semibold`}>
          <option value="" disabled>{t("applicant.pick")}</option>
          {options.map((option) => <option key={option} value={option}>{option}</option>)}
        </select>
        <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center text-ink3"><Icon name="down" size={15} /></span>
      </div>
    );
  }
  if (kind === "text") return <textarea {...about} dir="auto" rows={1} maxLength={2000} value={was} onChange={onChange} className={`${field} field-sizing-content max-h-40 resize-none`} />;
  return <input {...about} type={kind} step="any" value={was} onChange={onChange} className={field} />;
}

/** The questions of a form that only the candidate can answer, with 1 button for all of them. */
export function Ask({ shell: { t, settings }, store, card, form: { questions, is_taken_over } }: Props) {
  const id = useId();
  const open = questions.filter(({ is_open }) => is_open);
  const others = [...new Set(open.flatMap(({ sends }) => sends))].filter((company) => company !== card.company);
  const sends = others.length > 0 ? t("applicant.sends", { companies: new Intl.ListFormat(settings.language).format(others) }) : "";
  const stays = is_taken_over ? t("sending.yours") : card.resume === "out_of_date" ? t("tailored.out_of_date") : "";
  const line = joined(stays, sends);
  return (
    <form
      aria-label={t("applicant.questions")}
      onSubmit={(event) => {
        event.preventDefault();
        const said = open.map((question) => [question.key, standing(question)] as const);
        if (said.every(([, words]) => words.trim() !== "")) store.answerAll(said);
      }}
      className="mt-2 flex flex-col gap-3 rounded-xl bg-panel p-3 text-12.5 shadow-cardSh"
    >
      {open.map((question, at) => (
        <div key={question.key} className="flex flex-col gap-1.5">
          <p id={`${id}${at}`} dir="auto" className="font-semibold wrap-anywhere">{question.label}</p>
          {question.refused && <p id={`${id}${at}-why`} dir="auto" className="text-bad wrap-anywhere">{question.refused.error || t("sending.not_filled")}</p>}
          <Answer t={t} name={`${at}`} labelledBy={`${id}${at}`} describedBy={question.refused ? `${id}${at}-why` : undefined} question={question} draft={(words) => store.draft(question.key, words)} />
        </div>
      ))}
      {line !== "" && <p className="leading-1.45 text-ink2">{line}</p>}
      <Hint words={joined(t("row.save_tip"), stays === "" ? t("sending.goes_on") : "")}>
        {(hint) => <button type="submit" aria-describedby={hint} className="min-h-9 rounded-[9px] bg-acc px-3.5 text-13 font-bold text-white">{t("row.save")}</button>}
      </Hint>
    </form>
  );
}
