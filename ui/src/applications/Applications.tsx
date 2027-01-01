import { type ReactNode, useState, useSyncExternalStore } from "react";
import type { ApplicationCard, ApplicationStage, MailStatus } from "../api/types";
import { Casey } from "../Casey";
import { badgeTone } from "../discover/Score";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { Avatar } from "../Avatar";
import { CloseButton } from "./CloseButton";
import type { Go } from "./CodeCard";
import { Detail } from "./Detail";
import { dueDay, shortDay } from "./dates";
import { LogForm } from "./LogForm";
import { isUnconfirmed, needsUser, type Standing, standing, whyNoMail } from "./needs";
import { ToMailbox } from "./Sending";
import { TailoredDialog } from "./Tailored";
import { type ApplicationsStore, inProgress, type Moved, stages } from "./tracker";

type Props = { shell: Ready; store: ApplicationsStore };

/** What comes next for an application, or where it stands. */
function NextStep({ shell: { t, settings }, card: { stage, stage_since, pressed_at, news }, now }: { shell: Ready; card: ApplicationCard; now: Standing | undefined }) {
  const { language } = settings;
  const next = now?.act ?? (now?.of === "form" && now.is !== "stopped" ? now.says : undefined);
  if (next !== undefined) return <span className={`font-bold ${now?.is === "stopped" ? "text-ink2" : "text-warnInk"}`}>{next}</span>;
  const stands = t(`applications.stage.${stage}`);
  if (stage === "interviewing" && news?.kind === "assessment") {
    return (
      <span className="truncate font-bold text-warnInk">
        {news.due_on === null ? t("applications.next.test_open") : t("applications.next.test", { date: dueDay(language, news.due_on) })}
      </span>
    );
  }
  if (stage === "interviewing" && news?.kind === "interview") {
    return <span className="truncate font-bold text-goodInk">{t("applications.next.replied", { date: shortDay(language, news.received_at) })}</span>;
  }
  if (pressed_at !== null) return <span className="truncate font-bold text-ink2">{t("applications.next.pressed", { date: shortDay(language, pressed_at) })}</span>;
  const since = stage === "rejected" && news?.kind === "rejection" ? news.received_at : stage_since;
  return (
    <span className={`truncate font-bold ${stage === "rejected" ? "text-mute" : "text-goodInk"}`}>
      {stage === "applied" ? stands : `${stands} · ${shortDay(language, since)}`}
    </span>
  );
}

