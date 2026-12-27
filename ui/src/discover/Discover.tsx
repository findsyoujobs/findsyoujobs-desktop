import { type KeyboardEvent, type ReactNode, type UIEvent, useState, useSyncExternalStore } from "react";
import { CoreError } from "../api/client";
import type { JobRow, JobSort, JobTab, LastScan, ScoringEnd, ScoringRun } from "../api/types";
import { Casey } from "../Casey";
import { Failure } from "../Failure";
import { Icon, type IconName } from "../icons";
import { allCost } from "../settings/cost";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { Avatar } from "../Avatar";
import { because, canGoOnSooner, goesOn, joined, opens, placeOf } from "../usage/holds";
import { Companies } from "./Companies";
import { type DiscoverState, type DiscoverStore, folds, inSight, leaves, noFilters, type Scans, type Shown } from "./store";
import { Chips, Filters, filtersOn } from "./Filters";
import { Needs, type Setting } from "./Fit";
import { JobDetail, type Tracking } from "./JobDetail";
import { Badge } from "./Score";
import { Unread } from "./Unread";
import { ago, boardName, count, moment, parts, payEnds, place } from "./words";

const tabs: readonly JobTab[] = ["all", "new", "closed", "trashed", "left_out"];
const nearTheEnd = 800;
const orders = { best_match: ["highest", "lowest"], newest: ["newest", "oldest"] } as const satisfies Record<JobSort, readonly [string, string]>;
const sorts = ["best_match", "newest"] as const satisfies readonly JobSort[];

const box = "flex flex-wrap items-center gap-x-3 gap-y-2 rounded-xl bg-fill px-3 py-2";
const quiet = "min-h-[31px] shrink-0 rounded-[9px] bg-panel px-3 text-[12.5px] font-semibold shadow-flat";

type Props = { shell: Ready; store: DiscoverStore; state: DiscoverState };
type Open = "filters" | "companies" | "unread";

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

/** The scan that ended with nothing to show for it, when no other one waits or runs. */
function brokenScan({ scans: { going, ended }, lastScan }: Shown): Scans["ended"] {
  if (going !== undefined || (ended?.state === "succeeded" && lastScan?.read_none !== true)) return undefined;
  return ended;
}

function Status({ shell: { t, settings }, shown }: { shell: Ready; shown: Shown }) {
  const { going, ended } = shown.scans;
  const { language } = settings;
  if (going !== undefined) {
    const [done, total, found] = (going.progress_note?.split("/") ?? []).map((number) => count(language, Number(number)));
    return <span className="font-bold text-accText">{total === undefined ? t("discover.scanning") : t("discover.scanning_of", { done, total, found })}</span>;
  }
  if (ended === undefined) return t("discover.never");
  const when = moment(language, ended.finished_at ?? ended.created_at);
  return brokenScan(shown) === undefined ? t("discover.updated", { when }) : <span className="font-bold text-warnInk">{t("discover.scan_failed", { when })}</span>;
}

function ScanFailure({ shell: { t, settings }, store, shown }: Omit<Props, "state"> & { shown: Shown }) {
  const { language } = settings;
  const { good } = shown.scans;
  const broken = brokenScan(shown);
  if (broken === undefined) return null;
  const lines: Readonly<Partial<Record<string, string>>> = {
    succeeded: t("discover.read_none", { number: count(language, shown.lastScan?.unread.length ?? 0) }),
    interrupted: t("discover.interrupted"),
    failed: broken.error_code === "network" ? t("discover.no_network") : undefined,
  };
  return (
    <Failure
      t={t}
      isWarning
      title={t("discover.scan_broke", { when: moment(language, broken.finished_at ?? broken.created_at) })}
      holds={good !== undefined && good !== broken ? t("discover.kept", { when: moment(language, good.finished_at ?? good.created_at) }) : undefined}
      error={broken.error_code === null ? undefined : new CoreError("scan.run", broken.error_code, broken.id)}
      line={lines[broken.state]}
      again={t("failed.retry")}
      retry={store.scan}
    />
  );
}

