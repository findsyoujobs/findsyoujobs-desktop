import { type ReactNode, useState, useSyncExternalStore } from "react";
import type { ApplicationCard, ApplicationForm, FormAnswer, FormRun } from "../api/types";
import { Questions } from "../applicant/Questions";
import type { ApplicantStore } from "../applicant/store";
import { Dialog } from "../Dialog";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import { eachCost } from "../settings/cost";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { because, goesOn, joined } from "../usage/holds";
import { CodeCard } from "./CodeCard";
import type { SendingStore } from "./forms";

const quiet = "min-h-[34px] shrink-0 rounded-[9px] bg-panel px-3 text-[13px] font-semibold shadow-flat";
const strong = "min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white";
const steps = ["resume", "opening", "filling", "captcha", "sending", "code"] as const;

type Props = { shell: Ready; store: SendingStore };
type Running = { form: ApplicationForm; step: string | undefined; watch: () => void };

/** What the page said, or what the app saw there. */
function Quote({ words }: { words: string }) {
  if (words === "") return null;
  return (
    <blockquote dir="auto" className="border-s-2 border-line ps-3 text-[12.5px] leading-[1.45] text-ink2 wrap-anywhere">
      {words}
    </blockquote>
  );
}

function Answers({ t, answers }: { t: Translate; answers: readonly FormAnswer[] }) {
  if (answers.length === 0) return null;
  return (
    <details>
      <summary className="min-h-[30px] cursor-pointer text-[13px] font-semibold text-ink2">{t("sending.answers")}</summary>
      <dl className="flex flex-col gap-2.5 pt-2">
        {answers.map(({ section, label, answer, source, state }, at) => (
          <div key={at} className="flex flex-col gap-0.5">
            <dt dir="auto" className="text-[12px] text-ink3 wrap-anywhere">
              {[section, label].filter(Boolean).join(" · ")}
            </dt>
            <dd className="flex flex-wrap items-baseline gap-x-2 text-[13px]">
              <span dir="auto" className="min-w-0 font-semibold wrap-anywhere">
                {answer}
              </span>
              <span className={`text-[11.5px] ${state === "failed" ? "font-semibold text-bad" : "text-ink3"}`}>{t(state === "failed" ? "sending.not_filled" : `sending.source.${source}`)}</span>
            </dd>
          </div>
        ))}
      </dl>
    </details>
  );
}

/** Asks what only the candidate can find out, because the app never sends a form that may have gone out. */
function WasItSent({ t, store, run }: { t: Translate; store: SendingStore; run: FormRun }) {
  return (
    <div className="flex flex-col gap-2.5 rounded-[10px] bg-warnSoft px-3.5 py-3">
      <p className="text-[13px] leading-[1.45] font-semibold text-warnInk">{t("sending.was_it_sent")}</p>
      <div className="flex flex-wrap gap-2">
        <button type="button" onClick={() => store.settle(run.id, true)} className={quiet}>{t("sending.it_was")}</button>
        <button type="button" onClick={() => store.settle(run.id, false)} className={quiet}>{t("sending.it_was_not")}</button>
      </div>
    </div>
  );
}

function Outcome({ shell: { t }, store, applicant, application, run }: Props & { applicant: ApplicantStore; application: string; run: FormRun }) {
  const { status, code, detail, evidence } = run;
  return (
    <>
      {code !== null && code !== "cancelled" && status !== "unconfirmed" && <p className="text-[13px] leading-[1.45]">{t(`error.${code}`)}</p>}
      {code !== "needs_answer" && <Quote words={evidence === "" ? detail : evidence} />}
      {status === "waiting_for_user" && <Questions t={t} store={applicant} of={application} />}
      {status === "unconfirmed" && <WasItSent t={t} store={store} run={run} />}
    </>
  );
}

function Going({ shell, store, form: { going, code }, step, watch }: Props & Running) {
  const { t } = shell;
  if (going === null) return null;
  const now = code === null ? steps.find((one) => one === step) : "code";
  return (
    <div className="flex flex-wrap items-center gap-3">
      <p role="status" className="min-w-0 flex-[1_1_200px] text-[13px] font-semibold text-accText">
        {going.waits_for === null ? t(`sending.step.${now ?? "queued"}`) : joined(because(shell, going.waits_for), goesOn(shell, going.waits_for))}
      </p>
      <button type="button" onClick={watch} className={quiet}>{t("live.open")}</button>
      <button type="button" onClick={() => store.stop(going.operation_id)} className={quiet}>{t("discover.score.stop")}</button>
    </div>
  );
}

function Shown({ shell, store, applicant, company, form, step, watch }: Props & Running & { applicant: ApplicantStore; company: string }) {
  const { t } = shell;
  const { going, refused, answers } = form;
  const [run] = form.runs;
  return (
    <>
      <Going shell={shell} store={store} form={form} step={step} watch={watch} />
      <CodeCard shell={shell} store={store} company={company} />
      {going === null && run && <Outcome shell={shell} store={store} applicant={applicant} application={form.application_id} run={run} />}
      {going === null && refused !== null && refused !== "already_sent" && refused !== run?.code && <p className="text-[13px] leading-[1.45]">{t(`error.${refused}`)}</p>}
      <Answers t={t} answers={answers} />
      {run !== undefined && run.screenshots > 0 && (
        <p className="text-[12px] leading-[1.45] text-ink3">
          {t("sending.pictures")} <bdi dir="ltr" className="font-mono wrap-anywhere">{run.folder}</bdi>
        </p>
      )}
    </>
  );
}

