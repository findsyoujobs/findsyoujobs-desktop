import { type ReactNode, useState } from "react";
import { CoreError } from "../api/client";
import type { Axis, Factor, Fit as FitOf, Job, Missing, Reason, ReasonKind } from "../api/types";
import { Failure } from "../Failure";
import { Hint } from "../Hint";
import { Icon } from "../icons";
import { Markdown } from "../resume/Markdown";
import { oneCost } from "../settings/cost";
import type { ModelsState } from "../settings/models";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import type { DiscoverStore, Failed } from "./store";
import { moment } from "./words";

export type Setting = "resume" | "models" | "wanted" | "usage";

const axes = ["location_preference", "hard_requirements", "core_stack", "years", "level", "logistics", "nice_to_haves"] as const satisfies readonly Axis[];
const kinds = ["fit", "gap"] as const satisfies readonly ReasonKind[];
const button = "min-h-[34px] shrink-0 rounded-[9px] px-3.5 text-13 font-bold";
const primary = `${button} bg-acc text-white`;

/** What the user must set before the app can score, with the way there. */
export function Needs({ shell: { t }, missing, open }: { shell: Ready; missing: Missing; open: (setting: Setting) => void }) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <p className="min-w-0 flex-[1_1_180px] text-13 leading-1.5">{t(`discover.score.no_${missing}`)}</p>
      <button type="button" onClick={() => open(missing === "resume" ? "resume" : "models")} className={`${button} bg-panel shadow-flat`}>
        {t(`discover.score.add_${missing}`)}
      </button>
    </div>
  );
}

function Mark({ kind }: { kind: "good" | "part" | "bad" }) {
  const look = { good: "bg-goodSoft text-goodInk", part: "bg-fill text-ink2", bad: "bg-warnSoft text-warnInk" }[kind];
  return (
    <span aria-hidden="true" className={`grid size-[18px] shrink-0 place-items-center rounded-full text-11 font-extrabold ${look}`}>
      {kind === "good" ? <Icon name="check" size={12} /> : { part: "~", bad: "!" }[kind]}
    </span>
  );
}

