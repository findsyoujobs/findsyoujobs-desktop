import { countryName } from "../countries";
import { count } from "../discover/words";
import { dollars } from "../dollars";
import { Failure } from "../Failure";
import { languages } from "../i18n/i18n";
import type { Change, Ready } from "../shell";

function names({ t, settings: { language, country, theme, ...kept } }: Ready, change: Change): [wanted: string, kept: string | undefined] {
  if (change.language !== undefined) return [languages[change.language].name, languages[language].name];
  if (change.country !== undefined) return [countryName(language, change.country), country === null ? undefined : countryName(language, country)];
  for (const [span, limit] of [["day", "spend_limit_day_usd"], ["month", "spend_limit_month_usd"]] as const) {
    const still = kept[limit];
    if (change[limit] !== undefined) return [t(`usage.limit.${span}`), still === null ? t("usage.no_limit") : dollars(language, still)];
  }
  if (change.scoring_cap !== undefined) return [t("models.at_once"), kept.scoring_cap === null ? t("usage.no_limit") : count(language, kept.scoring_cap)];
  if (change.extra_usage_allowed !== undefined) return [t("models.extra"), undefined];
  if (change.autopilot_apply !== undefined) return [t("general.submits"), undefined];
  if (change.autopilot_min_score !== undefined) return [t("general.min_score"), count(language, kept.autopilot_min_score)];
  return [t(`general.${change.theme ?? theme}`), t(`general.${theme}`)];
}

/** Which setting did not save, and why. */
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
