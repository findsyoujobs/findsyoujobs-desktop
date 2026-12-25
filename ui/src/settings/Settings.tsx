import { Failure } from "../Failure";
import { languages } from "../i18n/i18n";
import { Icon, type IconName } from "../icons";
import type { Ready, Unsaved } from "../shell";
import { About } from "./About";
import { AiModels } from "./AiModels";
import { General } from "./General";
import type { ModelsStore } from "./models";

export type Section = "general" | "models" | "about";

type Group = { title: string; items: readonly { section: Section; icon: IconName }[] };
type Props = { shell: Ready; models: ModelsStore; wide: boolean; section: Section; open: (section: Section) => void };

function Sections({ shell: { t, system }, section, open }: Omit<Props, "wide" | "models">) {
  const groups: readonly Group[] = [
    { title: t("settings.start_here"), items: [{ section: "general", icon: "gear" }, { section: "models", icon: "spark" }] },
    { title: t(`settings.computer.${system}`), items: [{ section: "about", icon: "info" }] },
  ];
  return (
    <nav aria-label={t("settings.sections")} className="min-h-0 overflow-y-auto border-e border-line bg-panel px-2.5 pt-[18px] pb-3">
      <h1 className="px-2 pb-2.5 text-[20px] font-extrabold tracking-[-0.02em]">{t("nav.settings")}</h1>
      {groups.map(({ title, items }) => (
        <div key={title}>
          <p className="px-2 pt-2.5 pb-1 text-[11px] font-bold tracking-[.09em] text-mute uppercase">{title}</p>
          <ul aria-label={title}>
            {items.map((item) => (
              <li key={item.section}>
                <button
                  type="button"
                  aria-current={item.section === section ? "page" : undefined}
                  onClick={() => open(item.section)}
                  className={`flex min-h-[34px] w-full items-center gap-[9px] rounded-[9px] px-[9px] text-start text-[13px] ${
                    item.section === section ? "bg-accSoft font-bold text-accText" : "font-semibold text-ink2"
                  }`}
                >
                  <Icon name={item.icon} size={16} />
                  {t(`settings.${item.section}`)}
                </button>
              </li>
            ))}
          </ul>
        </div>
      ))}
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

export function Settings({ shell, models, wide, section, open }: Props) {
  const { t, unsaved } = shell;
  const title = t(`settings.${section}`);
  return (
    <main className={`grid min-h-0 ${wide ? "grid-cols-[236px_minmax(0,1fr)]" : "grid-cols-[212px_minmax(0,1fr)]"}`}>
      <Sections shell={shell} section={section} open={open} />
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
          {section === "general" && <General shell={shell} />}
          {section === "models" && <AiModels shell={shell} store={models} />}
          {section === "about" && <About shell={shell} />}
        </div>
      </section>
    </main>
  );
}
