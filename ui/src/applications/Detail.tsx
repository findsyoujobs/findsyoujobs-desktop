import type { Application, ApplicationCard, ApplicationEvent, ApplicationStage, MailSignal, RequestedBy } from "../api/types";
import { Dialog } from "../Dialog";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Icon, type IconName } from "../icons";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import { Avatar } from "../Avatar";
import { CloseButton } from "./CloseButton";
import type { Go } from "./CodeCard";
import { dueDay, shortDay } from "./dates";
import { type Standing, standing } from "./needs";
import { moveOn, Sending } from "./Sending";
import { ResumeRow } from "./Tailored";
import { type ApplicationsStore, type Draft, type Opened, stages } from "./tracker";

type Props = { shell: Ready; store: ApplicationsStore; opened: Opened; draft: Draft | undefined };
type FoundProps = Props & { application: Application };

type Maker = { name: "user" | "agent" | "app" | "mail"; look: string };
const byMail: Maker = { name: "mail", look: "bg-accSoft text-accText" };
const makers: Readonly<Record<RequestedBy, Maker>> = {
  user: { name: "user", look: "bg-fill text-ink2" },
  agent: { name: "agent", look: "bg-accSoft text-accText" },
  schedule: { name: "app", look: "bg-goodSoft text-goodInk" },
  app: { name: "app", look: "bg-goodSoft text-goodInk" },
};

/** `stands` takes the place of the name of `stage`, where that says too little. */
function StagePicker({ t, stage, stands, move }: { t: Translate; stage: ApplicationStage; stands: string | undefined; move: (stage: ApplicationStage) => void }) {
  return (
    <span className="relative shrink-0">
      <select
        aria-label={t("applications.detail.stage")}
        value={stage}
        onChange={({ target }) => {
          const next = stages[target.selectedIndex];
          if (next) move(next);
        }}
        className={`h-[34px] appearance-none rounded-full ps-3.5 pe-8 text-12.5 font-bold ${stage === "rejected" ? "bg-badSoft text-bad" : "bg-accSoft text-accText"}`}
      >
        {stages.map((name) => (
          <option key={name} value={name}>
            {name === stage && stands !== undefined ? stands : t(`applications.stage.${name}`)}
          </option>
        ))}
      </select>
      <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center">
        <Icon name="down" size={14} />
      </span>
    </span>
  );
}

const awayIcons = { remove: "trash", archive: "inbox", restore: "undo" } as const;

/** The way off the board: an application that nothing was sent for goes, and one that went out is only put away. */
function AwayButton({ t, card, put }: { t: Translate; card: ApplicationCard; put: ApplicationsStore["put"] }) {
  const away = card.is_sent ? "archive" : "remove";
  const act = card.is_archived ? "restore" : away;
  return (
    <button type="button" title={t(`applications.put.${act}_tip`)} onClick={() => put(act, card)} className="flex min-h-[34px] shrink-0 items-center gap-1.5 rounded-[9px] bg-fill px-3 text-13 font-semibold">
      <Icon name={awayIcons[act]} size={14} />
      {t(`applications.put.${act}`)}
    </button>
  );
}

function Header({ shell: { t, settings }, store, opened, application }: Omit<FoundProps, "draft">) {
  const { card, url, location, history } = application;
  const logged = history.find(({ kind, made_by }) => kind === "logged" && made_by === "user");
  const date = logged && new Intl.DateTimeFormat(settings.language, { dateStyle: "medium" }).format(logged.at);
  const pressed = card.pressed_at === null || opened.moving !== undefined ? undefined : t("applications.next.pressed", { date: shortDay(settings.language, card.pressed_at) });
  const facts = [card.company, location, date && t("applications.detail.logged_on", { date })];
  return (
    <>
      <Avatar company={card.company} size="detail" />
      <div className="min-w-0 flex-1">
        <h2 dir="auto" className="text-19 font-extrabold tracking-panel wrap-anywhere">
          {card.title}
        </h2>
        <p className="mt-0.5 text-12.5 text-ink3">{facts.filter(Boolean).join(" · ")}</p>
      </div>
      <StagePicker t={t} stage={opened.moving ?? card.stage} stands={pressed} move={(stage) => store.move(card.id, stage)} />
      {url !== null && (
        <button type="button" onClick={() => store.openLink(card.id, url, "posting")} className="flex min-h-[34px] shrink-0 items-center gap-1.5 rounded-[9px] bg-fill px-3 text-13 font-semibold">
          {t("applications.detail.open_posting")}
          <Icon name="external" size={13} />
        </button>
      )}
      <AwayButton t={t} card={card} put={store.put} />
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
        <h3 id="notes" className="text-11.5 font-bold tracking-label text-ink3 uppercase">
          {t("applications.detail.notes")}
        </h3>
        <p role="status" className="text-11.5 font-semibold text-goodInk">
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
        className="min-h-[180px] flex-1 resize-none rounded-xl bg-bg px-[13px] py-[11px] text-13 leading-1.55 text-ink2 placeholder:text-ink3"
      />
    </>
  );
}