/** Casey counts the jobs of the first scan while it looks for more. */
function FirstLook({ shell: { t, settings }, store, state, shown: { list, scans } }: Props & { shown: Shown }) {
  if (state.hushed || scans.going === undefined || scans.good !== undefined) return null;
  return (
    <div className="flex items-center gap-2.5 rounded-xl bg-accSoft px-3 py-2">
      <Casey width={44} />
      <p className="min-w-0 flex-1 text-[13px] leading-[1.45] font-semibold text-accText">
        {list.unfiltered === 0 ? t("discover.first_look") : t("discover.so_far", { number: count(settings.language, list.unfiltered) })}
      </p>
      <button type="button" aria-label={t("discover.follow.close")} title={t("discover.follow.close")} onClick={store.hush} className="grid size-[30px] shrink-0 place-items-center rounded-lg text-accText">
        <Icon name="x" size={14} />
      </button>
    </div>
  );
}

/** How far the run is, what it waits for, and the button that lets it go on sooner. */
function Running({ shell, store, run, open }: Omit<Props, "state"> & { run: ScoringRun; open: (setting: Setting) => void }) {
  const { t, settings } = shell;
  const { scored, total, waits_for: hold, follows_scan } = run;
  return (
    <div className={box}>
      <p role="status" className={`min-w-0 text-[13px] font-bold text-accText ${hold ? "basis-full" : "flex-1"}`}>
        {t(hold ? "discover.score.waits" : "discover.score.going", { done: count(settings.language, scored), total: count(settings.language, total) })}
        {hold && <span className="block font-semibold text-warnInk">{joined(because(shell, hold), goesOn(shell, hold))}</span>}
        {follows_scan && <span className="block text-[12.5px] font-medium text-ink3">{t("discover.score.joins")}</span>}
      </p>
      {hold && canGoOnSooner(hold) && (
        <button type="button" onClick={() => open(placeOf(hold))} className={quiet}>
          {opens(shell, placeOf(hold))}
        </button>
      )}
      <button type="button" onClick={store.stopScoring} className={quiet}>
        {t("discover.score.stop")}
      </button>
    </div>
  );
}

/** What the scoring of this list costs, how far it is, why the last run ended early, or what it still needs. */
function ScoringBar({ shell, store, models, state, shown: { list, scans, scoring }, open }: Props & { models: ModelsStore; shown: Shown; open: (setting: Setting) => void }) {
  const { t, settings } = shell;
  const known = useSyncExternalStore(models.subscribe, models.read);
  const { missing, run, stopped_by, ended } = scoring;
  const { failed, isHeld } = state;
  const act = (["score", "stop"] as const).find((name) => name === failed?.act);
  const number = (value: number): string => count(settings.language, value);
  const tally = (end: ScoringEnd): string => t("discover.score.tally", { scored: number(end.scored), left: number(end.left) });
  const setting = stopped_by === "no_resume" ? "resume" : "models";
  return (
    <>
      {act !== undefined && <Failure t={t} title={t(`discover.failed.${act}`)} error={failed?.error} />}
      {run === null && missing === null && stopped_by !== null && (
        <Failure
          t={t}
          title={t("discover.score.stopped")}
          holds={ended === null ? undefined : tally(ended)}
          error={new CoreError("scoring.run", stopped_by, "")}
          again={t(setting === "resume" ? "discover.score.add_resume" : "discover.score.add_model")}
          retry={() => open(setting)}
        />
      )}
      {run !== null && <Running shell={shell} store={store} run={run} open={open} />}
      {run === null && list.to_score > 0 && (
        <div className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-1 rounded-xl bg-fill px-3 py-2">
          {missing === null ? (
            <>
              <p className="text-[13px] font-semibold">{t("discover.score.to_score", { number: number(list.to_score) })}</p>
              <div className="col-span-2 row-start-2">
                {ended !== null && stopped_by === null && (
                  <p className="text-[12.5px] leading-[1.45] font-semibold text-warnInk">{joined(t(`discover.score.by_${ended.by ?? "failure"}`), tally(ended))}</p>
                )}
                <p className="text-[12.5px] leading-[1.45] text-ink3">{joined(t("discover.score.cost"), allCost(shell, known, "score", list.to_score))}</p>
                {scans.going !== undefined && <p className="text-[12.5px] leading-[1.45] text-ink3">{t("discover.score.joins")}</p>}
              </div>
              <button type="button" onClick={store.score} className="col-start-2 row-start-1 min-h-[31px] rounded-[9px] bg-acc px-3 text-[12.5px] font-bold text-white">
                {t("discover.score.now")}
              </button>
            </>
          ) : (
            <div className="col-span-2">
              <Needs shell={shell} missing={missing} open={open} />
            </div>
          )}
        </div>
      )}
      {run === null && isHeld && (
        <button type="button" onClick={store.sortAgain} className={`${quiet} self-start`}>
          {t("discover.score.sort_again")}
        </button>
      )}
    </>
  );
}

