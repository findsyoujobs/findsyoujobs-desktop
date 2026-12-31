import { type ReactNode, useState } from "react";
import type { Job, Referrer } from "../api/types";
import { CloseButton } from "../applications/CloseButton";
import { Dialog } from "../Dialog";
import { Failure } from "../Failure";
import type { Ready } from "../shell";
import type { DiscoverStore } from "./store";

const line = "h-10 w-full rounded-[10px] bg-fill px-3 text-13.5";
const quiet = "min-h-[38px] rounded-[10px] bg-panel px-3.5 text-13.5 font-semibold shadow-flat disabled:opacity-50";

function Field({ name, children }: { name: string; children: ReactNode }) {
  return (
    <label className="flex flex-col gap-1.5">
      <span className="text-12.5 font-bold">{name}</span>
      {children}
    </label>
  );
}

/** Who refers the candidate for 1 job, and whether a form may name them. */
export function ReferrerForm({ shell: { t }, store, job, close }: { shell: Ready; store: DiscoverStore; job: Job; close: () => void }) {
  const [typed, setTyped] = useState<Referrer>(job.referrer ?? { name: "", contact: "", may_name: false });
  const [{ isSaving, error }, setSaving] = useState<{ isSaving: boolean; error?: unknown }>({ isSaving: false });
  const { name, contact, may_name } = typed;
  const canSave = !isSaving && name.trim() !== "";
  const title = t("discover.referrer.add");

  async function save(referrer: Referrer | null): Promise<void> {
    setSaving({ isSaving: true });
    try {
      await store.setReferrer(job.id, referrer);
      close();
    } catch (error: unknown) {
      reportError(error);
      setSaving({ isSaving: false, error });
    }
  }

  return (
    <Dialog name={title} panel="w-full max-w-[460px] rounded-[18px]" close={close}>
      <form
        className="flex min-h-0 flex-col"
        onSubmit={(event) => {
          event.preventDefault();
          if (canSave) void save(typed);
        }}
      >
        <div className="flex items-start gap-3 pt-[18px] pb-3.5 ps-5 pe-3.5">
          <div className="min-w-0 flex-1">
            <h2 className="text-18 font-extrabold">{title}</h2>
            <p className="mt-1 text-13 leading-1.5 text-ink3">{t("discover.referrer.sub")}</p>
          </div>
          <CloseButton words={t("applications.detail.close")} close={close} />
        </div>
        <div className="flex flex-col gap-3.5 px-5 pt-1 pb-4">
          {error !== undefined && <Failure t={t} title={t("discover.referrer.failed")} error={error} />}
          <Field name={t("discover.referrer.name")}>
            <input type="text" dir="auto" autoComplete="off" maxLength={200} value={name} onChange={({ target }) => setTyped({ ...typed, name: target.value })} className={line} />
          </Field>
          <Field name={t("discover.referrer.contact")}>
            <input type="text" dir="auto" autoComplete="off" spellCheck={false} maxLength={200} value={contact} onChange={({ target }) => setTyped({ ...typed, contact: target.value })} className={line} />
          </Field>
          <label className="flex items-start gap-2.5">
            <input type="checkbox" checked={may_name} aria-describedby="may_name" onChange={({ target }) => setTyped({ ...typed, may_name: target.checked })} className="mt-0.5 size-4 shrink-0 accent-acc" />
            <span className="text-13.5 leading-1.45 font-semibold">{t("discover.referrer.may_name")}</span>
          </label>
          <p id="may_name" className="text-12.5 leading-1.45 text-ink3">
            {t("discover.referrer.may_name_line")}
          </p>
        </div>
        <div className="flex items-center gap-2 border-t border-line px-5 pt-3 pb-4">
          {job.referrer !== null && (
            <button type="button" disabled={isSaving} onClick={() => void save(null)} className={quiet}>
              {t("discover.referrer.remove")}
            </button>
          )}
          <button type="button" onClick={close} className={`ms-auto ${quiet}`}>
            {t("resume.cancel")}
          </button>
          <button type="submit" disabled={!canSave} className="min-h-[38px] rounded-[10px] bg-acc px-[18px] text-13.5 font-bold text-white disabled:opacity-50">
            {t("resume.save")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
