import { type ReactNode, useSyncExternalStore } from "react";
import type { ApplicationCard, ApplicationForm, FormAnswer, FormRun, MailSignal, MailStatus } from "../api/types";
import { Questions } from "../applicant/Questions";
import { Dialog } from "../Dialog";
import { count, soon } from "../discover/words";
import { Failure } from "../Failure";
import { Hint } from "../Hint";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import { eachCost } from "../settings/cost";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { because, goesOn, joined } from "../usage/holds";
import { CodeCard, type Go } from "./CodeCard";
import type { SendingStore } from "./forms";
import { isForAPerson, standing, whyNoMail } from "./needs";
import type { ApplicationsStore } from "./tracker";

const quiet = "min-h-[34px] shrink-0 rounded-[9px] bg-panel px-3 text-13 font-semibold shadow-flat";
const strong = "min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-13 font-bold text-white";
/** A try that ends like this may have sent the form. */
const mayBeSent: readonly FormRun["status"][] = ["submitting", "submitted", "already_applied", "unconfirmed"];
const steps = ["chrome", "resume", "opening", "filling", "captcha", "sending", "code"] as const;

/** The id of the section, which a row of the history leads to. */
const formSection = "form";

type Props = { shell: Ready; store: SendingStore };
type What = { card: ApplicationCard; url: string | null; again: () => void };
type Shows = Props & Pick<What, "card"> & { form: ApplicationForm };
type Unsure = { mail: MailStatus | undefined; go: Go };
type Running = { form: ApplicationForm; step: string | undefined; go: Go };

/** What the page said, or what the app saw there. */
function Quote({ words }: { words: string }) {
  if (words === "") return null;
  return (
    <blockquote dir="auto" className="border-s-2 border-line ps-3 text-12.5 leading-1.45 text-ink2 wrap-anywhere">
      {words}
    </blockquote>
  );
}

function Answers({ t, answers }: { t: Translate; answers: readonly FormAnswer[] }) {
  if (answers.length === 0) return null;
  return (
    <details>
      <summary className="min-h-[30px] cursor-pointer text-13 font-semibold text-ink2">{t("sending.answers")}</summary>
      <dl className="flex flex-col gap-2.5 pt-2">
        {answers.map(({ section, label, answer, source, state }, at) => (
          <div key={at} className="flex flex-col gap-0.5">
            <dt dir="auto" className="text-12 text-ink3 wrap-anywhere">
              {[section, label].filter(Boolean).join(" · ")}
            </dt>
            <dd className="flex flex-wrap items-baseline gap-x-2 text-13">
              <span dir="auto" className="min-w-0 font-semibold wrap-anywhere">
                {answer}
              </span>
              <span className={`text-11.5 ${state === "failed" ? "font-semibold text-bad" : "text-ink3"}`}>{t(state === "failed" ? "sending.not_filled" : `sending.source.${source}`)}</span>
            </dd>
          </div>
        ))}
      </dl>
    </details>
  );
}

/** Leads to the mailbox that the app can't read, or shows nothing while it reads it. */
export function ToMailbox({ t, mail, go }: { t: Translate } & Unsure) {
  const why = mail && whyNoMail(mail);
  return why && <button type="button" onClick={() => go("mailbox")} className={quiet}>{t(why === "off" ? "code.connect" : "sending.sign_in")}</button>;
}

/** Shows the mails that fit this application and another one, because only the candidate can tell them apart. */
function WhichMail({ shell: { t, settings }, store, receipts }: Props & { receipts: readonly MailSignal[] }) {
  return (
    <div data-asks className="flex flex-col gap-2.5 rounded-[10px] bg-warnSoft px-3.5 py-3">
      <p id="which-mail" className="text-13 leading-1.45 font-semibold text-warnInk">{t("sending.which_mail")}</p>
      <ul aria-labelledby="which-mail" className="flex flex-col gap-2">
        {receipts.map(({ id, subject, sender, sender_name, received_at, kind }) => (
          <li key={id}>
            <button type="button" onClick={() => store.pick(id)} className="flex min-h-[34px] w-full flex-col rounded-[9px] bg-panel px-3 py-2 text-start shadow-flat">
              <span dir="auto" className="w-full text-13 font-semibold wrap-anywhere">{subject}</span>
              <span className="w-full text-12 text-ink2 wrap-anywhere">{[sender_name || sender, soon(settings.language, received_at), t(`applications.mail.kind.${kind}`)].join(" · ")}</span>
            </button>
          </li>
        ))}
      </ul>
      <Hint words={t("sending.no_mail_tip")}>
        {(tip) => <button type="button" aria-describedby={tip} onClick={() => store.pickNone(receipts.map(({ id }) => id))} className={`${quiet} self-start`}>{t("sending.no_mail")}</button>}
      </Hint>
    </div>
  );
}

