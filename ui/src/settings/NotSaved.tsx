import { countryName } from "../countries";
import { Failure } from "../Failure";
import { languages } from "../i18n/i18n";
import type { Change, Ready } from "../shell";

function names({ t, settings: { language, country, theme } }: Ready, change: Change): [wanted: string, kept: string | undefined] {
  if (change.language !== undefined) return [languages[change.language].name, languages[language].name];
  if (change.country !== undefined) return [countryName(language, change.country), country === null ? undefined : countryName(language, country)];
  return [t(`general.${change.theme ?? theme}`), t(`general.${theme}`)];
}

/** Which of General's settings did not save, and why. */
export function NotSaved({ shell }: { shell: Ready }) {
  const { t, unsaved } = shell;
  if (unsaved === undefined) return null;
  const { change, error, retry } = unsaved;
  const [value, kept] = names(shell, change);
  return (
    <Failure
      t={t}
      title={t("unsaved.title", { value })}
      holds={kept && t("unsaved.still", { value: kept })}
      error={error}
      again={t("unsaved.retry")}
      retry={retry}
    />
  );
}
