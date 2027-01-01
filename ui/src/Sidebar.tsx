import type { ApplicationCard } from "./api/types";
import { line as lineOf, standing } from "./applications/needs";
import { inProgress } from "./applications/tracker";
import { Casey } from "./Casey";
import { count } from "./discover/words";
import { cents } from "./dollars";
import { Icon, type IconName } from "./icons";
import type { Ready } from "./shell";
import { Wordmark } from "./Wordmark";

export type Screen = "discover" | "applications" | "referrals" | "resume" | "activity" | "usage" | "settings";
type Props = { shell: Ready; wide: boolean; open: Screen | "live"; jobs: number; cards: readonly ApplicationCard[]; waiting: number; spent: number | undefined; go: (screen: Screen) => void; track: (id: string) => void };

const looks = {
  top: { row: "min-h-10 text-14", weight: "font-medium", icon: 18 },
  foot: { row: "min-h-[38px] text-13.5", weight: "font-semibold", icon: 17 },
} as const;

export function Sidebar({ shell, wide, open, jobs, cards, waiting, spent, go, track }: Props) {
  const { t, settings } = shell;
  const work = cards.flatMap((card) => {
    const now = standing(shell, card);
    return now === undefined || now.is === "stopped" ? [] : [{ card, now, waits: now.is === "needs_user" }];
  });
  work.sort((one, other) => Number(other.waits) - Number(one.waits));
  const needs = work.filter(({ waits }) => waits).length;
  const needsLine = needs === 0 ? undefined : t("applications.needs.count", { number: count(settings.language, needs) });
  const working = `${t("nav.working")}: ${count(settings.language, work.length)}`;
  const runs = needsLine === undefined ? working : `${working}. ${needsLine}`;

  function item(screen: Screen, icon: IconName, place: keyof typeof looks, holds = 0, line?: string) {
    const { row, weight, icon: size } = looks[place];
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
          screen === open ? "bg-navSel font-bold text-accText shadow-navSh" : `${weight} text-ink2`
        } ${wide ? "justify-start" : "justify-center"}`}
      >
        <Icon name={icon} size={size} />
        {wide && (
          <span className={`flex flex-col ${place === "foot" ? "shrink-0" : ""}`}>
            {words}
            {place === "top" && line !== undefined && <span className="text-11.5 font-bold text-warnInk">{line}</span>}
          </span>
        )}
        {wide && place === "foot" && line !== undefined && <span className="ms-auto min-w-0 text-end text-11.5 leading-1.3 font-medium text-ink3">{line}</span>}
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
        {item("applications", "briefcase", "top", inProgress(cards), needsLine)}
        {item("referrals", "people", "top", waiting)}
        {item("resume", "doc", "top")}
        {item("activity", "activity", "top")}
      </div>
      {wide && work.length > 0 && (
        <details open className="scroll-pane mt-auto -me-2.5 min-h-0 pt-3">
          <summary className="flex min-h-[30px] cursor-pointer list-none items-center gap-1.5 px-2.5 text-11 font-bold tracking-label text-accText uppercase">
            {t("nav.working")}
            <span className="text-ink3">{count(settings.language, work.length)}</span>
            <span className="ms-auto">
              <Icon name="down" size={13} />
            </span>
          </summary>
          {work.map(({ card, now, waits }) => (
            <button
              key={card.id}
              type="button"
              aria-label={`${card.company}: ${lineOf(now)}`}
              title={`${card.company}: ${lineOf(now)}`}
              onClick={() => track(card.id)}
              className="flex w-full items-start gap-2 rounded-[10px] px-2.5 py-1.5 text-start"
            >
              <span className={`mt-0.5 ${waits ? "text-warnInk" : "text-accText"}`}>
                <Icon name={waits ? "alert" : "refresh"} size={15} />
              </span>
              <span className="flex min-w-0 flex-1 flex-col items-start">
                <span dir="auto" className="w-full truncate text-13 font-semibold">
                  {card.company}
                </span>
                <span className="text-11.5 leading-1.4 text-ink3">{now.says}</span>
                {now.act !== undefined && <span className="mt-1 rounded-full bg-warnSoft px-2 py-0.5 text-10.5 font-bold text-warnInk">{now.act}</span>}
              </span>
            </button>
          ))}
        </details>
      )}
      {!wide && work.length > 0 && (
        <button type="button" aria-label={runs} title={runs} onClick={() => go("applications")} className="relative mt-auto grid min-h-10 place-items-center rounded-[10px] text-ink2">
          <Icon name="inbox" size={18} />
          <span className={`absolute end-2.5 top-2 size-2 rounded-full ${needs > 0 ? "bg-active" : "bg-acc"}`} />
        </button>
      )}
      <div className={`flex flex-col gap-0.5 border-t border-line pt-1 ${work.length > 0 ? "mt-1" : "mt-auto"}`}>
        {item("usage", "chart", "foot", 0, spent === undefined ? undefined : t("nav.spent", { spend: cents(settings.language, spent) }))}
        {item("settings", "gear", "foot")}
      </div>
    </nav>
  );
}
