import { type ReactNode, useState, useSyncExternalStore } from "react";
import type { ApplicationCard, LivePage, ScanRun } from "./api/types";
import { line as lineOf, needsUser, rowLine, type Standing, standing } from "./applications/needs";
import { type ApplicationsStore, inProgress } from "./applications/tracker";
import { Avatar, WorkMark } from "./Avatar";
import { Casey } from "./Casey";
import { count } from "./discover/words";
import { cents } from "./dollars";
import { Failure } from "./Failure";
import { Icon, type IconName } from "./icons";
import { scanLine } from "./live/scan";
import type { LiveStore } from "./live/store";
import { Dots, Menu, type Place, under } from "./Menu";
import type { Ready } from "./shell";
import { Wordmark } from "./Wordmark";

export type Screen = "discover" | "applications" | "referrals" | "resume" | "usage" | "settings";
type Props = { shell: Ready; wide: boolean; open: Screen | undefined; row: string | undefined; jobs: number; applications: ApplicationsStore; live: LiveStore; waiting: number; spent: number | undefined; go: (screen: Screen) => void; track: (id: string) => void; watchScan: () => void };

/** Names the row of the scan where an application has its id. */
export const scanRow = "scan";

const looks = {
  top: { row: "min-h-[38px] text-14", icon: 18 },
  foot: { row: "min-h-9 text-13.5", icon: 17 },
} as const;

const groups = [
  { is: "needs", tone: "text-warnInk", isOpen: true },
  { is: "working", tone: "text-blueInk", isOpen: true },
  { is: "settled", tone: "text-ink3", isOpen: false },
] as const;

type Row = { card: ApplicationCard; now: Standing | undefined; page: LivePage | undefined; is: (typeof groups)[number]["is"] };
type More = Place & { id: string };

/** Each application that the user did not archive, those that the app works on now first. */
function rowsOf(shell: Ready, cards: readonly ApplicationCard[], pages: readonly LivePage[]): Row[] {
  const rows = cards.filter(({ is_archived }) => !is_archived).map((card): Row => {
    const now = standing(shell, card);
    const page = pages.find(({ application_id }) => application_id === card.id);
    return { card, now, page, is: card.is_settled ? "settled" : card.needs_user ? "needs" : "working" };
  });
  return rows.sort((one, other) => Number(isAtWork(other)) - Number(isAtWork(one)));
}

function isAtWork({ now }: Row): boolean {
  return now?.is === "going";
}

function RowMenu({ shell: { t }, store, more: { id, ...place }, company, close }: { shell: Ready; store: ApplicationsStore; more: More; company: string; close: () => void }) {
  const { unsettled } = useSyncExternalStore(store.subscribe, store.read);
  return (
    <Menu name={`${t("nav.more")}: ${company}`} place={place} close={close} items={[{ name: t("nav.settle"), tip: t("nav.settle_tip"), go: () => store.settle(id, true) }]}>
      {unsettled?.id === id && <Failure t={t} title={t("applications.failed.settle")} error={unsettled.error} />}
    </Menu>
  );
}

type Look = { wide: boolean; mark: ReactNode; name: string; says: string; tip: string; isLive: boolean; needs: boolean; isHere: boolean; open: () => void };

function RowLook({ wide, mark, name, says, tip, isLive, needs, isHere, open }: Look) {
  return (
    <button type="button" aria-label={tip} title={tip} aria-current={isHere ? "page" : undefined} onClick={open} className={`flex min-h-[46px] min-w-0 flex-1 items-center gap-2.5 rounded-[10px] px-2 py-[5px] text-start outline-offset-[-2px] ${isHere ? "bg-rowSel" : ""} ${wide ? "" : "justify-center"}`}>
      <span className={`relative shrink-0 ${isLive ? "at-work" : ""}`}>
        {mark}
        {needs && <span className="absolute -end-[3px] -top-[3px] size-[9px] rounded-full bg-active ring-2 ring-bg" />}
      </span>
      {wide && (
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="flex text-13 font-semibold">
            <bdi className="truncate">{name}</bdi>
          </span>
          <span className={`truncate text-11.5 ${needs ? "text-warnInk" : "text-ink3"}`}>{says}</span>
        </span>
      )}
    </button>
  );
}