function Card({ shell, card, open }: { shell: Ready; card: ApplicationCard; open: () => void }) {
  const { t, settings } = shell;
  const { title, company, origin, applied_at, resume, score, has_new_mail, is_archived } = card;
  const now = standing(shell, card);
  const isStopped = now?.of === "form" && now.is !== "going";
  return (
    <button type="button" onClick={open} className="flex shrink-0 flex-col gap-[9px] rounded-[14px] bg-panel p-3 text-start shadow-cardSh">
      <span className="flex w-full items-start gap-[9px]">
        <Avatar company={company} size="card" />
        <span className="min-w-0 flex-1">
          <strong dir="auto" className="block text-13.5 leading-1.3 font-semibold wrap-anywhere">
            {title}
          </strong>
          <span dir="auto" className="block truncate text-12 text-ink3">
            {company}
          </span>
        </span>
        {score !== null && (
          <span title={t("applications.score")} className={`grid h-6 min-w-[34px] shrink-0 place-items-center rounded-lg px-1.5 text-13 font-extrabold ${badgeTone(score)}`}>
            {new Intl.NumberFormat(settings.language).format(score)}
          </span>
        )}
        {score === null && origin === "manual" && (
          <span title={t("applications.unscored")} className="grid h-6 min-w-[34px] shrink-0 place-items-center rounded-lg bg-fill text-ink3">
            <Icon name="minus" size={12} />
          </span>
        )}
      </span>
      {origin === "manual" && (
        <span className="inline-flex min-h-[22px] items-center self-start rounded-full bg-fill px-[9px] text-11.5 font-bold text-ink2">{t("applications.logged_badge")}</span>
      )}
      {is_archived && (
        <span className="inline-flex min-h-[22px] items-center gap-1.5 self-start rounded-full bg-fill px-[9px] text-11.5 font-bold text-ink2">
          <Icon name="inbox" size={12} />
          {t("applications.archived_badge")}
        </span>
      )}
      {isStopped && (
        <span className={`inline-flex min-h-[22px] items-center gap-1.5 self-start rounded-full px-[9px] text-11.5 font-bold ${now.is === "stopped" ? "bg-fill text-ink2" : "bg-warnSoft text-warnInk"}`}>
          <Icon name={now.is === "stopped" ? "stop" : "alert"} size={12} />
          {now.says}
        </span>
      )}
      {resume !== null && !(resume === "ready" && now?.of === "form") && (
        <span className={`inline-flex min-h-[22px] items-center gap-1.5 self-start rounded-full px-[9px] text-11.5 font-bold ${{ writing: "bg-accSoft text-accText", ready: "bg-goodSoft text-goodInk", out_of_date: "bg-warnSoft text-warnInk", not_written: "bg-warnSoft text-warnInk" }[resume]}`}>
          <Icon name="doc" size={12} />
          {t(`tailored.badge.${resume}`)}
        </span>
      )}
      {has_new_mail && (
        <span className="inline-flex min-h-[22px] items-center gap-1.5 self-start rounded-full bg-accSoft px-[9px] text-11.5 font-bold text-accText">
          <Icon name="mail" size={12} />
          {t("applications.mail.new")}
        </span>
      )}
      <span className="flex w-full flex-wrap items-center gap-x-2 gap-y-0.5 text-12">
        <NextStep shell={shell} card={card} now={now} />
        {applied_at !== null && (
          <span className="ms-auto shrink-0 font-medium text-mute">{t("applications.sent", { date: shortDay(settings.language, applied_at) })}</span>
        )}
      </span>
    </button>
  );
}

function Column({ shell, stage, cards: unsorted, searching, open }: { shell: Ready; stage: ApplicationStage; cards: readonly ApplicationCard[]; searching: boolean; open: (id: string) => void }) {
  const { t, settings } = shell;
  const waits = (card: ApplicationCard) => Number(standing(shell, card)?.is === "needs_user");
  const cards = [...unsorted].sort((one, other) => waits(other) - waits(one));
  return (
    <section aria-label={t(`applications.stage.${stage}`)} className="flex min-h-0 max-w-[236px] min-w-[168px] flex-[1_0_168px] flex-col">
      <div className="flex items-center gap-[7px] px-1 pb-[5px]">
        <h2 className="text-14 font-bold">{t(`applications.stage.${stage}`)}</h2>
        <span className="text-12 font-semibold text-ink3">{new Intl.NumberFormat(settings.language).format(cards.length)}</span>
      </div>
      <div className={`scroll-pane -ms-1 -me-3.5 flex min-h-0 flex-1 flex-col gap-2.5 p-1 ${cards.length === 0 ? "" : "pb-casey"}`}>
        {cards.map((card) => (
          <Card key={card.id} shell={shell} card={card} open={() => open(card.id)} />
        ))}
        {cards.length === 0 && (
          <div className="flex min-h-[132px] flex-1 flex-col items-center justify-center gap-2 rounded-[14px] border border-dashed border-ring p-3.5 text-center">
            {stage === "offer" && !searching && <Casey width={64} />}
            <p className="text-12.5 leading-1.45 text-ink3">{t(searching ? "applications.no_match" : `applications.nothing.${stage}`)}</p>
          </div>
        )}
      </div>
    </section>
  );
}