function Reasons({ shell: { t }, kind, reasons }: { shell: Ready; kind: ReasonKind; reasons: readonly Reason[] }) {
  const shown = reasons.filter((reason) => reason.kind === kind);
  if (shown.length === 0) return null;
  const name = t(`discover.fit.${kind}`);
  return (
    <div className="flex flex-col gap-2">
      <h4 className="text-12 font-bold text-ink3">{name}</h4>
      <ul aria-label={name} className="flex flex-col gap-2">
        {shown.map(({ text, quote }, at) => (
          <li key={at} className="flex items-start gap-2.5">
            <Mark kind={kind === "fit" ? "good" : "bad"} />
            <div dir="auto" className="min-w-0 flex-1 wrap-anywhere">
              <p className="text-13.5 leading-1.4 font-semibold">{text}</p>
              <p className="mt-0.5 text-12.5 leading-1.45 text-ink3">
                <q>{quote}</q>
              </p>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}

function matchOf({ value }: Factor): { label: "match" | "partly" | "miss"; kind: "good" | "part" | "bad" } {
  if (value >= 0.75) return { label: "match", kind: "good" };
  return value >= 0.5 ? { label: "partly", kind: "part" } : { label: "miss", kind: "bad" };
}

function Factors({ shell: { t }, factors }: { shell: Ready; factors: readonly Factor[] }) {
  const judged = axes.flatMap((axis) => factors.filter((factor) => factor.axis === axis));
  const unjudged = axes.filter((axis) => !factors.some((factor) => factor.axis === axis));
  return (
    <div className="flex flex-col gap-2 border-t border-line pt-3.5">
      {judged.map((factor) => {
        const { label, kind } = matchOf(factor);
        return (
          <div key={factor.axis} className="flex items-start gap-3 text-13 leading-1.45">
            <span className="w-28 shrink-0 text-13.5 font-semibold">{t(`discover.fit.axis.${factor.axis}`)}</span>
            <span dir="auto" className="min-w-0 flex-1 wrap-anywhere text-ink3">{factor.evidence}</span>
            <span className={`flex w-[86px] shrink-0 items-center gap-1.5 text-12 font-bold ${{ good: "text-goodInk", part: "text-ink3", bad: "text-warnInk" }[kind]}`}>
              <Mark kind={kind} />
              {t(`discover.fit.${label}`)}
            </span>
          </div>
        );
      })}
      {unjudged.length > 0 && (
        <p className="text-12.5 text-ink3">{t("discover.fit.not_judged", { names: unjudged.map((axis) => t(`discover.fit.axis.${axis}`)).join(", ") })}</p>
      )}
    </div>
  );
}

/** The model wrote it from a stranger's posting, so a link in it stays text. */
function Breakdown({ shell: { t }, text }: { shell: Ready; text: string }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="border-t border-line pt-2">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex min-h-[34px] items-center gap-2 text-13 font-semibold text-ink2">
        <span className={open ? "" : "-rotate-90 rtl:rotate-90"}>
          <Icon name="down" size={15} />
        </span>
        {t("discover.fit.whole")}
      </button>
      {open && (
        <div dir="auto" className="mt-2 flex flex-col gap-2 overflow-x-auto text-12.5 leading-1.5 text-ink2 wrap-anywhere">
          <Markdown text={text.replaceAll("](", "] (")} />
        </div>
      )}
    </div>
  );
}

type Props = { shell: Ready; store: DiscoverStore; models: ModelsState; job: Job; missing: Missing | null; failed: Failed | undefined };

/** Where the job's next score stands, with the 1 thing the user can do about it. */
function Next({ shell, store, models, job, missing, failed }: Props): ReactNode {
  const { t } = shell;
  if (job.scoring !== null) return <p role="status" className="text-13 font-semibold text-accText">{t(job.scoring === "running" ? "discover.fit.running" : "discover.score.waiting")}</p>;
  if (!job.can_score) return job.closed_at === null && job.trashed_at === null && !job.is_tracked && <p className="text-13 text-ink2">{t("discover.fit.short")}</p>;
  if (job.fit !== null && job.fit.out_of_date === null && job.score_error === null) return null;
  const { price } = job;
  if (price === null) return null;
  const again = (): void => store.rescore(job.id, price);
  const cost = joined(t("wanted.one_call"), oneCost(shell, models, price));
  if (failed?.act === "rescore") return <Failure t={t} title={t("discover.failed.rescore")} error={failed.error} again={t("failed.retry")} retry={again} cost={cost} />;
  if (job.score_error !== null) {
    return <Failure t={t} title={t("discover.failed.rescore")} error={new CoreError("scoring.rescore", job.score_error, job.id)} again={t("failed.retry")} retry={again} cost={cost} />;
  }
  const line = job.fit?.out_of_date;
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <p className="min-w-0 flex-[1_1_180px] text-13 leading-1.5">{t(line == null ? "discover.fit.unscored" : `discover.fit.${line}_changed`)}</p>
      <Hint words={cost}>
        {(hint) => (
          <button type="button" aria-describedby={hint} onClick={again} className={primary}>
            {t(line == null ? "discover.fit.one" : "discover.fit.again")}
          </button>
        )}
      </Hint>
    </div>
  );
}

function Scored({ shell, fit }: { shell: Ready; fit: FitOf }) {
  return (
    <>
      {kinds.map((kind) => (
        <Reasons key={kind} shell={shell} kind={kind} reasons={fit.reasons} />
      ))}
      <Factors shell={shell} factors={fit.factors} />
      <Breakdown shell={shell} text={fit.breakdown_md} />
    </>
  );
}

/** Why the job got its score, or how to get 1. */
export function Fit(props: Props) {
  const { shell, job, missing, failed } = props;
  const { t, settings } = shell;
  const { fit } = job;
  const isIdle = fit === null && job.scoring === null;
  if (isIdle && (job.closed_at !== null || job.trashed_at !== null || job.is_tracked || job.is_unread)) return null;
  if (isIdle && job.can_score && missing !== null) return null;
  return (
    <section aria-label={t("discover.fit.title")} className="flex flex-col gap-3.5 rounded-2xl bg-panel px-[18px] py-4 shadow-cardSh">
      <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
        <h3 className="text-15 font-extrabold">{t("discover.fit.title")}</h3>
        {fit !== null && <p className="text-12 text-mute">{t("discover.fit.by", { model: fit.model, when: moment(settings.language, fit.scored_at) })}</p>}
      </div>
      <Next {...props} />
      {fit !== null && <Scored shell={shell} fit={fit} />}
    </section>
  );
}
