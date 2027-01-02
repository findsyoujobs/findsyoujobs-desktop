import { useSyncExternalStore } from "react";
import type { ApplicationsStore } from "../applications/tracker";
import { WorkMark } from "../Avatar";
import type { ChatsStore } from "../casey/chats";
import { boardName, count } from "../discover/words";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { ToCasey } from "./Foot";
import { Fields, Pane, StepRow, tool } from "./RowView";
import { scanSteps, tally } from "./scan";
import type { LiveStore } from "./store";

/** The newest scan: its steps on one side, and the job board that it reads on the other. The user watches it, and nothing here asks them anything. */
export function ScanView({ shell, live, applications, chats, wide, close }: { shell: Ready; live: LiveStore; applications: ApplicationsStore; chats: ChatsStore; wide: boolean; close: () => void }) {
  const { t, settings: { language } } = shell;
  const { scan, pages, drawn, failed } = useSyncExternalStore(live.subscribe, live.read);
  if (scan === null) return null;
  const steps = scanSteps(shell, scan);
  const isOver = scan.end !== null;
  const reads = isOver ? [] : scan.boards.filter(({ state }) => state === "now");
  const open = reads.flatMap(({ url }) => pages.filter(({ board }) => board === url));
  const page = open.find(({ url }) => url !== "about:blank");
  const isOfCompanies = !isOver && scan.companies.over < scan.companies.total;
  const kinds = scan.companies.kinds.map(({ source, new_jobs }) => ({ section: "", label: boardName(source), answer: t("scan.new", { number: count(language, new_jobs) }) }));
  return (
    <main className="flex min-h-0 min-w-0 flex-col">
      <header className="flex h-16 shrink-0 items-center gap-2 border-b border-line px-4">
        <WorkMark icon="search" size="live" />
        <div className="ms-1 min-w-0 flex-1">
          <h1 className="truncate text-18 font-extrabold tracking-panel">{t("scan.title")}</h1>
          <p className="truncate text-12.5 text-ink3">{t(isOver ? "scan.new_jobs" : "scan.so_far", { number: count(language, tally(scan).newJobs) })}</p>
        </div>
        <button type="button" aria-label={t("applications.detail.close")} title={t("applications.detail.close")} onClick={close} className={tool}><Icon name="x" size={16} /></button>
      </header>
      <div className={`grid min-h-0 flex-1 ${wide ? "grid-cols-[372px_minmax(0,1fr)]" : "grid-cols-[320px_minmax(0,1fr)]"}`}>
        <section aria-label={t("applications.history.title")} className="flex min-h-0 flex-col border-e border-line">
          <div tabIndex={0} role="group" aria-label={t("applications.history.title")} className="scroll-pane min-h-0 flex-1 ps-4 pe-1.5 pt-4 pb-2 outline-offset-[-2px]">
            <ol>
              {steps.map((step, at) => (
                <StepRow key={step.says} shell={shell} step={step} next={steps[at + 1]}>
                  {step.says === t("scan.companies") && kinds.length > 0 && <Fields fields={kinds} />}
                </StepRow>
              ))}
            </ol>
          </div>
          <div className="shrink-0 px-4 pt-2.5 pb-3.5">
            <ToCasey shell={shell} chats={chats} sees={{ screen: "discover", application_id: null, job_id: null }} asks={t("scan.ask")} />
          </div>
        </section>
        <Pane shell={shell} live={live} applications={applications} page={page} isOpening={page === undefined && open.length > 0} nothing={t(isOfCompanies ? "scan.no_browser" : "live.nothing")} state={{ scan, drawn, failed }} />
      </div>
    </main>
  );
}