function Switch({ words, on, change }: { words: string; on: boolean; change: (on: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      onClick={() => change(!on)}
      className="flex min-h-9 items-center gap-[9px] rounded-[10px] bg-panel px-3 text-13 font-semibold shadow-flat"
    >
      {words}
      <span className={`flex h-[19px] w-8 items-center rounded-full p-0.5 ${on ? "justify-end bg-acc" : "justify-start bg-ringStrong"}`}>
        <span className="size-[15px] rounded-full bg-white" />
      </span>
    </button>
  );
}

function Board({ shell, store, cards }: Props & { cards: readonly ApplicationCard[] }) {
  const { t, settings } = shell;
  const [search, setSearch] = useState("");
  const { hideRejected, showArchived } = useSyncExternalStore(store.subscribe, store.read);
  const hasArchived = cards.some(({ is_archived }) => is_archived);
  const words = search.trim().toLocaleLowerCase(settings.language);
  const found = cards.filter(({ title, company, is_archived }) => (showArchived || !is_archived) && [title, company].some((text) => text.toLocaleLowerCase(settings.language).includes(words)));
  const rejected = found.filter(({ stage }) => stage === "rejected").length;
  const shown = stages.filter((stage) => stage !== "rejected" || !hideRejected);
  return (
    <>
      <div className="flex flex-wrap items-center gap-2 pt-3 pe-[18px]">
        <label className="flex h-9 w-60 items-center gap-2 rounded-[10px] bg-fill px-3 text-ink3 outline-offset-2 outline-acc has-focus-visible:outline-2">
          <Icon name="search" size={15} />
          <input
            type="search"
            aria-label={t("applications.search_name")}
            placeholder={t("applications.search")}
            value={search}
            onChange={({ target }) => setSearch(target.value)}
            className="min-w-0 flex-1 text-13.5 text-ink outline-none"
          />
        </label>
        <Switch words={t("applications.hide_rejected")} on={hideRejected} change={store.hideRejected} />
        {hasArchived && <Switch words={t("applications.show_archived")} on={showArchived} change={store.showArchived} />}
        {hideRejected && rejected > 0 && (
          <p role="status" className="text-12.5 font-semibold text-ink2">
            {t("applications.rejected_hidden", { number: new Intl.NumberFormat(settings.language).format(rejected) })}
          </p>
        )}
      </div>
      <div className="mt-3 flex min-h-0 flex-1 gap-3.5 overflow-x-auto pe-[18px] pb-3.5">
        {shown.map((stage) => (
          <Column key={stage} shell={shell} stage={stage} cards={found.filter((card) => card.stage === stage)} searching={words !== ""} open={store.open} />
        ))}
      </div>
    </>
  );
}

/** What became of the card the user took off the board, with the way back. */
function MovedLine({ shell: { t }, store, moved: { card, act, error } }: Props & { moved: Moved }) {
  if (error !== undefined) {
    return <Failure t={t} title={t(`applications.failed.${act}`)} error={error} again={t("failed.retry")} retry={() => store.put(act, card)} />;
  }
  if (act === "restore") return null;
  return (
    <div role="status" className="flex flex-wrap items-center gap-3 rounded-xl bg-fill py-1.5 ps-4 pe-1.5">
      <Icon name={act === "remove" ? "trash" : "inbox"} size={17} />
      <p className="min-w-0 flex-[1_1_240px] text-13.5 leading-1.45">
        <strong className="font-bold">{t(`applications.moved.${act}`)}</strong> {t(`applications.moved.${act}_line`, { title: card.title, company: card.company })}
      </p>
      <button type="button" onClick={() => store.put("restore", card)} className="min-h-[34px] shrink-0 rounded-[9px] bg-panel px-3 text-13 font-semibold shadow-flat">
        {t("applications.undo")}
      </button>
      <CloseButton words={t("applications.detail.close")} close={store.forget} />
    </div>
  );
}

/** Says once for all unconfirmed applications that the app can't read the mailbox that holds their receipts. */
function NoMail({ shell: { t, settings }, cards, mail, go }: { shell: Ready; cards: readonly ApplicationCard[]; mail: MailStatus; go: Go }) {
  const number = count(settings.language, cards.filter(isUnconfirmed).length);
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-xl bg-warnSoft py-1.5 ps-4 pe-1.5 text-warnInk">
      <Icon name="alert" size={17} />
      <p className="min-w-0 flex-[1_1_240px] text-13.5 leading-1.45 font-semibold">{t("applications.no_mail", { number })}</p>
      <ToMailbox t={t} mail={mail} go={go} />
    </div>
  );
}

