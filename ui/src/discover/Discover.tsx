import { type KeyboardEvent, type ReactNode, type UIEvent, useState, useSyncExternalStore } from "react";
import { CoreError } from "../api/client";
import type { JobRow, JobTab } from "../api/types";
import { Casey } from "../Casey";
import { Failure } from "../Failure";
import { Icon, type IconName } from "../icons";
import type { Ready } from "../shell";
import { Avatar } from "../Avatar";
import { Companies } from "./Companies";
import { type DiscoverState, type DiscoverStore, noFilters, type Scans, type Shown } from "./store";
import { Chips, Filters, filtersOn } from "./Filters";
import { JobDetail } from "./JobDetail";
import { ago, boardName, count, moment, payEnds, place } from "./words";

const tabs: readonly JobTab[] = ["all", "new", "closed", "trashed"];
const nearTheEnd = 800;

type Props = { shell: Ready; store: DiscoverStore; state: DiscoverState };
type Open = "filters" | "companies";

function IconButton({ icon, name, disabled, press }: { icon: IconName; name: string; disabled?: boolean; press: () => void }) {
  return (
    <button
      type="button"
      aria-label={name}
      title={name}
      disabled={disabled}
      onClick={press}
      className="grid size-[38px] shrink-0 place-items-center rounded-[10px] bg-fill text-ink2 disabled:opacity-50"
    >
      <Icon name={icon} size={17} />
    </button>
  );
}

function Status({ shell: { t, settings }, scans: { going, ended } }: { shell: Ready; scans: Scans }) {
  const { language } = settings;
  if (going !== undefined) {
    const [done, total] = going.progress_note?.split("/") ?? [];
    return <span className="font-bold text-accText">{total === undefined ? t("discover.scanning") : t("discover.scanning_of", { done, total })}</span>;
  }
  if (ended === undefined) return t("discover.never");
  const when = moment(language, ended.finished_at ?? ended.created_at);
  return ended.state === "succeeded" ? t("discover.updated", { when }) : <span className="font-bold text-warnInk">{t("discover.scan_failed", { when })}</span>;
}

function ScanFailure({ shell: { t, settings }, store, scans: { going, ended, good } }: Omit<Props, "state"> & { scans: Scans }) {
  if (going !== undefined || ended === undefined || ended.state === "succeeded") return null;
  const { language } = settings;
  return (
    <Failure
      t={t}
      title={t("discover.scan_broke", { when: moment(language, ended.finished_at ?? ended.created_at) })}
      holds={good && t("discover.kept", { when: moment(language, good.finished_at ?? good.created_at) })}
      error={ended.error_code === null ? undefined : new CoreError("scan.run", ended.error_code, ended.id)}
      line={ended.state === "interrupted" ? t("discover.interrupted") : undefined}
      again={t("discover.scan")}
      retry={store.scan}
    />
  );
}

function Chip({ words, fresh }: { words: string; fresh?: boolean }) {
  return <span className={`shrink-0 rounded-[7px] px-1.5 py-px text-[10.5px] font-bold ${fresh ? "bg-accSoft text-accText" : "bg-fill text-ink3"}`}>{words}</span>;
}

function Row({ shell: { t, settings }, store, job, selected, reached }: Omit<Props, "state"> & { job: JobRow; selected: boolean; reached: boolean }) {
  const { language } = settings;
  const faded = !selected && (job.is_closed || job.is_trashed || job.is_older);
  const facts = [
    job.posted_at === null ? "" : ago(language, job.posted_at, "narrow"),
    boardName(job.source),
    job.pay === null ? "" : (payEnds(language, job.pay) ?? job.pay.text),
  ];
  return (
    <li className="[contain-intrinsic-size:auto_78px] [content-visibility:auto]">
      <button
        type="button"
        aria-current={selected ? "true" : undefined}
        tabIndex={reached ? 0 : -1}
        onClick={() => store.select(job.id)}
        className={`flex w-full items-start gap-3 rounded-xl px-3 py-2.5 text-start outline-offset-[-2px] ${selected ? "bg-rowSel" : ""} ${faded ? "opacity-60" : ""}`}
      >
        <Avatar company={job.company} size="detail" />
        <span className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span dir="auto" className="line-clamp-2 text-[14px] leading-[1.3] font-semibold">{job.title}</span>
          <span dir="auto" className="truncate text-[12.5px] text-ink2">{place(t, job.company, job.location, "unknown")}</span>
          <span className="flex items-center gap-1.5 text-[11.5px] text-ink3">
            <span className="truncate">{facts.filter((fact) => fact !== "").join(" · ")}</span>
            {job.is_new && <Chip fresh words={t("discover.chip.new")} />}
            {job.is_closed && <Chip words={t("discover.chip.closed")} />}
            {job.is_trashed && <Chip words={t("discover.chip.trashed")} />}
            {job.is_duplicate && <Chip words={t("discover.chip.duplicate")} />}
          </span>
        </span>
      </button>
    </li>
  );
}