type What = { card: ApplicationCard; url: string | null; again: () => void };

/** What goes out and to whom, before the app starts on the form. */
function Review({ shell: { t }, cost, card, url, again, send, close }: What & { shell: Ready; cost: string; send: () => void; close: () => void }) {
  const { title, company, resume } = card;
  const facts = [
    { name: t("sending.review.to"), words: [title, company].filter(Boolean).join(" · "), host: url === null ? undefined : new URL(url).hostname },
    { name: t("sending.review.what"), words: t("sending.review.papers"), host: undefined },
  ];
  return (
    <Dialog name={t("sending.review.title")} panel="w-full max-w-[540px] rounded-[18px]" close={close}>
      <div className="flex flex-col gap-3.5 overflow-y-auto p-5">
        <h2 className="text-[18px] font-extrabold">{t("sending.review.title")}</h2>
        <dl className="flex flex-col gap-3 rounded-xl bg-bg px-3.5 py-3">
          {facts.map(({ name, words, host }) => (
            <div key={name} className="flex flex-col gap-0.5">
              <dt className="text-[12px] text-ink3">{name}</dt>
              <dd dir="auto" className="text-[13.5px] leading-[1.45] font-semibold wrap-anywhere">{words}{host !== undefined && <bdi className="block">{host}</bdi>}</dd>
            </div>
          ))}
        </dl>
        {resume === "out_of_date" && (
          <div className="flex flex-wrap items-center gap-3 rounded-[10px] bg-warnSoft px-3.5 py-3">
            <p className="min-w-0 flex-[1_1_220px] text-[13px] leading-[1.45] font-semibold text-warnInk">{t("tailored.out_of_date")}</p>
            <button type="button" onClick={again} className={quiet}>{t("tailored.again")}</button>
          </div>
        )}
        {resume === "writing" && <p className="text-[13px] leading-[1.45] text-ink2">{t("sending.review.waits")}</p>}
        <p className="text-[13px] leading-[1.45] text-ink2">{joined(t("sending.review.how"), cost)}</p>
        <div className="flex flex-wrap justify-end gap-2">
          <button type="button" onClick={close} className={quiet}>{t("resume.cancel")}</button>
          <button type="button" onClick={send} className={`${strong} min-w-0 wrap-anywhere`}>{t("sending.review.send", { company })}</button>
        </div>
      </div>
    </Dialog>
  );
}

/** The employer's own form for 1 application: what the app does with it, and what became of it. */
export function Sending({ shell, store, models, applicant, watch, ...what }: Props & What & Pick<Running, "watch"> & { models: ModelsStore; applicant: ApplicantStore }) {
  const [reviewing, setReviewing] = useState(false);
  const { t } = shell;
  const cost = joined(t("sending.calls"), eachCost(shell, useSyncExternalStore(models.subscribe, models.read), "apply"));
  const { id, form, step, failed } = useSyncExternalStore(store.subscribe, store.read);
  const shown = form.phase === "shown" ? form.form : undefined;
  const [run] = shown?.runs ?? [];
  const canStart = shown !== undefined && shown.going === null && shown.refused === null;
  let line: ReactNode = null;
  if (shown?.going === null) line = t(run === undefined ? "sending.none" : `sending.status.${run.status}`);
  return (
    <section aria-label={t("sending.title")} aria-busy={form.phase === "loading"} className="flex shrink-0 flex-col gap-3 rounded-xl bg-bg px-3.5 py-3">
      <div className="flex flex-wrap items-center gap-3">
        <span className="grid size-9 shrink-0 place-items-center rounded-[9px] bg-accSoft text-accText">
          <Icon name="briefcase" size={18} />
        </span>
        <div className="min-w-0 flex-[1_1_200px]">
          <h3 className="text-[14px] font-bold">{t("sending.title")}</h3>
          {line !== null && <p role="status" className="text-[12.5px] text-ink3">{line}</p>}
        </div>
        {canStart && (
          <button type="button" title={t("sending.start_tip")} onClick={() => setReviewing(true)} className={strong}>
            {t("sending.start")}
          </button>
        )}
      </div>
      {form.phase === "unopened" && id !== undefined && <Failure t={t} title={t("sending.unopened")} error={form.error} again={t("failed.retry")} retry={() => store.open(id)} />}
      {failed !== undefined && failed.act !== "code" && <Failure t={t} title={t(`sending.failed.${failed.act}`)} error={failed.error} again={t("failed.retry")} retry={failed.retry} cost={failed.act === "start" ? cost : undefined} />}
      {shown !== undefined && <Shown shell={shell} store={store} applicant={applicant} company={what.card.company} form={shown} step={step} watch={watch} />}
      {reviewing && canStart && (
        <Review
          shell={shell}
          cost={cost}
          {...what}
          again={() => {
            setReviewing(false);
            what.again();
          }}
          send={() => {
            setReviewing(false);
            store.start();
          }}
          close={() => setReviewing(false)}
        />
      )}
    </section>
  );
}
