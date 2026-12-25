import type { Application, ApplicationEvent, ApplicationStage, RequestedBy } from "../api/types";
import type { ApplicantStore } from "../applicant/store";
import { Dialog } from "../Dialog";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { Avatar } from "../Avatar";
import { CloseButton } from "./CloseButton";
import { Sending } from "./Sending";
import { ResumeRow } from "./Tailored";
import { type ApplicationsStore, type Draft, type Opened, stages } from "./tracker";

type Props = { shell: Ready; store: ApplicationsStore; opened: Opened; draft: Draft | undefined };
type FoundProps = Props & { application: Application };

const makers: Readonly<Record<RequestedBy, { name: "user" | "agent" | "app"; look: string }>> = {
  user: { name: "user", look: "bg-fill text-ink2" },
  agent: { name: "agent", look: "bg-accSoft text-accText" },
  schedule: { name: "app", look: "bg-goodSoft text-goodInk" },
  app: { name: "app", look: "bg-goodSoft text-goodInk" },
};

function StagePicker({ t, stage, move }: { t: Translate; stage: ApplicationStage; move: (stage: ApplicationStage) => void }) {
  return (
    <span className="relative shrink-0">
      <select
        aria-label={t("applications.detail.stage")}
        value={stage}
        onChange={({ target }) => {
          const next = stages[target.selectedIndex];
          if (next) move(next);
        }}
        className={`h-[34px] appearance-none rounded-full ps-3.5 pe-8 text-[13px] font-bold ${stage === "rejected" ? "bg-badSoft text-bad" : "bg-accSoft text-accText"}`}
      >
        {stages.map((name) => (
          <option key={name} value={name}>
            {t(`applications.stage.${name}`)}
          </option>
        ))}
      </select>
      <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center">
        <Icon name="down" size={14} />
      </span>
    </span>
  );
}

function Header({ shell: { t, settings }, store, opened, application }: Omit<FoundProps, "draft">) {
  const { card, url, location, history } = application;
  const logged = history.find(({ kind, made_by }) => kind === "logged" && made_by === "user");
  const date = logged && new Intl.DateTimeFormat(settings.language, { dateStyle: "medium" }).format(logged.at);
  const facts = [card.company, location, date && t("applications.detail.logged_on", { date })];
  return (
    <>
      <Avatar company={card.company} size="detail" />
      <div className="min-w-0 flex-1">
        <h2 dir="auto" className="text-[19px] font-extrabold tracking-[-0.01em] wrap-anywhere">
          {card.title}
        </h2>
        <p className="mt-0.5 text-[12.5px] text-ink3">{facts.filter(Boolean).join(" · ")}</p>
      </div>
      <StagePicker t={t} stage={opened.moving ?? card.stage} move={(stage) => store.move(card.id, stage)} />
      {url !== null && (
        <button type="button" onClick={() => store.openPosting(card.id, url)} className="flex min-h-[34px] shrink-0 items-center gap-1.5 rounded-[9px] bg-fill px-3 text-[13px] font-semibold">
          {t("applications.detail.open_posting")}
          <Icon name="external" size={13} />
        </button>
      )}
    </>
  );
}

function Notes({ shell: { t, settings }, store, draft, application }: Omit<FoundProps, "opened">) {
  const { card, notes, history } = application;
  const written = history.find(({ kind }) => kind === "notes");
  const text = draft?.text ?? notes;
  const saved = draft === undefined && written && new Intl.DateTimeFormat(settings.language, { timeStyle: "short" }).format(written.at);
  return (
    <>
      <div className="flex items-center gap-2">
        <h3 id="notes" className="text-[11.5px] font-bold tracking-[.08em] text-ink3 uppercase">
          {t("applications.detail.notes")}
        </h3>
        <p role="status" className="text-[11.5px] font-semibold text-goodInk">
          {saved && t("applications.detail.saved", { time: saved })}
        </p>
      </div>
      {draft?.error !== undefined && (
        <Failure
          t={t}
          title={t("unsaved.title", { value: t("applications.detail.notes") })}
          error={draft.error}
          again={t("unsaved.retry")}
          retry={() => store.write(card.id, draft.text)}
        />
      )}
      <textarea
        dir={text === "" ? undefined : "auto"}
        aria-labelledby="notes"
        placeholder={t("applications.form.notes_hint")}
        value={text}
        onChange={({ target }) => store.write(card.id, target.value)}
        className="min-h-[180px] flex-1 resize-none rounded-xl bg-bg px-[13px] py-[11px] text-[13px] leading-[1.55] placeholder:text-ink3"
      />
    </>
  );
}