function RowButton({ shell, wide, row: { card, now, page, is }, isHere, open }: { shell: Ready; wide: boolean; row: Row; isHere: boolean; open: () => void }) {
  const { t } = shell;
  const isTaken = page?.is_taken && card.run_wants === null;
  const says = isTaken ? t("live.taken") : rowLine(shell, card, now);
  const tip = `${card.company}: ${isTaken || now === undefined ? says : lineOf(now)}`;
  return <RowLook wide={wide} mark={<Avatar company={card.company} size="side" />} name={card.company} says={says} tip={tip} isLive={page !== undefined && !page.is_taken && card.run_wants === null} needs={is === "needs"} isHere={isHere} open={open} />;
}

/** The row of the newest scan. */
function ScanRow({ shell, wide, scan, pages, isHere, open }: { shell: Ready; wide: boolean; scan: ScanRun; pages: readonly LivePage[]; isHere: boolean; open: () => void }) {
  const [name, says] = [shell.t("scan.title"), scanLine(shell, scan)];
  const isLive = scan.end === null && pages.some(({ board }) => board !== null);
  return (
    <div className={`flex shrink-0 ${wide ? "mt-px" : ""}`}>
      <RowLook wide={wide} mark={<WorkMark icon="search" size="side" />} name={name} says={says} tip={`${name}: ${says}`} isLive={isLive} needs={false} isHere={isHere} open={open} />
    </div>
  );
}

function Rows({ shell, wide, row: shown, applications, live, track, watchScan }: Pick<Props, "shell" | "wide" | "row" | "applications" | "live" | "track" | "watchScan">) {
  const { t, settings } = shell;
  const { list } = useSyncExternalStore(applications.subscribe, applications.read);
  const { pages, scan } = useSyncExternalStore(live.subscribe, live.read);
  const [more, setMore] = useState<More>();
  const rows = rowsOf(shell, list.phase === "listed" ? list.cards : [], pages);
  const held = rows.find(({ card, is }) => card.id === more?.id && is !== "settled");
  if (more && !held) setMore(undefined);
  return (
    <div className="scroll-pane mt-2 -me-2.5 flex min-h-0 flex-1 flex-col gap-px border-t border-line pt-1">
      {groups.map(({ is, tone, isOpen }) => {
        const own = rows.filter((row) => row.is === is);
        const ran = scan !== null && is === (scan.end === null ? "working" : "settled") ? scan : undefined;
        if ((own.length === 0 && !ran) || (!wide && is === "settled")) return null;
        const isHere = own.some(({ card }) => card.id === shown) || (ran !== undefined && shown === scanRow);
        const buttons = own.map((row) => (
          <div key={row.card.id} className={`group/row relative flex shrink-0 ${wide ? "mt-px" : ""}`}>
            <RowButton shell={shell} wide={wide} row={row} isHere={row.card.id === shown} open={() => track(row.card.id)} />
            {wide && is !== "settled" && (
              <button
                type="button"
                aria-label={`${t("nav.more")}: ${row.card.company}`}
                title={t("nav.more")}
                aria-haspopup="dialog"
                onClick={({ currentTarget }) => setMore({ id: row.card.id, ...under(currentTarget) })}
                className={`absolute end-1.5 top-[9px] grid size-7 place-items-center rounded-lg bg-panel text-ink2 shadow-flat group-focus-within/row:opacity-100 group-hover/row:opacity-100 ${held?.card.id === row.card.id ? "" : "opacity-0"}`}
              >
                <Dots />
              </button>
            )}
          </div>
        ));
        if (ran) buttons.splice(own.filter(isAtWork).length, 0, <ScanRow key={scanRow} shell={shell} wide={wide} scan={ran} pages={pages} isHere={shown === scanRow} open={watchScan} />);
        if (!wide) return buttons;
        return (
          <details key={`${is} ${isHere}`} open={isOpen || isHere} className="group flex shrink-0 flex-col">
            <summary title={t(`nav.${is}_tip`)} className={`flex min-h-8 cursor-pointer list-none items-center gap-[7px] px-2 pt-1 text-12 font-bold outline-offset-[-2px] ${tone}`}>
              {t(`nav.${is}`)}
              <span className="font-semibold text-ink3">{count(settings.language, buttons.length)}</span>
              <span className="ms-auto -rotate-90 text-ink3 group-open:rotate-0 rtl:rotate-90 rtl:group-open:rotate-0">
                <Icon name="down" size={13} />
              </span>
            </summary>
            {buttons}
          </details>
        );
      })}
      {more && held && <RowMenu shell={shell} store={applications} more={more} company={held.card.company} close={() => setMore(undefined)} />}
    </div>
  );
}