/** What the last scan could not read, what it did not look for, and the titles it found no job for. */
function ScanNotes({ shell: { t, settings }, store, lastScan, openUnread }: Omit<Props, "state"> & { lastScan: LastScan; openUnread: () => void }) {
  const number = (value: number): string => count(settings.language, value);
  const { unread, is_search_old, empty_titles } = lastScan;
  return (
    <>
      {unread.length > 0 && (
        <button type="button" aria-haspopup="dialog" onClick={openUnread} className="flex items-center gap-2 rounded-[9px] bg-warnSoft px-3 py-2 text-start text-[12.5px] font-semibold text-warnInk">
          <Icon name="alert" size={14} />
          <span className="min-w-0 flex-1">{t("discover.unread", { number: number(unread.length) })}</span>
          <span className="-rotate-90 rtl:rotate-90">
            <Icon name="down" size={14} />
          </span>
        </button>
      )}
      {is_search_old && (
        <div role="status" className={box}>
          <p className="min-w-0 flex-1 text-[13px] font-semibold">{t("discover.search_old")}</p>
          <button type="button" onClick={store.scan} className={quiet}>
            {t("discover.scan")}
          </button>
        </div>
      )}
      {empty_titles.map(({ title, postings, nearest }) => (
        <div key={title} className={box}>
          <p className="min-w-0 flex-[1_1_200px] text-[13px] font-semibold">
            {postings === 0 ? t("discover.no_title", { title }) : t("discover.title_elsewhere", { title, number: number(postings) })}
          </p>
          {nearest.map((other) => (
            <button key={other} type="button" onClick={() => store.swapTitle(title, other)} className={quiet}>
              {t("discover.instead", { title: other })}
            </button>
          ))}
        </div>
      ))}
    </>
  );
}

function Sort({ shell: { t }, store, view }: Omit<Props, "state"> & { view: DiscoverState["view"] }) {
  const flip = t(`discover.${orders[view.sort][view.reversed ? 1 : 0]}`);
  return (
    <div className="flex shrink-0 items-center gap-1">
      <span className="relative flex items-center">
        <select
          aria-label={t("discover.sort")}
          value={view.sort}
          onChange={({ target }) => store.look({ sort: sorts[target.selectedIndex], reversed: false })}
          className="h-[30px] appearance-none rounded-lg bg-transparent ps-2 pe-6 text-[12px] font-semibold text-ink2"
        >
          {sorts.map((sort) => (
            <option key={sort} value={sort}>
              {t(`discover.${sort === "newest" ? "by_date" : sort}`)}
            </option>
          ))}
        </select>
        <span className="pointer-events-none absolute end-1.5 text-ink3">
          <Icon name="down" size={12} />
        </span>
      </span>
      <button
        type="button"
        aria-label={flip}
        title={flip}
        onClick={() => store.look({ reversed: !view.reversed })}
        className="grid size-[30px] place-items-center rounded-lg text-ink2"
      >
        <Icon name={view.reversed ? "sortUp" : "sortDown"} size={14} />
      </button>
    </div>
  );
}