/** Says when the app last looked for the receipt of a form that may have gone out. The app never sends that form again by itself. */
function NotConfirmed({ shell: { t, settings }, store, run, mail, go }: Props & Unsure & { run: FormRun }) {
  const isRead = mail === undefined || whyNoMail(mail) === undefined;
  const at = mail?.mailbox?.read_at ?? null;
  const look = at === null ? "" : t("sending.last_look", { when: soon(settings.language, at) });
  const says = [{ sent: true, words: t("sending.it_was") }, { sent: false, words: t("sending.it_was_not") }];
  return (
    <div className="flex flex-col gap-2.5 rounded-[10px] bg-fill px-3.5 py-3">
      <p className="text-13 leading-1.45 font-semibold">{isRead ? joined(t("sending.no_receipt"), look) : t("sending.no_mailbox")}</p>
      <div className="flex flex-wrap gap-2">
        <ToMailbox t={t} mail={mail} go={go} />
        {says.map(({ sent, words }) => (
          <Hint key={words} words={isRead ? t("sending.looks_again") : ""}>
            {(tip) => <button type="button" aria-describedby={tip} onClick={() => store.settle(run.id, sent)} className={quiet}>{words}</button>}
          </Hint>
        ))}
      </div>
    </div>
  );
}

/** What the form asked the user, how many answers it lacks, and what the app does after the last one. */
function Asked({ shell, store, form: { questions, is_taken_over }, card }: Shows) {
  const { t, settings } = shell;
  const open = questions.filter(({ is_open }) => is_open).length;
  let next = open > 0 ? t("sending.goes_on") : "";
  if (is_taken_over) next = t("sending.yours");
  else if (card.resume === "out_of_date") next = t("tailored.out_of_date");
  const line = joined(open > 0 ? `${t("applications.needs.answer", { number: count(settings.language, open) })}.` : "", next);
  return (
    <>
      {line !== "" && <p className="text-13 leading-1.45">{line}</p>}
      <Questions shell={shell} keep={store.answer} questions={questions} />
    </>
  );
}

function Outcome({ run, mail, go, ...shows }: Shows & Unsure & { run: FormRun }) {
  const { shell, store, card, form } = shows;
  const { t } = shell;
  const { status, code, detail, evidence } = run;
  return (
    <>
      {code !== null && code !== "cancelled" && code !== "needs_answer" && status !== "unconfirmed" && <p className="text-13 leading-1.45">{t(`error.${code}`)}</p>}
      {code !== "needs_answer" && <Quote words={evidence === "" ? detail : evidence} />}
      {status === "waiting_for_user" && <Asked {...shows} />}
      {card.form === "which_mail" && <WhichMail shell={shell} store={store} receipts={form.receipts} />}
      {card.form === "unconfirmed" && <NotConfirmed shell={shell} store={store} run={run} mail={mail} go={go} />}
    </>
  );
}

function Going({ shell, store, form: { going, code }, step, go }: Props & Running) {
  const { t } = shell;
  if (going === null) return null;
  const now = code === null ? steps.find((one) => one === step) : "code";
  return (
    <div className="flex flex-wrap items-center gap-3">
      <p role="status" className="min-w-0 flex-[1_1_200px] text-13 font-semibold text-accText">
        {going.waits_for === null ? t(`sending.step.${now ?? "queued"}`) : joined(because(shell, going.waits_for), goesOn(shell, going.waits_for))}
      </p>
      <button type="button" onClick={() => go("live")} className={quiet}>{t("live.open")}</button>
      <button type="button" onClick={() => store.stop(going.operation_id)} className={quiet}>{t("discover.score.stop")}</button>
    </div>
  );
}

/** Whether the app pressed submit and could not tell what came of it. Then its last picture is of the page after the press. */
function wasUnsure({ status, evidence_from }: FormRun) {
  return status === "unconfirmed" || evidence_from === "user" || evidence_from === "mail";
}

