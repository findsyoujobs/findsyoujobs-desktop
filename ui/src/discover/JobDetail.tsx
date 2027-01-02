import { type ReactNode, useState, useSyncExternalStore } from "react";
import type { ApplicationsStore } from "../applications/tracker";
import { CoreError } from "../api/client";
import type { Duplicate, ErrorCode, Job, Missing } from "../api/types";
import { Failure } from "../Failure";
import { Hint } from "../Hint";
import { Icon, type IconName } from "../icons";
import type { ReferralsStore } from "../referrals/store";
import { waitPill } from "../referrals/words";
import { eachCost } from "../settings/cost";
import type { ModelsState, ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import { Avatar } from "../Avatar";
import { Fit, type Setting } from "./Fit";
import { ReferrerForm } from "./ReferrerForm";
import { Ring } from "./Score";
import type { DiscoverStore, Failed } from "./store";
import { ago, boardName, count, daysWords, moment, parts, payWords, place } from "./words";

const quiet = "flex min-h-[38px] shrink-0 items-center gap-2 rounded-[10px] bg-fill px-3.5 text-14 font-semibold";
const main = "flex min-h-[38px] shrink-0 items-center gap-2 rounded-[10px] bg-acc px-4 text-14 font-bold text-white disabled:opacity-50";
const small = "min-h-[31px] shrink-0 rounded-[9px] bg-panel px-3 text-13 font-semibold shadow-flat";

type Props = { shell: Ready; store: DiscoverStore; job: Job };

export function State({ icon, title, line, children }: { icon: IconName; title: string; line: string; children?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-xl bg-fill px-4 py-3">
      <Icon name={icon} size={17} />
      <p className="min-w-0 flex-[1_1_240px] text-13.5 leading-1.5">
        <strong className="font-bold">{title}</strong> {line}
      </p>
      {children}
    </div>
  );
}

function Twin({ shell: { t, settings }, store, job, twin }: Props & { twin: Duplicate }) {
  const { language } = settings;
  const percent = new Intl.NumberFormat(language, { style: "percent" }).format(twin.same_percent / 100);
  const { company } = twin;
  const said = () => {
    if (twin.is_tracked) return [t("discover.duplicate.title"), t("discover.duplicate.tracked", { company, percent })] as const;
    const board = boardName(twin.source);
    if (twin.is_joined) return [t("discover.duplicate.joined", { board }), ""] as const;
    return [t("discover.duplicate.title"), t("discover.duplicate.line", { company, board, when: ago(language, twin.found_at, "long"), percent })] as const;
  };
  const [title, line] = said();
  return (
    <State icon="link" title={title} line={line}>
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

function States(props: Props & { moved: boolean }) {
  const { shell, store, job, moved } = props;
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
      {job.misses !== null && job.trashed_at === null && (
        <State icon="filter" title={t(moved ? "discover.left_out.moved" : "discover.left_out.title")} line={t("discover.left_out.line", { part: t(parts[job.misses]) })}>
          <button type="button" onClick={() => store.restore(job.id)} className={small}>
            {t("discover.left_out.back")}
          </button>
        </State>
      )}
      {job.is_place_unclear && <State icon="pin" title={t("discover.unclear.title")} line={t("discover.unclear.line")} />}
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

function Posting({ shell: { t, settings }, store, job, failed }: Props & { failed: Failed | undefined }) {
  const facts = { board: boardName(job.source), when: job.last_seen_at === null ? "" : moment(settings.language, job.last_seen_at) };
  return (
    <section aria-label={t("discover.posting")} className="flex max-w-[680px] flex-col gap-3">
      <h3 className="text-14 font-bold">{t("discover.posting")}</h3>
      {failed?.act === "read" && <Failure t={t} title={t("discover.failed.read")} error={failed.error} again={t("failed.retry")} retry={() => store.readText(job.id)} />}
      {job.is_unread && failed?.act !== "read" && (
        <p role="status" className="text-13 font-semibold text-accText">
          {t("discover.reading", facts)}
        </p>
      )}
      <div dir="auto" className="flex flex-col gap-3 text-14.5 leading-1.6 text-ink2 wrap-anywhere">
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
      <p className="text-12.5 text-ink3">{t(job.last_seen_at === null || job.is_unread ? "discover.on" : "discover.read", facts)}</p>
    </section>
  );
}

const shownHere = ["open", "trash", "restore", "different"] as const;

const needs: Partial<Record<ErrorCode, Setting>> = { no_resume: "resume", resume_flat: "resume", no_model: "models" };

/** Why no application started, with the way to what it needs. */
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

function Refers({ shell, store, job }: Props) {
  const { t } = shell;
  const [isOpen, setOpen] = useState(false);
  const { referrer } = job;
  const open = () => setOpen(true);
  return (
    <>
      {referrer === null ? (
        <button type="button" onClick={open} className="flex min-h-[31px] items-center gap-2 self-start rounded-[9px] bg-fill px-3 text-13 font-semibold">
          <Icon name="people" size={15} />
          {t("discover.referrer.add")}
        </button>
      ) : (
        <State icon="people" title={t("discover.referrer.title", { name: referrer.name })} line={t(referrer.may_name ? "discover.referrer.named" : "discover.referrer.unnamed")}>
          <button type="button" onClick={open} className={small}>
            {t("discover.referrer.change")}
          </button>
        </State>
      )}
      {isOpen && <ReferrerForm shell={shell} store={store} job={job} close={() => setOpen(false)} />}
    </>
  );
}

/** The applications, and the way to 1 of them. */
export type Tracking = { applications: ApplicationsStore; track: (id: string) => void; ask: (job: string) => void };

const written = { writing: "discover.applied.writing", ready: "discover.applied.ready", out_of_date: "discover.applied.ready", not_written: "discover.applied.not_written" } as const;

/** The application of this job: how far its resume is, the way to it and the way back. */
function Started({ shell, store, job, referrals, applications, track }: Props & { referrals: ReferralsStore } & Omit<Tracking, "ask">) {
  const { t } = shell;
  const { list, moved } = useSyncExternalStore(applications.subscribe, applications.read);
  const { people } = useSyncExternalStore(referrals.subscribe, referrals.read);
  const card = list.phase === "listed" ? list.cards.find(({ job_id }) => job_id === job.id) : undefined;
  if (card === undefined) return null;
  const asked = people.phase === "listed" ? people.list.jobs.find(({ job_id }) => job_id === job.id) : undefined;
  const wait = people.phase === "listed" && asked ? waitPill(shell, asked, people.list.account.settings.wait_days) : undefined;
  return (
    <div role="status" className="flex flex-col gap-2">
      <State icon="check" title={t("discover.applied.title")} line={wait ? `${wait.words}.` : t(written[card.resume ?? "not_written"])}>
        {!card.is_sent && (
          <button type="button" title={t("applications.put.remove_tip")} onClick={() => applications.put("remove", card)} className={small}>
            {t("applications.undo")}
          </button>
        )}
        <button type="button" onClick={() => track(card.id)} className="min-h-[31px] shrink-0 rounded-[9px] bg-acc px-3.5 text-13 font-bold text-white">
          {t("discover.applied.open")}
        </button>
      </State>
      {moved?.error !== undefined && moved.card.id === card.id && <Failure t={t} title={t(`applications.failed.${moved.act}`)} error={moved.error} />}
      {!card.is_sent && <Refers key={job.id} shell={shell} store={store} job={job} />}
    </div>
  );
}

function useReferral(shell: Ready, store: ReferralsStore, known: ModelsState): { warns: string | undefined; hint: string; failed: ReactNode } | undefined {
  const { people, failed } = useSyncExternalStore(store.subscribe, store.read);
  if (people.phase !== "listed") return undefined;
  const { t, settings } = shell;
  const { state, settings: chosen } = people.list.account;
  if (state === "off" || !chosen.asks_first) return undefined;
  const { people_per_job, wait_days } = chosen;
  const words = { count: people_per_job, number: count(settings.language, people_per_job), days: daysWords(settings.language, wait_days) };
  return {
    warns: wait_days === 0 ? t("referrals.start.at_once", { button: t("referrals.start.button") }) : undefined,
    hint: joined(`${t(wait_days === 0 ? "referrals.start.tip_at_once" : "referrals.start.tip", words)}.`, t("models.few_calls"), eachCost(shell, known, "draft")),
    failed: failed?.act === "start" ? <Failure t={t} title={t("referrals.failed.start")} error={failed.error} /> : null,
  };
}

export function JobDetail(props: Props & Tracking & { models: ModelsStore; referrals: ReferralsStore; moved: boolean; failed: Failed | undefined; missing: Missing | null; set: (setting: Setting) => void; starting: boolean }) {
  const { shell, store, models, referrals, job, moved, failed, missing, set, starting, applications, track, ask } = props;
  const { t, settings } = shell;
  const known = useSyncExternalStore(models.subscribe, models.read);
  const { language } = settings;
  const { url } = job;
  const act = shownHere.find((name) => name === failed?.act);
  const board = boardName(job.source);
  const referral = useReferral(shell, referrals, known);
  const isOpen = job.closed_at === null && job.trashed_at === null;
  const applyOn = job.by_hand_on === null || url === null ? null : { board: boardName(job.by_hand_on), url };
  const canApply = applyOn === null && !starting && !job.is_tracked && !job.duplicates.some(({ is_tracked }) => is_tracked);
  return (
    <article aria-label={job.title} className="flex max-w-[860px] flex-col gap-4">
      <div className="flex items-start gap-4">
        <Avatar company={job.company} size="header" />
        <div dir="auto" className="min-w-0 flex-1">
          <h2 className="text-24 leading-1.2 font-extrabold tracking-title wrap-anywhere">{job.title}</h2>
          <p className="mt-1 text-14 text-ink2 wrap-anywhere">{place(t, job, true)}</p>
        </div>
        {job.fit !== null && <Ring shell={shell} score={job.fit.score} />}
      </div>
      <p className="text-12.5 text-ink3">
        {job.posted_at === null ? t("discover.on", { board }) : t("discover.posted", { when: ago(language, job.posted_at, "long"), board })}
      </p>
      {job.pay !== null && (
        <p title={job.pay.text} className="flex items-center gap-2 text-14 font-semibold wrap-anywhere">
          <Icon name="money" size={17} />
          {payWords(t, language, job.pay)}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        {isOpen && applyOn !== null && (
          <Hint words={t("discover.open_on_tip", { board: applyOn.board })}>
            {(hint) => (
              <button type="button" aria-describedby={hint} onClick={() => store.openPosting(applyOn.url)} className={main}>
                <Icon name="external" size={16} />
                {t("discover.open_on", { board: applyOn.board })}
              </button>
            )}
          </Hint>
        )}
        {isOpen && applyOn === null && referral && (
          <Hint words={canApply ? referral.hint : ""}>
            {(hint) => (
              <button type="button" aria-describedby={hint} disabled={!canApply} onClick={() => void referrals.start(job.id)} className={main}>
                <Icon name="people" size={16} />
                {t("referrals.start.button")}
              </button>
            )}
          </Hint>
        )}
        {isOpen && applyOn === null && (
          <Hint words={canApply ? joined(t("discover.apply_line"), t("models.few_calls"), eachCost(shell, known, "tailor")) : ""}>
            {(hint) => (
              <button type="button" aria-describedby={hint} disabled={!canApply} onClick={() => store.apply(job.id)} className={referral ? `${quiet} disabled:opacity-50` : main}>
                {t("discover.apply")}
              </button>
            )}
          </Hint>
        )}
        {url !== null && !(isOpen && applyOn !== null) && (
          <button type="button" title={t("discover.open_tip")} onClick={() => store.openPosting(url)} className={quiet}>
            <Icon name="external" size={16} />
            {t("discover.open")}
          </button>
        )}
        <button type="button" onClick={() => ask(job.id)} className="flex min-h-[38px] shrink-0 items-center gap-2 rounded-[10px] bg-accSoft px-3.5 text-13.5 font-bold text-accText">
          <Icon name="spark" size={16} />
          {t("casey.ask_about")}
        </button>
        {job.trashed_at === null && !job.is_tracked && (
          <button type="button" onClick={() => store.trash(job.id)} className={quiet}>
            <Icon name="trash" size={16} />
            {t("discover.trash")}
          </button>
        )}
      </div>
      {canApply && isOpen && referral?.warns !== undefined && <p className="text-12.5 leading-1.45 text-ink2">{referral.warns}</p>}
      {referral?.failed}
      {act !== undefined && <Failure t={t} title={t(`discover.failed.${act}`)} error={failed?.error} />}
      {failed?.act === "apply" && <NotApplied shell={shell} error={failed.error} set={set} />}
      {canApply && isOpen && <Refers key={job.id} shell={shell} store={store} job={job} />}
      {job.is_tracked && <Started shell={shell} store={store} job={job} referrals={referrals} applications={applications} track={track} />}
      <States shell={shell} store={store} job={job} moved={moved} />
      <Fit shell={shell} store={store} models={known} job={job} missing={missing} failed={failed} />
      <Posting shell={shell} store={store} job={job} failed={failed} />
    </article>
  );
}