function Chip({ words, fresh, why }: { words: string; fresh?: boolean; why?: string }) {
  return <span title={why} className={`shrink-0 rounded-[7px] px-1.5 py-px text-[10.5px] font-bold ${fresh ? "bg-accSoft text-accText" : "bg-fill text-ink3"}`}>{words}</span>;
}

function Row({ shell, store, job, selected, reached }: Omit<Props, "state"> & { job: JobRow; selected: boolean; reached: boolean }) {
  const { t, settings } = shell;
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
          <span dir="auto" className="truncate text-[12.5px] text-ink2">{place(t, job, false)}</span>
          <span className="flex items-center gap-1.5 text-[11.5px] text-ink3">
            <span className="truncate">{facts.filter((fact) => fact !== "").join(" · ")}</span>
            {job.is_new && <Chip fresh words={t("discover.chip.new")} />}
            {job.is_closed && <Chip words={t("discover.chip.closed")} />}
            {job.is_trashed && <Chip words={t("discover.chip.trashed")} />}
            {job.is_duplicate && <Chip words={t("discover.chip.duplicate")} />}
            {job.misses !== null && <Chip words={t("discover.chip.misses", { part: t(parts[job.misses]) })} />}
            {job.is_place_unclear && <Chip words={t("discover.chip.place_unclear")} />}
            {job.text_error !== null && <Chip words={t("discover.chip.no_text")} why={t(`error.${job.text_error}`)} />}
            {job.is_text_short && <Chip words={t("discover.chip.short_text")} />}
          </span>
        </span>
        <Badge shell={shell} job={job} />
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

/** How many jobs of the tab have no row or have an unclear place, and the press that shows or hides them. */
function Tally({ words, action, press }: { words: string; action: string; press: () => void }) {
  return (
    <p className="flex items-center gap-2 text-[12.5px] text-ink2">
      {words}
      <button type="button" aria-label={`${words} ${action}`} onClick={press} className="min-h-[24px] font-bold text-accText">
        {action}
      </button>
    </p>
  );
}

function Rows({ shell, store, state, list }: Props & { list: Shown["list"] }) {
  const { t, settings } = shell;
  const { older } = state.view;
  const hasFold = folds(list, state.view);
  const jobs = inSight(list, state.view);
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
      {hasFold && (
        <button
          type="button"
          aria-expanded={older}
          title={t("discover.older_tip")}
          onClick={() => store.look({ older: !older })}
          className="mt-1 flex min-h-[38px] w-full items-center gap-2 rounded-[10px] px-3 text-[13px] font-semibold text-ink2"
        >
          <span className={older ? "" : "-rotate-90 rtl:rotate-90"}>
            <Icon name="down" size={15} />
          </span>
          {t(older ? "discover.older_hide" : "discover.older")}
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

const bar = "rounded-md bg-fill";

function RowsSkeleton() {
  return (
    <div data-skeleton aria-hidden="true" className="flex flex-col gap-0.5 overflow-hidden px-2 pt-1">
      {[72, 58, 80, 64, 76, 54, 70, 62].map((width) => (
        <div key={width} className="flex items-center gap-[11px] p-2.5">
          <div className="size-10 shrink-0 rounded-[10px] bg-fill" />
          <div className="flex flex-1 flex-col gap-[7px]">
            <div className={`h-[11px] ${bar}`} style={{ width: `${width}%` }} />
            <div className={`h-[9px] ${bar}`} style={{ width: `${width - 18}%` }} />
            <div className={`h-2 w-[30%] ${bar}`} />
          </div>
          <div className="h-7 w-[38px] shrink-0 rounded-lg bg-fill" />
        </div>
      ))}
    </div>
  );
}

function JobSkeleton() {
  return (
    <div data-skeleton aria-hidden="true" className="flex max-w-[860px] flex-col gap-[18px]">
      <div className="flex items-center gap-4">
        <div className="size-14 rounded-[14px] bg-fill" />
        <div className="flex flex-1 flex-col gap-[9px]">
          <div className={`h-[18px] w-[55%] ${bar}`} />
          <div className={`h-3 w-[35%] ${bar}`} />
        </div>
        <div className="size-[72px] rounded-full bg-fill" />
      </div>
      <div className="flex gap-2">
        <div className="h-10 w-[120px] rounded-[10px] bg-fill" />
        <div className="h-10 w-[90px] rounded-[10px] bg-fill" />
        <div className="h-10 w-[120px] rounded-[10px] bg-fill" />
      </div>
      <div className="h-[140px] rounded-2xl bg-fill" />
      <div className="h-[220px] rounded-2xl bg-fill" />
    </div>
  );
}

function List({ shell, store, state, shown, set }: Props & { shown: Shown; set: (setting: Setting) => void }): ReactNode {
  const { t } = shell;
  const { list, scans, lastScan } = shown;
  if (list.jobs.length > 0) return <Rows shell={shell} store={store} state={state} list={list} />;
  if (list.unfiltered === 0 && state.view.tab !== "trashed") {
    if (scans.going !== undefined) return <RowsSkeleton />;
    if (brokenScan(shown) !== undefined) return null;
    if (lastScan !== null && lastScan.not_wanted > 0) {
      return <Empty words={t("discover.not_wanted")} action={t("discover.change_wanted")} press={() => set("wanted")} />;
    }
    return <Empty words={t("discover.empty")} action={t("discover.scan")} press={store.scan} />;
  }
  if (state.view.search !== "" || filtersOn(shell, state.view).length > 0) {
    return <Empty words={t("discover.filtered")} action={t("discover.clear")} press={() => store.look({ ...noFilters, search: "" })} />;
  }
  return <Empty words={t("discover.none")} />;
}

function Column({ shell, store, models, state, shown, open, set }: Props & { models: ModelsStore; shown: Shown; open: (dialog: Open) => void; set: (setting: Setting) => void }) {
  const { t, settings } = shell;
  const { view, failed } = state;
  const { list, scans, lastScan } = shown;
  const on = filtersOn(shell, view).length;
  const hasScanned = scans.going !== undefined || scans.ended !== undefined;
  const noted = scans.going === undefined && scans.ended?.state === "succeeded" && brokenScan(shown) === undefined ? lastScan : null;
  return (
    <>
      <div className="flex flex-col gap-2.5 px-[18px] pt-[18px] pb-2.5">
        <div>
          <div className="flex items-start gap-2">
            <h1 className="min-w-0 flex-1 text-[26px] font-extrabold tracking-[-0.02em]">{t("nav.discover")}</h1>
            <IconButton icon="briefcase" name={t("discover.companies")} press={() => open("companies")} />
            {hasScanned && noted?.is_search_old !== true && <IconButton icon="refresh" name={t("discover.scan")} disabled={scans.going !== undefined} press={store.scan} />}
          </div>
          <p role="status" className="text-[12.5px] text-ink3">
            <Status shell={shell} shown={shown} />
          </p>
        </div>
        {noted !== null && <ScanNotes shell={shell} store={store} lastScan={noted} openUnread={() => open("unread")} />}
        <ScanFailure shell={shell} store={store} shown={shown} />
        {failed?.act === "scan" && <Failure t={t} title={t("discover.failed.scan")} error={failed.error} />}
        <ScoringBar shell={shell} store={store} models={models} state={state} shown={shown} open={set} />
        <div className="flex gap-2">
          <input
            type="search"
            aria-label={t("discover.search")}
            placeholder={t("discover.search")}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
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
          <Sort shell={shell} store={store} view={view} />
        </div>
        {list.hidden > 0 && list.jobs.length > 0 && (
          <Tally words={t("discover.hidden", { number: count(settings.language, list.hidden) })} action={t("discover.show_hidden")} press={() => store.look(noFilters)} />
        )}
        {folds(list, view) && !view.older && (
          <Tally words={t("discover.folded", { number: count(settings.language, list.older) })} action={t("discover.show_hidden")} press={() => store.look({ older: true })} />
        )}
        {list.unclear > 0 && (
          <Tally words={t("discover.unclear.number", { number: count(settings.language, list.unclear) })} action={t("discover.unclear.hide")} press={() => store.look({ hideUnclear: true })} />
        )}
        <div role="group" aria-label={t("discover.states")} className="flex justify-between gap-0.5">
          {tabs.filter((tab) => tab !== "left_out" || tab === view.tab || list.counts.left_out > 0).map((tab) => (
            <button
              key={tab}
              type="button"
              title={t(`discover.tab.${tab}`)}
              aria-pressed={view.tab === tab}
              onClick={() => store.look({ tab })}
              className={`flex flex-col items-center rounded-[9px] px-1.5 py-1 text-[12.5px] leading-tight ${view.tab === tab ? "shrink-0 bg-accSoft font-bold text-accText" : "min-w-0 font-semibold text-ink2"}`}
            >
              <span className="max-w-full truncate">{t(`discover.tab.${tab}`)}</span>
              <span className="text-[11.5px] font-medium">{count(settings.language, list.counts[tab])}</span>
            </button>
          ))}
        </div>
        <FirstLook shell={shell} store={store} state={state} shown={shown} />
      </div>
      <List shell={shell} store={store} state={state} shown={shown} set={set} />
    </>
  );
}

function Pane({ shell, store, models, state: { jobs, view, detail, failed, started }, set, applications, track }: Props & Tracking & { models: ModelsStore; set: (setting: Setting) => void }): ReactNode {
  const { t } = shell;
  switch (detail?.phase) {
    case undefined:
      return jobs.phase === "shown" && jobs.scans.going !== undefined && jobs.list.unfiltered === 0 ? <JobSkeleton /> : null;
    case "loading":
      return <JobSkeleton />;
    case "unopened":
      return <Failure t={t} title={t("discover.job_unopened")} error={detail.error} again={t("failed.retry")} retry={() => store.select(detail.id)} />;
    case "shown":
      return <JobDetail shell={shell} store={store} models={models} job={detail.job} moved={leaves(detail.job, view.tab)} failed={failed} missing={jobs.phase === "shown" ? jobs.scoring.missing : null} set={set} starting={started === detail.id} applications={applications} track={track} />;
  }
}

type Screen = { shell: Ready; store: DiscoverStore; models: ModelsStore; wide: boolean; set: (setting: Setting) => void } & Tracking;

export function Discover({ shell, store, models, wide, set, applications, track }: Screen) {
  const state = useSyncExternalStore(store.subscribe, store.read);
  const [open, setOpen] = useState<Open>();
  const { t } = shell;
  const { jobs, view, detail } = state;
  const close = (): void => setOpen(undefined);
  return (
    <main aria-busy={jobs.phase === "loading"} className={`grid min-h-0 ${wide ? "grid-cols-[380px_minmax(0,1fr)]" : "grid-cols-[320px_minmax(0,1fr)]"}`}>
      <div className="flex min-h-0 flex-col border-e border-line bg-panel">
        {jobs.phase === "shown" ? (
          <Column shell={shell} store={store} models={models} state={state} shown={jobs} open={setOpen} set={set} />
        ) : (
          <>
            <h1 className="px-[18px] py-[18px] text-[26px] font-extrabold tracking-[-0.02em]">{t("nav.discover")}</h1>
            {jobs.phase === "loading" ? (
              <RowsSkeleton />
            ) : (
              <div className="px-[18px]">
                <Failure t={t} title={t("discover.unopened")} error={jobs.error} again={t("failed.retry")} retry={store.open} />
              </div>
            )}
          </>
        )}
      </div>
      <div key={detail?.id} className="min-h-0 overflow-y-auto px-8 pt-6 pb-12">
        <Pane shell={shell} store={store} models={models} state={state} set={set} applications={applications} track={track} />
      </div>
      {jobs.phase === "shown" && open === "filters" && <Filters shell={shell} store={store} view={view} list={jobs.list} wide={wide} close={close} />}
      {jobs.phase === "shown" && open === "companies" && <Companies shell={shell} store={store} sources={jobs.sources} close={close} />}
      {jobs.phase === "shown" && open === "unread" && <Unread shell={shell} boards={jobs.lastScan?.unread ?? []} close={close} />}
    </main>
  );
}