function AddButton({ words, add }: { words: string; add: () => void }) {
  return (
    <button type="button" onClick={add} className="flex min-h-[38px] shrink-0 items-center gap-[7px] rounded-[10px] bg-acc px-3.5 text-13.5 font-bold text-white">
      <Icon name="plus" size={16} />
      {words}
    </button>
  );
}

function Screen({ title, line, add, busy, children }: { title: string; line?: string; add?: ReactNode; busy?: boolean; children: ReactNode }) {
  return (
    <main aria-busy={busy} className="flex min-h-0 min-w-0 flex-col ps-[18px] pt-5">
      <div className="flex min-h-[38px] items-center gap-2.5 pe-[18px]">
        <h1 className="text-26 font-extrabold tracking-title">{title}</h1>
        <p className="flex-1 text-13 font-medium text-ink3">{line}</p>
        {add}
      </div>
      {children}
    </main>
  );
}

export function Applications({ shell, store, models, go }: Props & { models: ModelsStore; go: Go }) {
  const { t, settings } = shell;
  const { list, mail, opened, logging, drafts, moved } = useSyncExternalStore(store.subscribe, store.read);
  const { reading } = useSyncExternalStore(store.tailored.subscribe, store.tailored.read);
  const title = t("nav.applications");
  const addButton = <AddButton words={t("applications.add")} add={store.startLogging} />;

  if (list.phase === "loading") {
    return (
      <Screen title={title} busy>
        <div className="flex gap-3.5 pt-[60px]">
          {stages.slice(0, 4).map((stage) => (
            <div key={stage} className="h-[118px] max-w-[236px] min-w-[168px] flex-1 rounded-[14px] bg-fill" />
          ))}
        </div>
      </Screen>
    );
  }
  if (list.phase === "unopened") {
    return (
      <Screen title={title}>
        <div className="max-w-[560px] pt-4 pe-[18px]">
          <Failure t={t} title={t("applications.unopened")} error={list.error} again={t("failed.retry")} retry={store.load} />
        </div>
      </Screen>
    );
  }
  const { cards } = list;
  const empty = cards.length === 0;
  const number = (many: number) => new Intl.NumberFormat(settings.language).format(many);
  const needs = needsUser(shell, cards, mail);
  const going = t("applications.in_progress", { number: number(inProgress(cards)) });
  const some = needs === 0 ? going : `${going} · ${t("applications.needs.count", { number: number(needs) })}`;
  return (
    <Screen title={title} line={empty ? t("applications.none") : some} add={empty ? undefined : addButton}>
      {moved && (
        <div className="pt-3 pe-[18px]">
          <MovedLine shell={shell} store={store} moved={moved} />
        </div>
      )}
      {mail && whyNoMail(mail) && (
        <div className="pt-3 pe-[18px]">
          <NoMail shell={shell} cards={cards} mail={mail} go={go} />
        </div>
      )}
      {empty ? (
        <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 pe-[18px] pb-6">
          <Casey width={104} />
          <p className="text-17 font-extrabold">{t("applications.empty")}</p>
          {addButton}
        </div>
      ) : (
        <Board shell={shell} store={store} cards={cards} />
      )}
      {opened && <Detail shell={shell} store={store} models={models} go={go} opened={opened} draft={drafts.get(opened.id)} />}
      {reading && <TailoredDialog key={reading.card.id} shell={shell} store={store.tailored} models={models} reading={reading} />}
      {logging && <LogForm shell={shell} store={store} logging={logging} />}
    </Screen>
  );
}
