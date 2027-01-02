import { useSyncExternalStore } from "react";
import { Details } from "../applicant/Details";
import type { ApplicantStore } from "../applicant/store";
import type { DiscoverStore } from "../discover/store";
import type { ApplicationsStore } from "../applications/tracker";
import { Icon, type IconName } from "../icons";
import type { ReferralsStore } from "../referrals/store";
import type { Ready } from "../shell";
import type { UsageStore } from "../usage/store";
import { JobBoards } from "../wanted/JobBoards";
import { Schedule } from "../wanted/Schedule";
import { Wanted } from "../wanted/Wanted";
import type { WantedStore } from "../wanted/store";
import { About } from "./About";
import { AiModels } from "./AiModels";
import { Applying } from "./Applying";
import { foot } from "./controls";
import { General } from "./General";
import { Mailbox } from "./Mailbox";
import type { MailboxStore } from "./mail";
import type { ModelsStore } from "./models";
import { NotSaved } from "./NotSaved";
import { Referrals } from "./Referrals";

export type Section = "general" | "models" | "wanted" | "applying" | "applicant" | "mailbox" | "asks" | "about";

type Group = { title: string; items: readonly { section: Section; icon: IconName }[] };
type Props = { shell: Ready; discover: DiscoverStore; applicant: ApplicantStore; models: ModelsStore; wanted: WantedStore; mailbox: MailboxStore; applications: ApplicationsStore; usage: UsageStore; referrals: ReferralsStore; wide: boolean; section: Section; open: (section: Section) => void };

function Sections({ shell: { t, system }, section, open }: Pick<Props, "shell" | "section" | "open">) {
  const groups: readonly Group[] = [
    { title: t("settings.start_here"), items: [{ section: "general", icon: "gear" }, { section: "models", icon: "spark" }] },
    { title: t("settings.job_search"), items: [{ section: "wanted", icon: "search" }, { section: "applying", icon: "briefcase" }, { section: "applicant", icon: "people" }, { section: "asks", icon: "people" }, { section: "mailbox", icon: "mail" }] },
    { title: t(`settings.computer.${system}`), items: [{ section: "about", icon: "info" }] },
  ];
  return (
    <nav aria-label={t("settings.sections")} className="scroll-pane min-h-0 border-e border-line bg-panel ps-2.5 pt-[18px] pb-3">
      <h1 className="px-2 pb-2.5 text-20 font-extrabold tracking-title">{t("nav.settings")}</h1>
      {groups.map(({ title, items }) => (
        <div key={title}>
          <p className="px-2 pt-2.5 pb-1 text-11 font-bold tracking-group text-mute uppercase">{title}</p>
          <ul aria-label={title}>
            {items.map((item) => (
              <li key={item.section}>
                <button
                  type="button"
                  aria-current={item.section === section ? "page" : undefined}
                  onClick={() => open(item.section)}
                  className={`flex min-h-[34px] w-full items-center gap-[9px] rounded-[9px] px-[9px] text-start text-13 outline-offset-[-2px] ${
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

export function Settings({ shell, discover, applicant, models, wanted, mailbox, applications, usage, referrals, wide, section, open }: Props) {
  const { t, unsaved } = shell;
  const title = t(`settings.${section}`);
  const details = useSyncExternalStore(applicant.subscribe, applicant.read);
  const holdsUnsaved = section === "applicant" && details.phase === "known" && (details.unsaved !== undefined || details.refused.size > 0);
  return (
    <main className={`grid min-h-0 ${wide ? "grid-cols-[236px_minmax(0,1fr)]" : "grid-cols-[212px_minmax(0,1fr)]"}`}>
      <Sections shell={shell} section={section} open={open} />
      <section aria-label={title} className="flex min-h-0 flex-col">
        <div className="flex items-start justify-between gap-4 px-7 pt-[18px]">
          <h2 className="text-26 font-extrabold tracking-title">{title}</h2>
          {section !== "about" && !unsaved && !holdsUnsaved && (
            <p className="flex items-center gap-1.5 rounded-full bg-goodSoft px-[11px] py-[5px] text-11.5 font-bold text-goodInk">
              <Icon name="check" size={13} />
              {t("settings.saved")}
            </p>
          )}
        </div>
        <div className="flex min-h-0 max-w-[776px] flex-1 scroll-pane flex-col gap-4 ps-7 pe-[18px] pt-4 pb-casey">
          <NotSaved shell={shell} />
          {section === "general" && <General shell={shell} />}
          {section === "models" && <AiModels shell={shell} store={models} usage={usage} />}
          {section === "wanted" && (
            <>
              <Wanted shell={shell} store={wanted} models={models} fix={() => open("models")} />
              <JobBoards shell={shell} discover={discover} />
              <Schedule shell={shell} store={wanted} discover={discover} />
              <p className={foot}>{t("wanted.next_scan")}</p>
            </>
          )}
          {section === "applying" && <Applying shell={shell} store={applications} />}
          {section === "applicant" && <Details shell={shell} store={applicant} />}
          {section === "mailbox" && <Mailbox shell={shell} store={mailbox} models={models} applications={applications} />}
          {section === "asks" && <Referrals shell={shell} store={referrals} />}
          {section === "about" && <About shell={shell} />}
        </div>
      </section>
    </main>
  );
}
