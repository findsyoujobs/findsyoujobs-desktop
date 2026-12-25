import { type ReactNode, useState } from "react";
import type { ApplicationStage } from "../api/types";
import { Dialog } from "../Dialog";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import type { ApplicationsStore, Logging } from "./tracker";
import { CloseButton } from "./CloseButton";
import { fieldDay, startOfDay } from "./dates";

type Props = { shell: Ready; store: ApplicationsStore; logging: Logging };

const sentStages: readonly ApplicationStage[] = ["applied", "interviewing", "offer", "rejected"];
const box = "w-full rounded-[10px] bg-fill px-3 text-[13.5px] placeholder:text-ink3";
const line = `${box} h-10`;
const area = `${box} resize-none py-2.5 leading-normal`;

function Field({ name, children }: { name: string; children: ReactNode }) {
  return (
    <label className="flex min-w-0 flex-1 flex-col gap-1.5">
      <span className="text-[12.5px] font-bold">{name}</span>
      {children}
    </label>
  );
}

export function LogForm({ shell: { t }, store, logging: { saving, error } }: Props) {
  const today = fieldDay(new Date());
  const [fields, setFields] = useState({ url: "", text: "", title: "", company: "", date: today, notes: "" });
  const [stage, setStage] = useState<ApplicationStage>("applied");
  const { url, text, title, company, date, notes } = fields;
  const ready = title.trim() !== "" && company.trim() !== "" && date !== "" && date <= today;
  const name = t("applications.form.title");

  function close(): void {
    if (!saving) store.stopLogging();
  }

  function field(key: keyof typeof fields) {
    return {
      value: fields[key],
      readOnly: saving,
      onChange: ({ target }: { target: { value: string } }) => setFields((now) => ({ ...now, [key]: target.value })),
    };
  }

  return (
    <Dialog name={name} panel="w-full max-w-[620px] rounded-[18px]" close={close}>
      <form
        className="flex min-h-0 flex-col"
        onSubmit={(event) => {
          event.preventDefault();
          if (ready && !saving) store.log({ url, text, title, company, stage, applied_at: startOfDay(date), notes });
        }}
      >
        <div className="flex items-start gap-3 pt-[18px] pb-3.5 ps-5 pe-3.5">
          <div className="min-w-0 flex-1">
            <h2 className="text-[18px] font-extrabold">{name}</h2>
            <p className="mt-1 text-[13px] leading-normal text-ink3">{t("applications.form.sub")}</p>
          </div>
          <CloseButton words={t("applications.detail.close")} close={close} />
        </div>
        <div className="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto px-5 pt-1 pb-4">
          {error !== undefined && <Failure t={t} title={t("unsaved.title", { value: t("applications.detail.name") })} error={error} />}
          <Field name={t("applications.form.link")}>
            <input {...field("url")} type="text" inputMode="url" dir="ltr" autoComplete="off" spellCheck={false} className={line} />
          </Field>
          <Field name={t("applications.form.text")}>
            <textarea {...field("text")} dir={text === "" ? undefined : "auto"} rows={3} placeholder={t("applications.form.text_hint")} className={area} />
          </Field>
          <div className="flex gap-2.5">
            <Field name={t("applications.form.job")}>
              <input {...field("title")} type="text" dir="auto" autoComplete="off" className={line} />
            </Field>
            <Field name={t("applications.form.company")}>
              <input {...field("company")} type="text" dir="auto" autoComplete="off" className={line} />
            </Field>
          </div>
          <div className="flex gap-2.5">
            <Field name={t("applications.detail.stage")}>
              <span className="relative">
                <select
                  value={stage}
                  disabled={saving}
                  onChange={({ target }) => setStage(sentStages[target.selectedIndex] ?? stage)}
                  className={`${line} appearance-none pe-8 font-semibold`}
                >
                  {sentStages.map((sent) => (
                    <option key={sent} value={sent}>
                      {t(`applications.stage.${sent}`)}
                    </option>
                  ))}
                </select>
                <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center text-ink3">
                  <Icon name="down" size={15} />
                </span>
              </span>
            </Field>
            <Field name={t("applications.form.date")}>
              <input {...field("date")} type="date" max={today} className={line} />
            </Field>
          </div>
          <Field name={t("applications.form.notes")}>
            <textarea {...field("notes")} dir={notes === "" ? undefined : "auto"} rows={2} placeholder={t("applications.form.notes_hint")} className={area} />
          </Field>
        </div>
        <div className="flex items-center gap-2 border-t border-line px-5 pt-3 pb-4">
          <p className="flex-1 text-[12px] text-ink3">{t("applications.form.local")}</p>
          <button type="button" disabled={saving} onClick={close} className="min-h-[38px] rounded-[10px] bg-panel px-3.5 text-[13.5px] font-semibold shadow-flat disabled:opacity-50">
            {t("resume.cancel")}
          </button>
          <button type="submit" disabled={saving || !ready} className="min-h-[38px] rounded-[10px] bg-acc px-[18px] text-[13.5px] font-bold text-white disabled:opacity-50">
            {t("applications.form.log")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