function step(event: KeyboardEvent<HTMLElement>, store: DiscoverStore, jobs: readonly JobRow[]): void {
  const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (by === undefined) return;
  const rows = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("li > button")];
  const next = rows.findIndex((row) => row === document.activeElement) + by;
  const job = jobs[next];
  if (job === undefined) return;
  event.preventDefault();
  rows[next]?.focus();
  store.select(job.id);
}

function Rows({ shell, store, state, list }: Props & { list: Shown["list"] }) {
  const { t, settings } = shell;
  const jobs = state.older ? list.jobs : list.jobs.filter((job) => !job.is_older);
  const reached = jobs.some(({ id }) => id === state.detail?.id) ? state.detail?.id : jobs[0]?.id;
  const loadMore = ({ currentTarget: { scrollTop, clientHeight, scrollHeight } }: UIEvent<HTMLElement>): void => {
    if (scrollTop + clientHeight > scrollHeight - nearTheEnd) store.more();
  };
  return (
    <div onScroll={loadMore} onKeyDown={(event) => step(event, store, jobs)} className="min-h-0 flex-1 overflow-y-auto px-2.5 pb-3">
      <ul aria-label={t("discover.jobs")}>
        {jobs.map((job) => (
          <Row key={job.id} shell={shell} store={store} job={job} selected={job.id === state.detail?.id} reached={job.id === reached} />
        ))}
      </ul>
      {list.older > 0 && (
        <button
          type="button"
          aria-expanded={state.older}
          title={t("discover.older_tip")}
          onClick={store.fold}
          className="mt-1 flex min-h-[38px] w-full items-center gap-2 rounded-[10px] px-3 text-[13px] font-semibold text-ink2"
        >
          <span className={state.older ? "" : "-rotate-90 rtl:rotate-90"}>
            <Icon name="down" size={15} />
          </span>
          {t("discover.older")}
          <span className="text-ink3">{count(settings.language, list.older)}</span>
        </button>
      )}
    </div>
  );
}

function Empty({ words, action, press, disabled }: { words: string; action?: string; press?: () => void; disabled?: boolean }) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-3 px-6 pb-16 text-center">
      <Casey width={104} />
      <p className="text-[15px] font-extrabold">{words}</p>
      {action !== undefined && (
        <button type="button" disabled={disabled} onClick={press} className="min-h-10 rounded-[10px] bg-acc px-5 text-[14px] font-bold text-white disabled:opacity-50">
          {action}
        </button>
      )}
    </div>
  );
}

function Skeleton() {
  return (
    <div className="flex flex-col gap-2 px-2.5">
      {Array.from({ length: 9 }, (_, at) => (
        <div key={at} className="h-[66px] rounded-xl bg-fill" />
      ))}
    </div>
  );
}

function List({ shell, store, state, shown, open }: Props & { shown: Shown; open: (dialog: Open) => void }): ReactNode {
  const { t } = shell;
  const { list, scans, sources } = shown;
  if (list.jobs.length > 0) return <Rows shell={shell} store={store} state={state} list={list} />;
  if (list.unfiltered === 0 && state.view.tab !== "trashed") {
    if (sources.length === 0) return <Empty words={t("discover.empty")} action={t("discover.follow.first")} press={() => open("companies")} />;
    if (scans.going !== undefined) return <Skeleton />;
    return <Empty words={t("discover.empty")} action={t("discover.scan")} press={store.scan} />;
  }
  if (state.view.search !== "" || filtersOn(shell, state.view).length > 0) {
    return <Empty words={t("discover.filtered")} action={t("discover.clear")} press={() => store.look({ ...noFilters, search: "" })} />;
  }
  return <Empty words={t("discover.none")} />;
}

