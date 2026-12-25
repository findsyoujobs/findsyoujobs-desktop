import type { ReactNode } from "react";
import { CoreError } from "../api/client";
import type { Duplicate, ErrorCode, Job, Missing } from "../api/types";
import { Failure } from "../Failure";
import { Icon, type IconName } from "../icons";
import type { Ready } from "../shell";
import { Avatar } from "../Avatar";
import { Fit, type Setting } from "./Fit";
import { Ring } from "./Score";
import type { DiscoverStore, Failed } from "./store";
import { ago, boardName, moment, payWords, place } from "./words";

const quiet = "flex min-h-[38px] shrink-0 items-center gap-2 rounded-[10px] bg-fill px-3.5 text-[13.5px] font-semibold";
const small = "min-h-[31px] shrink-0 rounded-[9px] bg-panel px-3 text-[12.5px] font-semibold shadow-flat";

type Props = { shell: Ready; store: DiscoverStore; job: Job };

export function State({ icon, title, line, children }: { icon: IconName; title: string; line: string; children?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-xl bg-fill px-4 py-3">
      <Icon name={icon} size={17} />
      <p className="min-w-0 flex-[1_1_240px] text-[13px] leading-[1.5]">
        <strong className="font-extrabold">{title}</strong> {line}
      </p>
      {children}
    </div>
  );
}

function Twin({ shell: { t, settings }, store, job, twin }: Props & { twin: Duplicate }) {
  const { language } = settings;
  const percent = new Intl.NumberFormat(language, { style: "percent" }).format(twin.same_percent / 100);
  const { company } = twin;
  const line = twin.is_tracked
    ? t("discover.duplicate.tracked", { company, percent })
    : t("discover.duplicate.line", { company, board: boardName(twin.source), when: ago(language, twin.found_at, "long"), percent });
  return (
    <State icon="link" title={t("discover.duplicate.title")} line={line}>
      {!twin.is_tracked && (
        <button type="button" onClick={() => store.select(twin.id)} className={small}>
          {t("discover.duplicate.other")}
        </button>
      )}
      <button type="button" onClick={() => store.different(job.id, twin.id)} className={small}>
        {t("discover.duplicate.different")}
      </button>
    </State>
  );
}

function States(props: Props) {
  const { shell, store, job } = props;
  const { t, settings } = shell;
  return (
    <>
      {job.trashed_at !== null && (
        <State icon="trash" title={t("discover.trashed.title")} line={t("discover.trashed.line", { when: moment(settings.language, job.trashed_at) })}>
          <button type="button" onClick={() => store.restore(job.id)} className={small}>
            {t("discover.trashed.restore")}
          </button>
        </State>
      )}
      {job.closed_at !== null && (
        <State
          icon="clock"
          title={t("discover.closed.title")}
          line={t("discover.closed.line", { when: moment(settings.language, job.closed_at), board: boardName(job.source) })}
        />
      )}
      {job.duplicates.map((twin) => (
        <Twin key={twin.id} {...props} twin={twin} />
      ))}
    </>
  );
}

type Block = { list: boolean; lines: string[] };

function blocksOf(text: string): Block[] {
  const blocks: Block[] = [];
  for (const line of text.split("\n").filter((each) => each.trim() !== "")) {
    const list = line.startsWith("- ");
    const last = blocks.at(-1);
    if (list && last?.list) last.lines.push(line.slice(2));
    else blocks.push({ list, lines: [list ? line.slice(2) : line] });
  }
  return blocks;
}

