import { Casey } from "./Casey";
import { Icon, type IconName } from "./icons";
import type { Ready } from "./shell";

type Screen = "applications" | "resume" | "settings";
type Props = { shell: Ready; wide: boolean; open: Screen; go: (screen: Screen) => void; applications: number };

export function Sidebar({ shell: { t, settings }, wide, open, go, applications }: Props) {
  function item(screen: Screen, icon: IconName, size: string, iconSize: number, count = 0) {
    const name = t(`nav.${screen}`);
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
        {wide && name}
        {wide && count > 0 && <span className="ms-auto text-[12px] font-medium text-ink3">{new Intl.NumberFormat(settings.language).format(count)}</span>}
      </button>
    );
  }

  return (
    <nav aria-label={t("nav.screens")} className="flex min-h-0 flex-col border-e border-line px-2.5 pt-3.5 pb-3">
      <div className={`flex min-h-11 items-center gap-1.5 px-1 ${wide ? "justify-start" : "justify-center"}`}>
        <Casey width={wide ? 52 : 44} />
        {wide && (
          <span dir="ltr" className="font-wordmark text-[17px] font-semibold whitespace-nowrap">
            finds you jobs<span className="text-accText">.</span>
          </span>
        )}
      </div>
      <div className="mt-3 flex flex-col gap-0.5">
        {item("applications", "briefcase", "min-h-10 text-[14px]", 18, applications)}
        {item("resume", "doc", "min-h-10 text-[14px]", 18)}
      </div>
      <div className="mt-auto border-t border-line pt-1">{item("settings", "gear", "min-h-[38px] text-[13.5px]", 17)}</div>
    </nav>
  );
}
