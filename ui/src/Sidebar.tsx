import { Casey } from "./Casey";
import type { Translate } from "./i18n/i18n";
import { Icon } from "./icons";

type Props = { t: Translate; wide: boolean; openSettings: () => void };

export function Sidebar({ t, wide, openSettings }: Props) {
  const settings = t("nav.settings");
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
      <div className="mt-auto border-t border-line pt-1">
        <button
          type="button"
          aria-label={settings}
          aria-current="page"
          title={settings}
          onClick={openSettings}
          className={`flex min-h-[38px] w-full items-center gap-2.5 rounded-[10px] bg-navSel px-2.5 text-start text-[13.5px] font-bold text-accText shadow-navSh ${wide ? "justify-start" : "justify-center"}`}
        >
          <Icon name="gear" size={17} />
          {wide && settings}
        </button>
      </div>
    </nav>
  );
}