function MailRow({ shell: { t, settings }, mail, open }: { shell: Ready; mail: MailSignal; open: (link: string) => void }) {
  const { kind, sender, sender_name, subject, received_at, code, link, due_on, moved_to, beside, sorted_by, gave_up_by } = mail;
  const facts = [
    t(`applications.mail.kind.${kind}`),
    new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeStyle: "short" }).format(received_at),
    due_on && t("applications.mail.due", { date: dueDay(settings.language, due_on) }),
    sender_name || sender,
  ];
  return (
    <li className="flex flex-col gap-1 border-t border-line px-3.5 py-2.5 text-12.5 leading-1.45 text-ink3 first:border-t-0">
      <p className="text-13.5 font-semibold wrap-anywhere text-ink">
        <bdi>{subject}</bdi>
      </p>
      <p className="wrap-anywhere">{facts.filter(Boolean).join(" · ")}</p>
      {moved_to !== null && <p className="font-semibold text-ink2">{t("applications.history.stage_change", { stage: t(`applications.stage.${moved_to}`) })}</p>}
      {sorted_by === "model" && <p>{t("applications.mail.by_model")}</p>}
      {gave_up_by !== null && <p className="text-warnInk">{joined(t(`error.${gave_up_by}`), t("applications.mail.gave_up"))}</p>}
      {beside.length > 1 && <p className="text-warnInk">{t("applications.mail.many")}</p>}
      {code !== null && (
        <p className="flex items-baseline gap-2 text-ink2">
          {t("applications.mail.code")}
          <span dir="ltr" className="font-mono text-14 font-bold text-ink select-text">
            {code}
          </span>
        </p>
      )}
      {link !== null && (
        <button type="button" onClick={() => open(link)} className="flex min-h-[30px] items-center gap-1.5 self-start rounded-[9px] bg-fill px-3 text-12.5 font-semibold text-ink">
          {t("applications.mail.open_link")}
          <Icon name="external" size={13} />
        </button>
      )}
    </li>
  );
}

function Mails({ shell, store, application: { card, mails } }: { shell: Ready; store: ApplicationsStore; application: Application }) {
  if (mails.length === 0) return null;
  return (
    <section aria-labelledby="mails" className="flex shrink-0 flex-col gap-2">
      <h3 id="mails" className="text-11.5 font-bold tracking-label text-ink3 uppercase">
        {shell.t("applications.mail.title")}
      </h3>
      <ul aria-labelledby="mails" className="rounded-xl bg-bg">
        {mails.map((mail) => (
          <MailRow key={mail.id} shell={shell} mail={mail} open={(link) => store.openLink(card.id, link, "link")} />
        ))}
      </ul>
    </section>
  );
}

const nowLooks = {
  going: { look: "bg-accSoft text-accText", icon: "refresh" },
  needs_user: { look: "bg-warnSoft text-warnInk", icon: "alert" },
  stopped: { look: "bg-fill text-ink2", icon: "stop" },
} as const satisfies Record<Standing["is"], { look: string; icon: IconName }>;

/** What the application needs now, above everything that happened to it. */
function NowRow({ now: { is, says, act }, go }: { now: Standing; go: () => void }) {
  const { look, icon } = nowLooks[is];
  return (
    <li className={`mb-1 flex items-center gap-2.5 rounded-xl px-3 py-[9px] ${look}`}>
      <Icon name={icon} size={15} />
      <p className="min-w-0 flex-1 text-13 leading-1.4 font-semibold">{says}</p>
      {act !== undefined && (
        <button type="button" onClick={go} className="min-h-[30px] rounded-[9px] bg-panel px-3 text-12.5 font-bold text-ink shadow-flat">
          {act}
        </button>
      )}
    </li>
  );
}