function HistoryRow({ shell: { t, settings }, event }: { shell: Ready; event: ApplicationEvent }) {
  const { kind, from_stage, to_stage, made_by, at } = event;
  const { name, look } = makers[made_by];
  const title = kind === "stage_change" ? t("applications.history.stage_change", { stage: t(`applications.stage.${to_stage ?? "queued"}`) }) : t(`applications.history.${kind}`);
  const isFree = name === "user" && kind !== "started" && kind !== "resume_written";
  return (
    <li className="flex gap-2.5 border-t border-line py-[9px]">
      <span className={`mt-[5px] size-[9px] shrink-0 rounded-full ${to_stage === null ? "bg-ringStrong" : "bg-acc"}`} />
      <div className="min-w-0 flex-1">
        <p className="text-[13px] leading-[1.4] font-semibold">{title}</p>
        {from_stage && <p className="mt-0.5 text-[12px] text-ink3">{t("applications.history.from", { stage: t(`applications.stage.${from_stage}`) })}</p>}
        <div className="mt-[5px] flex items-center gap-[7px] text-[11.5px]">
          <span className={`rounded-full px-[7px] py-0.5 text-[11px] font-bold ${look}`}>{t(`applications.by.${name}`)}</span>
          <span className="text-ink3">{new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeStyle: "short" }).format(at)}</span>
          {isFree && <span className="ms-auto font-semibold text-ink3">{t("applications.history.free")}</span>}
        </div>
      </div>
    </li>
  );
}

function History({ shell, application: { card, history } }: { shell: Ready; application: Application }) {
  const { t, settings } = shell;
  return (
    <section aria-labelledby="history" className="flex min-h-0 w-[372px] shrink-0 flex-col border-s border-line bg-bg">
      <div className="flex items-center gap-2 px-4 pt-3.5 pb-2.5">
        <h3 id="history" className="text-[14px] font-extrabold">
          {t("applications.history.title")}
        </h3>
        <span className="text-[12px] text-ink3">{new Intl.NumberFormat(settings.language).format(history.length)}</span>
        <span className="ms-auto text-[11.5px] font-semibold text-ink2">{t("applications.history.newest")}</span>
      </div>
      <ol tabIndex={0} aria-labelledby="history" className="min-h-0 flex-1 overflow-y-auto px-4 pb-2.5 outline-offset-[-2px]">
        {history.map((event, newer) => (
          <HistoryRow key={history.length - newer} shell={shell} event={event} />
        ))}
      </ol>
      {card.origin === "manual" && <p className="border-t border-line px-4 pt-2.5 pb-3.5 text-[12px] leading-normal text-ink2">{t("applications.detail.no_cost")}</p>}
    </section>
  );
}

export function Detail({ shell, store, applicant, opened, draft }: Props & { applicant: ApplicantStore }) {
  const { t } = shell;
  const { detail, unsaved } = opened;
  const card = detail.phase === "found" ? detail.application.card : undefined;
  return (
    <Dialog name={t("applications.detail.name")} panel="h-full w-full max-w-[1200px] rounded-[18px]" close={store.close}>
      <div className="flex items-center gap-3 border-b border-line py-4 ps-5 pe-3.5">
        {detail.phase === "found" ? <Header shell={shell} store={store} opened={opened} application={detail.application} /> : <span className="h-10 flex-1" />}
        <CloseButton words={t("applications.detail.close")} close={store.close} />
      </div>
      <div aria-busy={detail.phase === "loading"} className="flex min-h-0 flex-1">
        <div className="flex min-w-0 flex-1 flex-col gap-2.5 overflow-y-auto p-5">
          {unsaved && (
            <Failure
              t={t}
              title={unsaved.what === "posting" ? t("applications.detail.posting_unopened") : t("unsaved.title", { value: t("applications.detail.stage") })}
              error={unsaved.error}
              again={t(unsaved.what === "posting" ? "failed.retry" : "unsaved.retry")}
              retry={unsaved.retry}
            />
          )}
          {detail.phase === "unopened" && (
            <Failure t={t} title={t("applications.detail.unopened")} error={detail.error} again={t("failed.retry")} retry={() => store.open(opened.id)} />
          )}
          {card?.origin === "discovered" && <ResumeRow shell={shell} card={card} open={() => store.tailored.open(card)} />}
          {card?.origin === "discovered" && <Sending shell={shell} store={store.sending} applicant={applicant} />}
          {detail.phase === "found" && <Notes shell={shell} store={store} draft={draft} application={detail.application} />}
        </div>
        {detail.phase === "found" && <History shell={shell} application={detail.application} />}
      </div>
    </Dialog>
  );
}
