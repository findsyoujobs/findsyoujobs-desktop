import { Casey } from "./Casey";
import { count } from "./discover/words";
import { dollars } from "./dollars";
import { Icon, type IconName } from "./icons";
import type { Ready } from "./shell";
import { Wordmark } from "./Wordmark";

export type Screen = "discover" | "applications" | "resume" | "usage" | "settings";
type Props = { shell: Ready; wide: boolean; open: Screen | "live"; jobs: number; applications: number; spent: number | undefined; go: (screen: Screen) => void };

export function Sidebar({ shell: { t, settings }, wide, open, jobs, applications, spent, go }: Props) {
  function item(screen: Screen, icon: IconName, size: string, iconSize: number, holds = 0, line?: string) {
    const words = t(`nav.${screen}`);
    const name = line === undefined ? words : `${words}: ${line}`;
    return (
      <button
        type="button"
        aria-label={name}
        aria-current={screen === open ? "page" : undefined}
        title={name}
        onClick={() => go(screen)}
        className={`flex w-full items-center gap-2.5 rounded-[10px] px-2.5 text-start ${size} ${
          screen === open ? "bg-navSel font-bold text-accText shadow-navSh" : "font-medium text-ink2"
        } ${wide ? "justify-start" : "justify-center"}`}
      >
        <Icon name={icon} size={iconSize} />
        {wide && (
          <span className="flex flex-col">
            {words}
            {line !== undefined && <span className="text-[11.5px] font-medium text-ink3">{line}</span>}
          </span>
        )}
        {wide && holds > 0 && <span className="ms-auto text-[12px] font-medium text-ink3">{count(settings.language, holds)}</span>}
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
        {item("discover", "search", "min-h-10 text-[14px]", 18, jobs)}
        {item("applications", "briefcase", "min-h-10 text-[14px]", 18, applications)}
        {item("resume", "doc", "min-h-10 text-[14px]", 18)}
      </div>
      <div className="mt-auto flex flex-col gap-0.5 border-t border-line pt-1">
        {item("usage", "chart", "min-h-[38px] text-[13.5px]", 17, 0, spent === undefined ? undefined : t("nav.spent", { spend: dollars(settings.language, spent) }))}
        {item("settings", "gear", "min-h-[38px] text-[13.5px]", 17)}
      </div>
    </nav>
  );
}