export function Sidebar({ shell, wide, open, row, jobs, applications, live, waiting, spent, go, track, watchScan }: Props) {
  const { t, settings } = shell;
  const { list } = useSyncExternalStore(applications.subscribe, applications.read);
  const cards = list.phase === "listed" ? list.cards : [];
  const needs = needsUser(cards);

  function item(screen: Screen, icon: IconName, place: keyof typeof looks, holds = 0, line?: string) {
    const { row, icon: size } = looks[place];
    const words = t(`nav.${screen}`);
    const name = line === undefined ? words : `${words}: ${line}`;
    return (
      <button
        type="button"
        aria-label={name}
        aria-current={screen === open ? "page" : undefined}
        title={name}
        onClick={() => go(screen)}
        className={`flex w-full items-center gap-2.5 rounded-[10px] px-2.5 text-start ${row} ${
          screen === open ? "bg-navSel font-bold text-accText shadow-navSh" : "font-semibold text-ink2"
        } ${wide ? "justify-start" : "justify-center"}`}
      >
        <span className="relative">
          <Icon name={icon} size={size} />
          {!wide && place === "top" && line !== undefined && <span className="absolute -end-1.5 -top-1.5 size-2 rounded-full bg-active" />}
        </span>
        {wide && <span className="shrink-0">{words}</span>}
        {wide && line !== undefined && <span className="ms-auto min-w-0 text-end text-11.5 leading-1.3 font-medium text-ink3">{line}</span>}
        {wide && holds > 0 && <span className="ms-auto text-12 font-medium text-ink3">{count(settings.language, holds)}</span>}
      </button>
    );
  }

  return (
    <nav aria-label={t("nav.screens")} className="flex min-h-0 flex-col border-e border-line px-2.5 pt-3.5 pb-3">
      <div className={`flex min-h-11 items-center gap-1.5 px-1 ${wide ? "justify-start" : "justify-center"}`}>
        <Casey width={wide ? 52 : 44} />
        {wide && <Wordmark />}
      </div>
      <div className="mt-3 flex flex-col gap-0.5">
        {item("discover", "search", "top", jobs)}
        {item("applications", "briefcase", "top", inProgress(cards), wide || needs === 0 ? undefined : t("applications.needs.count", { number: count(settings.language, needs) }))}
        {item("referrals", "people", "top", waiting)}
        {item("resume", "doc", "top")}
      </div>
      <Rows shell={shell} wide={wide} row={row} applications={applications} live={live} track={track} watchScan={watchScan} />
      <div className="flex flex-col gap-0.5 border-t border-line pt-1.5">
        {item("usage", "chart", "foot", 0, spent === undefined ? undefined : t("nav.spent", { spend: cents(settings.language, spent) }))}
        {item("settings", "gear", "foot")}
      </div>
    </nav>
  );
}