function Column({ shell, store, state, shown, open }: Props & { shown: Shown; open: (dialog: Open) => void }) {
  const { t, settings } = shell;
  const { view, failed } = state;
  const { list, scans, sources } = shown;
  const on = filtersOn(shell, view).length;
  const unread = sources.filter(({ last_read }) => last_read !== null && last_read.failure !== null).length;
  const order = t(view.oldestFirst ? "discover.oldest" : "discover.newest");
  return (
    <>
      <div className="flex flex-col gap-2.5 px-[18px] pt-[18px] pb-2.5">
        <div className="flex items-start gap-2">
          <div className="min-w-0 flex-1">
            <h1 className="text-[26px] font-extrabold tracking-[-0.02em]">{t("nav.discover")}</h1>
            <p role="status" className="text-[12.5px] text-ink3">
              <Status shell={shell} scans={scans} />
            </p>
          </div>
          <IconButton icon="briefcase" name={t("discover.companies")} press={() => open("companies")} />
          <IconButton icon="refresh" name={t("discover.scan")} disabled={scans.going !== undefined || sources.length === 0} press={store.scan} />
        </div>
        {unread > 0 && (
          <button type="button" onClick={() => open("companies")} className="flex min-h-[31px] items-center gap-2 self-start rounded-[9px] bg-warnSoft px-3 text-[12.5px] font-semibold text-warnInk">
            <Icon name="alert" size={14} />
            {t("discover.unread", { number: count(settings.language, unread) })}
          </button>
        )}
        <ScanFailure shell={shell} store={store} scans={scans} />
        {failed?.act === "scan" && <Failure t={t} title={t("discover.failed.scan")} error={failed.error} />}
        <div className="flex gap-2">
          <input
            type="search"
            aria-label={t("discover.search")}
            placeholder={t("discover.search")}
            value={view.search}
            onChange={({ target }) => store.look({ search: target.value })}
            className="h-[38px] min-w-0 flex-1 rounded-[10px] bg-fill px-3 text-[13.5px] placeholder:text-ink3"
          />
          <button
            type="button"
            aria-haspopup="dialog"
            onClick={() => open("filters")}
            className="flex min-h-[38px] shrink-0 items-center gap-2 rounded-[10px] bg-fill px-3 text-[13px] font-semibold text-ink2"
          >
            <Icon name="filter" size={16} />
            {t("discover.filters")}
            {on > 0 && <span className="rounded-full bg-acc px-1.5 text-[11px] font-bold text-white">{count(settings.language, on)}</span>}
          </button>
        </div>
        <div className="flex items-start gap-2">
          <div className="flex min-w-0 flex-1 flex-wrap gap-1.5">
            <Chips shell={shell} store={store} view={view} />
          </div>
          <button
            type="button"
            onClick={() => store.look({ oldestFirst: !view.oldestFirst })}
            className="flex min-h-7 shrink-0 items-center gap-1.5 rounded-lg px-1.5 text-[12px] font-semibold text-ink2"
          >
            <Icon name={view.oldestFirst ? "sortUp" : "sortDown"} size={14} />
            {order}
          </button>
        </div>
        <div role="group" aria-label={t("discover.states")} className="flex flex-wrap gap-1">
          {tabs.map((tab) => (
            <button
              key={tab}
              type="button"
              aria-pressed={view.tab === tab}
              onClick={() => store.look({ tab })}
              className={`flex min-h-[30px] items-center gap-1.5 rounded-[9px] px-2.5 text-[12.5px] ${view.tab === tab ? "bg-accSoft font-bold text-accText" : "font-semibold text-ink2"}`}
            >
              {t(`discover.tab.${tab}`)}
              <span className="text-[11.5px] font-medium">{count(settings.language, list.counts[tab])}</span>
            </button>
          ))}
        </div>
      </div>
      <List shell={shell} store={store} state={state} shown={shown} open={open} />
    </>
  );
}

function Pane({ shell, store, state: { detail, failed } }: Props): ReactNode {
  const { t } = shell;
  switch (detail?.phase) {
    case undefined:
      return null;
    case "loading":
      return (
        <div aria-busy="true" className="flex max-w-[860px] flex-col gap-4">
          <div className="h-14 rounded-[14px] bg-fill" />
          <div className="h-[220px] rounded-[14px] bg-fill" />
        </div>
      );
    case "unopened":
      return <Failure t={t} title={t("discover.job_unopened")} error={detail.error} again={t("failed.retry")} retry={() => store.select(detail.id)} />;
    case "shown":
      return <JobDetail shell={shell} store={store} job={detail.job} failed={failed} />;
  }
}

export function Discover({ shell, store, wide }: { shell: Ready; store: DiscoverStore; wide: boolean }) {
  const state = useSyncExternalStore(store.subscribe, store.read);
  const [open, setOpen] = useState<Open>();
  const { t } = shell;
  const { jobs, view, failed, detail } = state;
  const close = (): void => setOpen(undefined);
  return (
    <main aria-busy={jobs.phase === "loading"} className={`grid min-h-0 ${wide ? "grid-cols-[380px_minmax(0,1fr)]" : "grid-cols-[320px_minmax(0,1fr)]"}`}>
      <div className="flex min-h-0 flex-col border-e border-line bg-panel">
        {jobs.phase === "shown" ? (
          <Column shell={shell} store={store} state={state} shown={jobs} open={setOpen} />
        ) : (
          <>
            <h1 className="px-[18px] py-[18px] text-[26px] font-extrabold tracking-[-0.02em]">{t("nav.discover")}</h1>
            {jobs.phase === "loading" ? (
              <Skeleton />
            ) : (
              <div className="px-[18px]">
                <Failure t={t} title={t("discover.unopened")} error={jobs.error} again={t("failed.retry")} retry={store.open} />
              </div>
            )}
          </>
        )}
      </div>
      <div key={detail?.id} className="min-h-0 overflow-y-auto px-8 pt-6 pb-12">
        <Pane shell={shell} store={store} state={state} />
      </div>
      {jobs.phase === "shown" && open === "filters" && <Filters shell={shell} store={store} view={view} list={jobs.list} wide={wide} close={close} />}
      {jobs.phase === "shown" && open === "companies" && <Companies shell={shell} store={store} sources={jobs.sources} failed={failed} close={close} />}
    </main>
  );
}
