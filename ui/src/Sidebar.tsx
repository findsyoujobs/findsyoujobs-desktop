import { useState, useSyncExternalStore } from "react";
import type { ApplicationCard, LivePage } from "./api/types";
import { line as lineOf, needsUser, rowLine, type Standing, standing } from "./applications/needs";
import { type ApplicationsStore, inProgress } from "./applications/tracker";
import { Avatar } from "./Avatar";
import { Casey } from "./Casey";
import { Dialog } from "./Dialog";
import { count } from "./discover/words";
import { cents } from "./dollars";
import { Failure } from "./Failure";
import { Icon, type IconName } from "./icons";
import type { LiveStore } from "./live/store";
import type { Ready } from "./shell";
import { Wordmark } from "./Wordmark";

export type Screen = "discover" | "applications" | "referrals" | "resume" | "usage" | "settings";
type Props = { shell: Ready; wide: boolean; open: Screen | "live"; jobs: number; applications: ApplicationsStore; live: LiveStore; waiting: number; spent: number | undefined; go: (screen: Screen) => void; track: (id: string) => void };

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
type More = { id: string; top: number; insetInlineEnd: number };

/** Each application that the user did not archive, those that the app works on now first. */
function rowsOf(shell: Ready, cards: readonly ApplicationCard[], pages: readonly LivePage[]): Row[] {
  const rows = cards.filter(({ is_archived }) => !is_archived).map((card): Row => {
    const now = standing(shell, card);
    const page = pages.find(({ application_id }) => application_id === card.id);
    return { card, now, page, is: card.is_settled ? "settled" : card.needs_user ? "needs" : "working" };
  });
  const isAtWork = ({ now }: Row) => Number(now?.is === "going");
  return rows.sort((one, other) => isAtWork(other) - isAtWork(one));
}

function besideOf(button: HTMLElement): Omit<More, "id"> {
  const { x, y, width, height } = button.getBoundingClientRect();
  return { top: y + height + 4, insetInlineEnd: document.documentElement.dir === "rtl" ? x : innerWidth - x - width };
}

function RowMenu({ shell: { t }, store, more: { id, ...place }, company, close }: { shell: Ready; store: ApplicationsStore; more: More; company: string; close: () => void }) {
  const { unsettled } = useSyncExternalStore(store.subscribe, store.read);
  return (
    <Dialog name={`${t("nav.more")}: ${company}`} popover place={place} panel="absolute flex min-w-[170px] max-w-80 flex-col gap-1 rounded-[10px] p-1" close={close}>
      {unsettled?.id === id && <Failure t={t} title={t("applications.failed.settle")} error={unsettled.error} />}
      <button type="button" title={t("nav.settle_tip")} onClick={() => store.settle(id)} className="min-h-9 rounded-[7px] px-2.5 text-start text-13 font-semibold">
        {t("nav.settle")}
      </button>
    </Dialog>
  );
}

function RowButton({ shell, wide, row: { card, now, page, is }, open }: { shell: Ready; wide: boolean; row: Row; open: () => void }) {
  const { t } = shell;
  const says = page?.is_taken ? t("live.taken") : rowLine(shell, card, now);
  const tip = `${card.company}: ${page?.is_taken || now === undefined ? says : lineOf(now)}`;
  return (
    <button type="button" aria-label={tip} title={tip} onClick={open} className={`flex min-h-[46px] min-w-0 flex-1 items-center gap-2.5 rounded-[10px] px-2 py-[5px] text-start ${wide ? "" : "justify-center"}`}>
      <span className={`relative shrink-0 ${page !== undefined && !page.is_taken && card.run_wants === null ? "at-work" : ""}`}>
        <Avatar company={card.company} size="side" />
        {is === "needs" && <span className="absolute -end-[3px] -top-[3px] size-[9px] rounded-full bg-active ring-2 ring-bg" />}
      </span>
      {wide && (
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="flex text-13 font-semibold">
            <bdi className="truncate">{card.company}</bdi>
          </span>
          <span className={`truncate text-11.5 ${is === "needs" ? "text-warnInk" : "text-ink3"}`}>{says}</span>
        </span>
      )}
    </button>
  );
}

function Rows({ shell, wide, applications, live, track }: Pick<Props, "shell" | "wide" | "applications" | "live" | "track">) {
  const { t, settings } = shell;
  const { list } = useSyncExternalStore(applications.subscribe, applications.read);
  const { pages } = useSyncExternalStore(live.subscribe, live.read);
  const [more, setMore] = useState<More>();
  const rows = rowsOf(shell, list.phase === "listed" ? list.cards : [], pages);
  const held = rows.find(({ card, is }) => card.id === more?.id && is !== "settled");
  if (more && !held) setMore(undefined);
  return (
    <div className="scroll-pane mt-2 -me-2.5 flex min-h-0 flex-1 flex-col gap-px border-t border-line pt-1">
      {groups.map(({ is, tone, isOpen }) => {
        const own = rows.filter((row) => row.is === is);
        if (own.length === 0 || (!wide && is === "settled")) return null;
        const shown = own.map((row) => (
          <div key={row.card.id} className={`group/row relative flex shrink-0 ${wide ? "mt-px" : ""}`}>
            <RowButton shell={shell} wide={wide} row={row} open={() => track(row.card.id)} />
            {wide && is !== "settled" && (
              <button
                type="button"
                aria-label={`${t("nav.more")}: ${row.card.company}`}
                title={t("nav.more")}
                aria-haspopup="dialog"
                onClick={({ currentTarget }) => setMore({ id: row.card.id, ...besideOf(currentTarget) })}
                className={`absolute end-1.5 top-[9px] grid size-7 place-items-center rounded-lg bg-panel text-ink2 shadow-flat group-focus-within/row:opacity-100 group-hover/row:opacity-100 ${held?.card.id === row.card.id ? "" : "opacity-0"}`}
              >
                <span className="rotate-90">
                  <Icon name="more" size={14} />
                </span>
              </button>
            )}
          </div>
        ));
        if (!wide) return shown;
        return (
          <details key={is} open={isOpen} className="group flex shrink-0 flex-col">
            <summary title={t(`nav.${is}_tip`)} className={`flex min-h-8 cursor-pointer list-none items-center gap-[7px] px-2 pt-1 text-12 font-bold ${tone}`}>
              {t(`nav.${is}`)}
              <span className="font-semibold text-ink3">{count(settings.language, own.length)}</span>
              <span className="ms-auto -rotate-90 text-ink3 group-open:rotate-0 rtl:rotate-90 rtl:group-open:rotate-0">
                <Icon name="down" size={13} />
              </span>
            </summary>
            {shown}
          </details>
        );
      })}
      {more && held && <RowMenu shell={shell} store={applications} more={more} company={held.card.company} close={() => setMore(undefined)} />}
    </div>
  );
}

export function Sidebar({ shell, wide, open, jobs, applications, live, waiting, spent, go, track }: Props) {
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
      <Rows shell={shell} wide={wide} applications={applications} live={live} track={track} />
      <div className="flex flex-col gap-0.5 border-t border-line pt-1.5">
        {item("usage", "chart", "foot", 0, spent === undefined ? undefined : t("nav.spent", { spend: cents(settings.language, spent) }))}
        {item("settings", "gear", "foot")}
      </div>
    </nav>
  );
}
