import type { Level } from "../api/types";
import type { Translate } from "../i18n/i18n";
import { Menu } from "./Menu";

const levels: readonly Level[] = ["autopilot", "no_sending", "read_only"];

/** How far Casey goes by itself in 1 chat. */
export function LevelMenu({ t, level, pick, close }: { t: Translate; level: Level; pick: (level: Level) => void; close: () => void }) {
  return (
    <Menu name={t("casey.level_title")} foot={t("casey.level_foot")} close={close}>
      <div className="flex flex-col gap-1.5">
        {levels.map((each) => {
          const isOn = each === level;
          return (
            <button key={each} type="button" role="menuitemradio" aria-checked={isOn} onClick={() => pick(each)} className={`flex items-start gap-2.5 rounded-[11px] px-2.5 py-[9px] text-start ring-1 ${isOn ? "bg-accSoft ring-accText" : "ring-line"}`}>
              <span aria-hidden="true" className={`mt-px grid size-[17px] shrink-0 place-items-center rounded-full border-[1.5px] ${isOn ? "border-acc" : "border-ring"}`}>
                {isOn && <span className="size-[9px] rounded-full bg-acc" />}
              </span>
              <span className="min-w-0 flex-1">
                <span className={`block text-13 font-bold ${isOn ? "text-accText" : ""}`}>{t(`casey.level.${each}`)}</span>
                <span className="block text-12 leading-1.45 text-ink3">{t(`casey.level.${each}_line`)}</span>
              </span>
            </button>
          );
        })}
      </div>
    </Menu>
  );
}
