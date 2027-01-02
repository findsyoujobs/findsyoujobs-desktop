import { type ReactNode, useState, useSyncExternalStore } from "react";
import type { Referrals as Listed } from "../api/types";
import type { ApplicationsStore } from "../applications/tracker";
import { Casey } from "../Casey";
import { TitledDialog } from "../Dialog";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { Segments } from "../Segments";
import type { Ready } from "../shell";
import { AccountStrip, NoNotes } from "./Account";
import { AskDialog } from "./AskDialog";
import { Asks } from "./Asks";
import { Off } from "./Off";
import { People } from "./People";
import type { ReferralsStore } from "./store";
import { isHeld, type Row, rowsOf, type Shown, shownJobs, summary, type Turn } from "./words";

type Props = { shell: Ready; store: ReferralsStore; applications: ApplicationsStore; discover: () => void; settings: () => void };
type Opened = { application: string; contact: string };

const turns: readonly Turn[] = ["on_you", "on_them", "finished"];

const waiting = [
  { title: "w-[210px]", line: "w-[150px]", rows: ["w-[140px]", "w-[120px]", "w-[160px]"] },
  { title: "w-[170px]", line: "w-[130px]", rows: ["w-[130px]", "w-[150px]"] },
];

function Loading() {
  return waiting.map(({ title, line, rows }) => (
    <div key={title} className="flex flex-col gap-[9px]">
      <div className="flex items-center gap-2.5">
        <span className="size-[30px] rounded-[9px] bg-fill" />
        <div className="flex flex-col gap-1.5">
          <span className={`h-[11px] rounded-[5px] bg-fill ${title}`} />
          <span className={`h-[9px] rounded-[5px] bg-fill ${line}`} />
        </div>
      </div>
      <div className="overflow-hidden rounded-xl bg-panel shadow-cardSh">
        <div className="h-[34px] bg-fill" />
        {rows.map((name) => (
          <div key={name} className="flex items-center gap-3.5 border-t border-line px-3 py-3.5">
            <span className={`h-2.5 rounded-[5px] bg-fill ${name}`} />
            <span className="h-2.5 w-[60px] rounded-[5px] bg-fill" />
            <span className="h-2.5 w-12 rounded-[5px] bg-fill" />
            <span className="ms-auto h-2.5 w-[120px] rounded-[5px] bg-fill" />
          </div>
        ))}
      </div>
    </div>
  ));
}

function Pick({ words, value, pick, children }: { words: string; value: string; pick: (value: string) => void; children: ReactNode }) {
  return (
    <label className="relative flex h-9 items-center gap-1.5 rounded-[10px] bg-panel ps-2.5 text-13 text-ink3 shadow-flat">
      {words}
      <select value={value} onChange={({ target }) => pick(target.value)} className="h-full max-w-[180px] appearance-none truncate pe-8 font-semibold text-ink">
        {children}
      </select>
      <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center">
        <Icon name="down" size={15} />
      </span>
    </label>
  );
}

function Filters({ shell: { t, settings }, list, shown, set }: { shell: Ready; list: Listed; shown: Shown; set: (shown: Shown) => void }) {
  const companies = [...new Set(list.jobs.map(({ company }) => company))].sort();
  return (
    <>
      <label className="flex h-9 w-[210px] items-center gap-2 rounded-[10px] bg-fill px-3 text-ink3">
        <Icon name="search" size={15} />
        <input
          type="search"
          aria-label={t("referrals.search_name")}
          placeholder={t("referrals.search")}
          value={shown.search}
          onChange={({ target }) => set({ ...shown, search: target.value })}
          className="min-w-0 flex-1 bg-transparent text-13 font-medium text-ink placeholder:text-ink3"
        />
      </label>
      <Pick words={t("referrals.company")} value={shown.company} pick={(company) => set({ ...shown, company })}>
        <option value="">{t("referrals.all", { number: count(settings.language, companies.length) })}</option>
        {companies.map((company) => (
          <option key={company} value={company}>
            {company}
          </option>
        ))}
      </Pick>
      <Pick words={t("referrals.head.state")} value={shown.turn} pick={(turn) => set({ ...shown, turn: turns.find((one) => one === turn) ?? "any" })}>
        <option value="any">{t("discover.any")}</option>
        {turns.map((turn) => (
          <option key={turn} value={turn}>
            {t(`referrals.turn.${turn}`)}
          </option>
        ))}
      </Pick>
    </>
  );
}