function Shown({ step, go, mail, ...shows }: Shows & Unsure & Pick<Running, "step">) {
  const { shell, store, form, card } = shows;
  const { t } = shell;
  const { going, refused, answers } = form;
  const [run] = form.runs;
  return (
    <>
      <Going shell={shell} store={store} form={form} step={step} go={go} />
      <CodeCard shell={shell} store={store} company={card.company} go={go} />
      {going === null && run && <Outcome {...shows} run={run} mail={mail} go={go} />}
      {going === null && refused !== null && refused !== "already_sent" && refused !== run?.code && <p className="text-13 leading-1.45">{t(`error.${refused}`)}</p>}
      <Answers t={t} answers={answers} />
      {run !== undefined && run.screenshots > 0 && (
        <p className="text-12 leading-1.45 text-ink3">
          {t(run.screenshots > 1 && wasUnsure(run) ? "sending.pictures_after" : "sending.pictures")} <bdi dir="ltr" className="font-mono wrap-anywhere">{run.folder}</bdi>
        </p>
      )}
    </>
  );
}

/** What goes out and to whom, before the app starts on the form. */
function Review({ shell: { t }, cost, card, url, again, send, close }: What & { shell: Ready; cost: string; send: () => void; close: () => void }) {
  const { title, company, resume } = card;
  const facts = [
    { name: t("sending.review.to"), words: [title, company].filter(Boolean).join(" · "), host: url === null ? undefined : new URL(url).hostname },
    { name: t("sending.review.what"), words: t("sending.review.papers"), host: undefined },
  ];
  return (
    <Dialog name={t("sending.review.title")} panel="w-full max-w-[540px] rounded-[18px]" close={close}>
      <div className="scroll-pane flex flex-col gap-3.5 py-5 ps-5 pe-2.5">
        <h2 className="text-18 font-extrabold">{t("sending.review.title")}</h2>
        <dl className="flex flex-col gap-3 rounded-xl bg-bg px-3.5 py-3">
          {facts.map(({ name, words, host }) => (
            <div key={name} className="flex flex-col gap-0.5">
              <dt className="text-12 text-ink3">{name}</dt>
              <dd dir="auto" className="text-13.5 leading-1.45 font-semibold wrap-anywhere">{words}{host !== undefined && <bdi className="block">{host}</bdi>}</dd>
            </div>
          ))}
        </dl>
        {resume === "out_of_date" && (
          <div className="flex flex-wrap items-center gap-3 rounded-[10px] bg-warnSoft px-3.5 py-3">
            <p className="min-w-0 flex-[1_1_220px] text-13 leading-1.45 font-semibold text-warnInk">{t("tailored.out_of_date")}</p>
            <button type="button" onClick={again} className={quiet}>{t("tailored.again")}</button>
          </div>
        )}
        {resume === "writing" && <p className="text-13 leading-1.45 text-ink2">{t("sending.review.waits")}</p>}
        <p className="text-13 leading-1.45 text-ink2">{joined(t("sending.review.how"), cost)}</p>
        <div className="flex flex-wrap justify-end gap-2">
          <button type="button" onClick={close} className={quiet}>{t("resume.cancel")}</button>
          <button type="button" onClick={send} className={`${strong} min-w-0 wrap-anywhere`}>{t("sending.review.send", { company })}</button>
        </div>
      </div>
    </Dialog>
  );
}

/** Does what `standing` names for a stopped form, or goes to the first control of the form where the user has to say something. */
export function moveOn(board: ApplicationsStore, card: ApplicationCard, posting: string | null): void {
  const { form: read } = board.sending.read();
  const form = read.phase === "shown" ? read.form : undefined;
  const url = form?.runs[0]?.final_url || posting;
  const canTry = (card.form === "not_sent" || card.form === "stopped") && (form?.refused ?? null) === null;
  if (canTry || (card.form === "answered" && card.resume === "out_of_date")) board.sending.review(true);
  else if (card.form === "answered") board.sending.start();
  else if (card.form === "closed") board.put("remove", card);
  else if (isForAPerson(card.form) && url !== null) board.openLink(card.id, url, "form");
  else {
    const section = document.getElementById(formSection);
    (section?.querySelector<HTMLElement>("[data-asks] :is(select, textarea, button)") ?? section)?.focus();
  }
}

