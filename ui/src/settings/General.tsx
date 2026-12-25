import type { Language, Theme } from "../api/types";
import { byName } from "../countries";
import { languages } from "../i18n/i18n";
import { Icon, type IconName } from "../icons";
import { Select } from "../Select";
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

type PickProps<T> = { labelledBy: string; value: T; pick: (value: T) => void };

export function LanguageSelect({ labelledBy, value, pick }: PickProps<Language>) {
  return (
    <Select labelledBy={labelledBy} value={value} pick={(picked) => pick(picked as Language)}>
      {codes.map((code) => (
        <option key={code} value={code} lang={code}>
          {languages[code].name}
        </option>
      ))}
    </Select>
  );
}

export function CountrySelect({ shell: { t, settings, countries }, describedBy, labelledBy, value, pick }: PickProps<string> & { shell: Ready; describedBy?: string }) {
  return (
    <Select labelledBy={labelledBy} describedBy={describedBy} value={value} pick={pick}>
      {value === "" && (
        <option value="" disabled>
          {t("general.pick_country")}
        </option>
      )}
      {byName(settings.language, countries).map(({ code, name }) => (
        <option key={code} value={code}>
          {name}
        </option>
      ))}
    </Select>
  );
}

export function General({ shell }: { shell: Ready }) {
  const { t, picked, save } = shell;
  return (
    <Card>
      <Row title={t("general.language")} titleId="language">
        <div className="w-[300px] max-w-full">
          <LanguageSelect labelledBy="language" value={picked.language} pick={(language) => void save({ language })} />
        </div>
      </Row>
      <Row title={t("general.country")} titleId="country">
        <div className="w-[300px] max-w-full">
          <CountrySelect shell={shell} labelledBy="country" value={picked.country ?? ""} pick={(country) => void save({ country })} />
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
                onChange={() => void save({ theme })}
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
