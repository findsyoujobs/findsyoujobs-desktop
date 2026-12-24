import type { Language, Theme } from "../api/types";
import { languages } from "../i18n/i18n";
import { Icon, type IconName } from "../icons";
import type { Ready } from "../shell";
import { Card, Row } from "./Card";

const codes = Object.keys(languages) as Language[];
const themes: readonly { theme: Theme; icon: IconName }[] = [
  { theme: "light", icon: "sun" },
  { theme: "system", icon: "gear" },
  { theme: "dark", icon: "moon" },
];
const pillUnder: Readonly<Record<Theme, string>> = {
  light: "translate-x-0",
  system: "translate-x-full rtl:-translate-x-full",
  dark: "translate-x-[200%] rtl:translate-x-[-200%]",
};

export function General({ shell: { t, picked, save } }: { shell: Ready }) {
  return (
    <Card>
      <Row title={t("general.language")} titleId="language">
        <div className="relative max-w-[300px]">
          <select
            aria-labelledby="language"
            value={picked.language}
            onChange={(event) => save({ language: codes[event.target.selectedIndex] })}
            className="h-[34px] w-full appearance-none rounded-[9px] bg-fill ps-3 pe-8 text-[13px] font-semibold"
          >
            {codes.map((code) => (
              <option key={code} value={code} lang={code}>
                {languages[code].name}
              </option>
            ))}
          </select>
          <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center text-ink3">
            <Icon name="down" size={15} />
          </span>
        </div>
      </Row>
      <Row title={t("general.theme")} titleId="theme">
        <div role="radiogroup" aria-labelledby="theme" className="relative grid grid-cols-3 rounded-[9px] bg-fill p-[3px]">
          <span
            className={`absolute inset-y-[3px] start-[3px] w-[calc((100%-6px)/3)] rounded-[7px] bg-segOn shadow-seg transition-transform duration-[.26s] ease-slide ${pillUnder[picked.theme]}`}
          />
          {themes.map(({ theme, icon }) => (
            <label
              key={theme}
              className={`relative flex items-center justify-center gap-1.5 rounded-[7px] px-3 py-1.5 text-[12.5px] font-semibold outline-offset-2 outline-acc has-focus:outline-2 ${
                theme === picked.theme ? "text-ink" : "text-ink2"
              }`}
            >
              <input
                type="radio"
                name="theme"
                value={theme}
                checked={theme === picked.theme}
                onChange={() => save({ theme })}
                className="absolute inset-0 appearance-none outline-none"
              />
              <Icon name={icon} size={14} />
              {t(`general.${theme}`)}
            </label>
          ))}
        </div>
      </Row>
    </Card>
  );
}
