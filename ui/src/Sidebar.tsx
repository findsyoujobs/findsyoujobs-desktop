import { Casey } from "./Casey";
import { count } from "./discover/words";
import { dollars } from "./dollars";
import { Icon, type IconName } from "./icons";
import type { Ready } from "./shell";
import { Wordmark } from "./Wordmark";

export type Screen = "discover" | "applications" | "referrals" | "resume" | "usage" | "settings";
type Props = { shell: Ready; wide: boolean; open: Screen | "live"; jobs: number; applications: number; replies: number; spent: number | undefined; go: (screen: Screen) => void };

const looks = {
  top: { row: "min-h-10 text-14", weight: "font-medium", icon: 18 },
  foot: { row: "min-h-[38px] text-13.5", weight: "font-semibold", icon: 17 },
} as const;

export function Sidebar({ shell: { t, settings }, wide, open, jobs, applications, replies, spent, go }: Props) {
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
        {wide && words}
        {wide && line !== undefined && <span className="ms-auto min-w-0 truncate text-11.5 font-medium text-ink3">{line}</span>}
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
        {item("applications", "briefcase", "top", applications)}
        {item("referrals", "people", "top", replies)}
        {item("resume", "doc", "top")}
      </div>
      <div className="mt-auto flex flex-col gap-0.5 border-t border-line pt-1">
        {item("usage", "chart", "foot", 0, spent === undefined ? undefined : t("nav.spent", { spend: dollars(settings.language, spent) }))}
        {item("settings", "gear", "foot")}
      </div>
    </nav>
  );
}
