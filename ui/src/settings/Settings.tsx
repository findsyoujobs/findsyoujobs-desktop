import { Failure } from "../Failure";
import { languages, type Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { Ready, Unsaved } from "../shell";
import { General } from "./General";

function Sections({ t }: { t: Translate }) {
  const title = t("settings.start_here");
  return (
    <nav aria-label={t("settings.sections")} className="min-h-0 overflow-y-auto border-e border-line bg-panel px-2.5 pt-[18px] pb-3">
      <h1 className="px-2 pb-2.5 text-[20px] font-extrabold tracking-[-0.02em]">{t("nav.settings")}</h1>
      <p className="px-2 pt-2.5 pb-1 text-[11px] font-bold tracking-[.09em] text-mute uppercase">{title}</p>
      <ul aria-label={title}>
        <li>
          <button
            type="button"
            aria-current="page"
            className="flex min-h-[34px] w-full items-center gap-[9px] rounded-[9px] bg-accSoft px-[9px] text-start text-[13px] font-bold text-accText"
          >
            <Icon name="gear" size={16} />
            {t("settings.general")}
          </button>
        </li>
      </ul>
    </nav>
  );
}

function NotSaved({ shell: { t, settings }, unsaved: { change, error, retry } }: { shell: Ready; unsaved: Unsaved }) {
  const [wanted, kept] =
    change.language === undefined
      ? [t(`general.${change.theme ?? settings.theme}`), t(`general.${settings.theme}`)]
      : [languages[change.language].name, languages[settings.language].name];
  return (
    <Failure
      t={t}
      title={t("unsaved.title", { value: wanted })}
      holds={t("unsaved.still", { value: kept })}
      error={error}
      again={t("unsaved.retry")}
      retry={retry}
    />
  );
}

export function Settings({ shell, wide }: { shell: Ready; wide: boolean }) {
  const { t, unsaved } = shell;
  const title = t("settings.general");
  return (
    <main className={`grid min-h-0 ${wide ? "grid-cols-[236px_minmax(0,1fr)]" : "grid-cols-[212px_minmax(0,1fr)]"}`}>
      <Sections t={t} />
      <section aria-label={title} className="flex min-h-0 flex-col">
        <div className="flex items-start justify-between gap-4 px-7 pt-[18px]">
          <h2 className="text-[26px] font-extrabold tracking-[-0.02em]">{title}</h2>
          {!unsaved && (
            <p className="flex items-center gap-1.5 rounded-full bg-goodSoft px-[11px] py-[5px] text-[11.5px] font-bold text-goodInk">
              <Icon name="check" size={13} />
              {t("settings.saved")}
            </p>
          )}
        </div>
        <div className="flex min-h-0 max-w-[776px] flex-1 flex-col gap-4 overflow-y-auto px-7 pt-4 pb-[26px]">
          {unsaved && <NotSaved shell={shell} unsaved={unsaved} />}
          <General shell={shell} />
        </div>
      </section>
    </main>
  );
}