function HistoryRow({ shell: { t, settings }, company, event }: { shell: Ready; company: string; event: ApplicationEvent }) {
  const { kind, from_stage, to_stage, made_by, at, mail, form, reply, answer } = event;
  const { name, look } = mail ? byMail : makers[made_by];
  const reason = form?.code;
  let title: string;
  if (form !== null) title = t(`sending.status.${form.status}`);
  else if (kind === "stage_change") title = t("applications.history.stage_change", { stage: t(`applications.stage.${to_stage ?? "queued"}`) });
  else if (reply !== null) title = t(`applications.history.replied.${reply.answer}`, { name: reply.name });
  else if (answer !== null) title = t("applications.history.answered", { ...answer });
  else if (kind !== "form_tried" && kind !== "person_replied" && kind !== "referral_answered") title = t(`applications.history.${kind}`);
  else throw new Error(`the core sent a ${kind} that does not say what happened`);
  const isFree = name === "user" && kind !== "started" && kind !== "resume_written";
  return (
    <li className="flex gap-2.5 border-t border-line py-[9px]">
      <span className={`mt-[5px] size-[9px] shrink-0 rounded-full ${to_stage === null ? "bg-ringStrong" : "bg-acc"}`} />
      <div className="min-w-0 flex-1">
        <p className="text-13 leading-1.4 font-semibold">{title}</p>
        {from_stage && <p className="mt-0.5 text-12 leading-1.45 text-ink3">{t("applications.history.from", { stage: t(`applications.stage.${from_stage}`) })}</p>}
        {reason && reason !== "cancelled" && reason !== "submit_unconfirmed" && <p className="mt-0.5 text-12 leading-1.45 text-ink3">{t(`error.${reason}`)}</p>}
        {form && form.evidence !== "" && (
          <p dir="auto" className="mt-0.5 text-12 leading-1.45 wrap-anywhere text-ink3">
            {form.evidence}
          </p>
        )}
        {reply && (
          <p dir="auto" className="mt-0.5 text-12 leading-1.45 wrap-anywhere text-ink3">
            {t("referrals.past.replied", { quote: reply.quote })}
          </p>
        )}
        {answer && <p className="mt-0.5 text-12 leading-1.45 text-ink3">{t("applications.history.answered_line", { company })}</p>}
        {mail && (
          <p className="mt-0.5 text-12 leading-1.45 wrap-anywhere text-ink3">
            {t("applications.mail.caused", { sender: mail.sender_name || mail.sender, date: shortDay(settings.language, mail.received_at), subject: mail.subject })}
          </p>
        )}
        <div className="mt-[5px] flex items-center gap-[7px] text-11.5">
          <span className={`rounded-full px-[7px] py-0.5 text-11 font-bold ${look}`}>{t(`applications.by.${name}`)}</span>
          <span className="text-ink3">{new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeStyle: "short" }).format(at)}</span>
          {isFree && <span className="ms-auto font-semibold text-ink3">{t("applications.history.free")}</span>}
        </div>
      </div>
    </li>
  );
}

function History({ shell, store, application: { card, url, history } }: { shell: Ready; store: ApplicationsStore; application: Application }) {
  const { t, settings } = shell;
  const now = standing(shell, card);
  return (
    <section aria-labelledby="history" className="flex min-h-0 w-[372px] shrink-0 flex-col border-s border-line bg-bg">
      <div className="flex items-center gap-2 px-4 pt-3.5 pb-2.5">
        <h3 id="history" className="text-14 font-extrabold">
          {t("applications.history.title")}
        </h3>
        <span className="text-12 text-ink3">{new Intl.NumberFormat(settings.language).format(history.length)}</span>
        <span className="ms-auto text-11.5 font-semibold text-ink2">{t("applications.history.newest")}</span>
      </div>
      <ol tabIndex={0} aria-labelledby="history" className="scroll-pane min-h-0 flex-1 ps-4 pe-1.5 pb-2.5 outline-offset-[-2px]">
        {now && <NowRow now={now} go={() => (now.of === "resume" ? store.tailored.open(card, false) : moveOn(store, card, url))} />}
        {history.map((event, newer) => (
          <HistoryRow key={history.length - newer} shell={shell} company={card.company} event={event} />
        ))}
      </ol>
      {card.origin === "manual" && <p className="border-t border-line px-4 pt-2.5 pb-3.5 text-12 leading-1.5 text-ink2">{t("applications.detail.no_cost")}</p>}
    </section>
  );
}

export function Detail({ shell, store, models, go, opened, draft }: Props & { models: ModelsStore; go: Go }) {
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
        <div className="scroll-pane flex min-w-0 flex-1 flex-col gap-2.5 py-5 ps-5 pe-2.5">
          {unsaved && (
            <Failure
              t={t}
              title={{ posting: t("applications.detail.posting_unopened"), form: t("applications.mail.link_unopened"), link: t("applications.mail.link_unopened"), stage: t("unsaved.title", { value: t("applications.detail.stage") }) }[unsaved.what]}
              error={unsaved.error}
              again={t(unsaved.what === "stage" ? "unsaved.retry" : "failed.retry")}
              retry={unsaved.retry}
            />
          )}
          {detail.phase === "unopened" && (
            <Failure t={t} title={t("applications.detail.unopened")} error={detail.error} again={t("failed.retry")} retry={() => store.open(opened.id)} />
          )}
          {card?.origin === "discovered" && <ResumeRow shell={shell} card={card} open={(again) => store.tailored.open(card, again)} />}
          {card?.origin === "discovered" && <Sending shell={shell} store={store.sending} models={models} go={go} card={card} url={detail.phase === "found" ? detail.application.url : null} again={() => store.tailored.open(card, true)} board={store} />}
          {detail.phase === "found" && <Mails shell={shell} store={store} application={detail.application} />}
          {detail.phase === "found" && <Notes shell={shell} store={store} draft={draft} application={detail.application} />}
        </div>
        {detail.phase === "found" && <History shell={shell} store={store} application={detail.application} />}
      </div>
    </Dialog>
  );
}