/** The 1 action that moves a stopped form on, when it is not another try. The user can finish a form by hand that refused an answer, and one they took over. */
function Finish({ shell, board, card, form, url }: { shell: Ready; board: ApplicationsStore; card: ApplicationCard; form: ApplicationForm; url: string | null }) {
  const { t } = shell;
  const page = form.runs[0]?.final_url || url;
  const isByHand = form.questions.some(({ is_open, refused }) => is_open && (form.is_taken_over || refused !== null));
  const isPersonal = isForAPerson(card.form) || isByHand || form.is_taken_over;
  if (!isPersonal && card.form !== "answered" && card.form !== "closed") return null;
  return (
    <>
      {isByHand
        ? page !== null && <button type="button" onClick={() => board.openLink(card.id, page, "form")} className={quiet}>{t("applications.needs.finish")}</button>
        : <button type="button" onClick={() => moveOn(board, card, url)} className={strong}>{standing(shell, card)?.act}</button>}
      {isPersonal && <button type="button" onClick={() => board.move(card.id, "applied")} className={quiet}>{t("sending.sent_myself")}</button>}
    </>
  );
}

/** The employer's own form for 1 application: what the app does with it, and what became of it. */
export function Sending({ shell, store, models, board, go, ...what }: Props & What & Pick<Running, "go"> & { models: ModelsStore; board: ApplicationsStore }) {
  const { t } = shell;
  const cost = joined(t("sending.calls"), eachCost(shell, useSyncExternalStore(models.subscribe, models.read), "apply"));
  const { mail } = useSyncExternalStore(board.subscribe, board.read);
  const { id, form, step, isReviewing, failed } = useSyncExternalStore(store.subscribe, store.read);
  const shown = form.phase === "shown" ? form.form : undefined;
  const [run] = shown?.runs ?? [];
  const isAsking = run?.status === "waiting_for_user" && shown?.questions.some(({ is_open }) => is_open);
  const canStart = shown !== undefined && shown.going === null && shown.refused === null && !isAsking && !what.card.is_sent;
  const isByHand = what.card.is_sent && run !== undefined && !mayBeSent.includes(run.status);
  const isUnsure = what.card.form === "unconfirmed" || what.card.form === "which_mail";
  const isStuck = what.card.form !== null && !["filling", "not_sent", "stopped"].includes(what.card.form);
  let line: ReactNode = null;
  if (isByHand) line = t("error.already_sent");
  else if (what.card.form === "answered") line = t("applications.needs.is.answered");
  else if (shown?.going === null && !isUnsure) line = t(run === undefined ? "sending.none" : `sending.status.${run.status}`);
  return (
    <section id={formSection} tabIndex={-1} aria-label={t("sending.title")} aria-busy={form.phase === "loading"} className="flex shrink-0 flex-col gap-3 rounded-xl bg-bg px-3.5 py-3">
      <div className="flex flex-wrap items-center gap-3">
        <span className="grid size-9 shrink-0 place-items-center rounded-[9px] bg-accSoft text-accText">
          <Icon name="briefcase" size={18} />
        </span>
        <div className="min-w-0 flex-[1_1_200px]">
          <h3 className="text-13.5 font-semibold">{t("sending.title")}</h3>
          {line !== null && <p role="status" className="text-12 text-ink3">{line}</p>}
        </div>
        {shown?.going === null && !what.card.is_sent && <Finish shell={shell} board={board} card={what.card} form={shown} url={what.url} />}
        {canStart && what.card.form !== "answered" && (
          <button type="button" title={t("sending.start_tip")} onClick={() => store.review(true)} className={isStuck ? quiet : strong}>
            {t("sending.start")}
          </button>
        )}
      </div>
      {form.phase === "unopened" && id !== undefined && <Failure t={t} title={t("sending.unopened")} error={form.error} again={t("failed.retry")} retry={() => store.open(id)} />}
      {failed !== undefined && failed.act !== "code" && <Failure t={t} title={t(`sending.failed.${failed.act}`)} error={failed.error} again={t("failed.retry")} retry={failed.retry} cost={failed.act === "start" ? cost : undefined} />}
      {shown !== undefined && !isByHand && <Shown shell={shell} store={store} card={what.card} form={shown} step={step} mail={mail} go={go} />}
      {isReviewing && canStart && (
        <Review
          shell={shell}
          cost={cost}
          {...what}
          again={() => {
            store.review(false);
            what.again();
          }}
          send={store.start}
          close={() => store.review(false)}
        />
      )}
    </section>
  );
}