function Posting({ shell: { t, settings }, job }: Props) {
  const facts = { board: boardName(job.source), when: job.last_seen_at === null ? "" : moment(settings.language, job.last_seen_at) };
  return (
    <section aria-label={t("discover.posting")} className="flex max-w-[680px] flex-col gap-3">
      <h3 className="text-[15px] font-extrabold">{t("discover.posting")}</h3>
      <div dir="auto" className="flex flex-col gap-3 text-[14.5px] leading-[1.6] font-normal wrap-anywhere">
        {blocksOf(job.description).map(({ list, lines }, at) =>
          list ? (
            <ul key={at} className="list-disc space-y-1 ps-5">
              {lines.map((line, index) => (
                <li key={index}>{line}</li>
              ))}
            </ul>
          ) : (
            <p key={at}>{lines}</p>
          ),
        )}
      </div>
      <p className="text-[12.5px] text-ink3">{job.last_seen_at === null ? t("discover.on", facts) : t("discover.read", facts)}</p>
    </section>
  );
}

const shownHere = ["open", "trash", "restore", "different"] as const;

const needs: Partial<Record<ErrorCode, Setting>> = { no_resume: "resume", resume_flat: "resume", no_model: "models" };

/** Why Apply now did nothing, with the way to what it needs. */
function NotApplied({ shell: { t }, error, set }: { shell: Ready; error: unknown; set: (setting: Setting) => void }) {
  const setting = error instanceof CoreError ? needs[error.code] : undefined;
  return (
    <Failure
      t={t}
      title={t("discover.failed.apply")}
      error={error}
      again={setting && t(setting === "resume" ? "discover.score.add_resume" : "discover.score.add_model")}
      retry={setting && (() => set(setting))}
    />
  );
}

export function JobDetail(props: Props & { failed: Failed | undefined; missing: Missing | null; set: (setting: Setting) => void }) {
  const { shell, store, job, failed, missing, set } = props;
  const { t, settings } = shell;
  const { language } = settings;
  const { url } = job;
  const act = shownHere.find((name) => name === failed?.act);
  const board = boardName(job.source);
  return (
    <article aria-label={job.title} className="flex max-w-[860px] flex-col gap-4">
      <div className="flex items-start gap-4">
        <Avatar company={job.company} size="header" />
        <div dir="auto" className="min-w-0 flex-1">
          <h2 className="text-[24px] leading-[1.2] font-extrabold tracking-[-0.02em] wrap-anywhere">{job.title}</h2>
          <p className="mt-1 text-[14px] text-ink2 wrap-anywhere">{place(t, job.company, job.location, job.workplace)}</p>
        </div>
        {job.fit !== null && <Ring shell={shell} score={job.fit.score} />}
      </div>
      <p className="text-[13px] text-ink3">
        {job.posted_at === null ? t("discover.on", { board }) : t("discover.posted", { when: ago(language, job.posted_at, "long"), board })}
      </p>
      {job.pay !== null && (
        <p title={job.pay.text} className="flex items-center gap-2 text-[14px] font-semibold wrap-anywhere">
          <Icon name="money" size={17} />
          {payWords(t, language, job.pay)}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        {job.closed_at === null && job.trashed_at === null && !job.is_tracked && (
          <button type="button" title={t("discover.apply_tip")} onClick={() => store.apply(job.id)} className="flex min-h-[38px] shrink-0 items-center gap-2 rounded-[10px] bg-acc px-4 text-[13.5px] font-bold text-white">
            {t("discover.apply")}
          </button>
        )}
        {url !== null && (
          <button type="button" title={t("discover.open_tip")} onClick={() => store.openPosting(url)} className={quiet}>
            <Icon name="external" size={16} />
            {t("discover.open")}
          </button>
        )}
        {job.trashed_at === null && (
          <button type="button" onClick={() => store.trash(job.id)} className={quiet}>
            <Icon name="trash" size={16} />
            {t("discover.trash")}
          </button>
        )}
      </div>
      {act !== undefined && <Failure t={t} title={t(`discover.failed.${act}`)} error={failed?.error} />}
      {failed?.act === "apply" && <NotApplied shell={shell} error={failed.error} set={set} />}
      <States shell={shell} store={store} job={job} />
      <Fit shell={shell} store={store} job={job} missing={missing} failed={failed} />
      <Posting shell={shell} store={store} job={job} />
    </article>
  );
}