function Names({ title, none, rows }: { title: string; none: string; rows: readonly Row[] }) {
  return (
    <section aria-label={title} className="flex flex-col gap-2">
      <h3 className="text-13.5 font-bold">{title}</h3>
      {rows.length === 0 && <p className="text-13 text-ink3">{none}</p>}
      <ul className="flex flex-col gap-1.5">
        {rows.map(({ job, person }) => (
          <li key={`${job.application_id} ${person.contact_id}`} className="text-13">
            <b className="font-semibold">{person.name}</b> <span className="text-ink3">{`${job.title} · ${job.company}`}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Everybody the app found who can refer the candidate, and every ask. */
export function Referrals({ shell, store, applications, discover, settings }: Props) {
  const { t } = shell;
  const { people, failed } = useSyncExternalStore(store.subscribe, store.read);
  const { list: board } = useSyncExternalStore(applications.subscribe, applications.read);
  const cards = board.phase === "listed" ? board.cards : [];
  const [view, setView] = useState<"people" | "asks">("people");
  const [shown, setShown] = useState<Shown>({ search: "", company: "", turn: "any" });
  const [opened, setOpened] = useState<Opened | undefined>(undefined);
  const [isMore, setIsMore] = useState(false);
  const list = people.phase === "listed" ? people.list : undefined;
  const isOff = list?.account.state === "off";
  const jobs = list === undefined ? [] : shownJobs(list.jobs, shown);
  const rows = list === undefined ? [] : rowsOf(list.jobs);
  const row = rows.find(({ job, person }) => job.application_id === opened?.application && person.contact_id === opened.contact);
  const read = ({ job, person }: Row): void => setOpened({ application: job.application_id, contact: person.contact_id });
  const isEmpty = list !== undefined && list.jobs.length === 0;

  return (
    <main aria-busy={people.phase === "loading"} className="flex min-h-0 min-w-0 flex-col ps-[18px] pt-[18px]">
      <div className="flex min-h-[38px] items-baseline gap-2.5 pe-[18px]">
        <h1 className="text-26 font-extrabold tracking-title">{t("nav.referrals")}</h1>
        <p role="status" className="min-w-0 flex-1 text-13 font-medium text-mute">
          {list && !isOff && summary(shell, list)}
        </p>
        {list && !isOff && (
          <button type="button" disabled={list.account.is_reading || isHeld(list.account)} onClick={store.readReplies} className="flex min-h-[38px] shrink-0 items-center gap-[7px] rounded-[10px] bg-panel px-[13px] text-13.5 font-semibold whitespace-nowrap shadow-flat disabled:opacity-50">
            <Icon name="refresh" size={15} />
            {t(list.account.is_reading ? "referrals.reading" : "referrals.read_replies")}
          </button>
        )}
        {list && !isOff && (
          <button type="button" aria-label={t("referrals.more")} title={t("referrals.more")} onClick={() => setIsMore(true)} className="grid size-[38px] shrink-0 place-items-center self-center rounded-[10px] bg-panel text-ink3 shadow-flat">
            <Icon name="more" size={17} />
          </button>
        )}
      </div>
      {list && !isOff && !isEmpty && <AccountStrip shell={shell} account={list.account} limits={settings} />}
      {list && !isOff && !isEmpty && <NoNotes shell={shell} account={list.account} />}
      {failed && (
        <div className="me-[18px] mt-3">
          <Failure t={t} title={t(`referrals.failed.${failed.act}`)} error={failed.error} />
        </div>
      )}
      {list && !isEmpty && (
        <div className="flex shrink-0 flex-wrap items-center gap-2 pe-[18px] pt-3">
          <Segments
            name="referrals_view"
            label={t("referrals.view")}
            value={view}
            segments={[
              { value: "people", words: t("referrals.people_tab") },
              { value: "asks", words: t("referrals.asks_tab") },
            ]}
            pick={setView}
          />
          <Filters shell={shell} list={list} shown={shown} set={setShown} />
        </div>
      )}
      <div className="mt-3 flex min-h-0 flex-1 flex-col scroll-pane gap-4 pe-2 pb-casey">
        {people.phase === "loading" && <Loading />}
        {people.phase === "unopened" && <Failure t={t} title={t("referrals.unopened")} error={people.error} again={t("failed.retry")} retry={store.refresh} />}
        {isOff && list.account.site !== null && <Off shell={shell} account={list.account} connect={store.connect} />}
        {isEmpty && !isOff && (
          <div className="flex flex-1 flex-col items-center justify-center gap-3 text-center">
            <Casey width={104} />
            <h2 className="text-17 font-extrabold">{t("referrals.empty.title")}</h2>
            <p className="text-13.5 leading-1.5 text-ink3">{t("referrals.empty.line")}</p>
            <button type="button" onClick={discover} className="min-h-[38px] rounded-[10px] bg-acc px-4 text-13.5 font-bold text-white">
              {t("usage.discover")}
            </button>
          </div>
        )}
        {list && !isEmpty && view === "people" && <People shell={shell} store={store} account={list.account} cards={cards} jobs={jobs} read={read} change={settings} />}
        {list && !isEmpty && view === "asks" && <Asks shell={shell} store={store} account={list.account} rows={rowsOf(jobs).filter(({ person }) => person.asks.length > 0)} read={read} />}
        {list && !isEmpty && jobs.length === 0 && <p className="text-13.5 text-ink3">{t("applications.no_match")}</p>}
      </div>
      {list && row && <AskDialog shell={shell} store={store} account={list.account} row={row} close={() => setOpened(undefined)} />}
      {isMore && (
        <TitledDialog name={t("referrals.more_title")} closes={t("applications.detail.close")} close={() => setIsMore(false)}>
          <Names title={t("referrals.archived")} none={t("referrals.archived_none")} rows={rows.filter(({ person }) => person.is_archived)} />
          <Names title={t("referrals.never")} none={t("referrals.never_none")} rows={rows.filter(({ person }) => person.is_never)} />
        </TitledDialog>
      )}
    </main>
  );
}
