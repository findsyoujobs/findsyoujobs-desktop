import type { Language } from "../api/types";
import { byName } from "../countries";
import { languages } from "../i18n/i18n";
import { Segments } from "../Segments";
import { Select } from "../Select";
import type { Ready } from "../shell";
import { Card, Row } from "./Card";

const codes = Object.keys(languages) as Language[];

type PickProps<T> = { labelledBy: string; value: T; tall?: boolean; pick: (value: T) => void };

export function LanguageSelect({ labelledBy, value, tall, pick }: PickProps<Language>) {
  return (
    <Select labelledBy={labelledBy} value={value} tall={tall} pick={(picked) => pick(picked as Language)}>
      {codes.map((code) => (
        <option key={code} value={code} lang={code}>
          {languages[code].name}
        </option>
      ))}
    </Select>
  );
}

export function CountrySelect({ shell: { t, settings, countries }, describedBy, labelledBy, value, tall, pick }: PickProps<string> & { shell: Ready; describedBy?: string }) {
  return (
    <Select labelledBy={labelledBy} describedBy={describedBy} value={value} tall={tall} pick={pick}>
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
        <Segments
          name="theme"
          labelledBy="theme"
          value={picked.theme}
          segments={[
            { value: "light", words: t("general.light"), icon: "sun" },
            { value: "system", words: t("general.system"), icon: "gear" },
            { value: "dark", words: t("general.dark"), icon: "moon" },
          ]}
          pick={(theme) => void save({ theme })}
        />
      </Row>
    </Card>
  );
}
