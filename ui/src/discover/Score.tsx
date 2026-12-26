import type { CSSProperties } from "react";
import type { JobRow } from "../api/types";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { count } from "./words";

const tones = {
  great: { ring: "var(--good)", badge: "bg-goodSoft text-goodInk" },
  good: { ring: "var(--active)", badge: "bg-warnSoft text-warnInk" },
  weak: { ring: "var(--bad)", badge: "bg-badSoft text-bad" },
} as const;

function toneOf(score: number): keyof typeof tones {
  if (score >= 85) return "great";
  return score >= 70 ? "good" : "weak";
}

function scoreWords(t: Translate, language: string, score: number): string {
  return t("discover.score.badge", { score: count(language, score), label: t(`discover.score.${toneOf(score)}`) });
}

const box = "grid h-7 min-w-[38px] shrink-0 place-items-center self-center rounded-lg px-1.5 text-[14px] font-bold";

/** The score at the end of a row. A dashed line around it says that the posting or the resume changed after it. */
export function Badge({ shell: { t, settings }, job }: { shell: Ready; job: JobRow }) {
  const { language } = settings;
  if (job.is_scoring) {
    const name = t("discover.score.waiting");
    return <span role="img" aria-label={name} title={name} className={`${box} bg-accSoft text-accText`}><Icon name="clock" size={15} /></span>;
  }
  if (job.score === null) {
    const name = t(job.has_score_failed ? "discover.score.failed" : "discover.score.none");
    return (
      <span role="img" aria-label={name} title={name} className={`${box} ${job.has_score_failed ? "bg-badSoft text-bad" : "bg-fill text-ink3"}`}>
        {job.has_score_failed ? "!" : "–"}
      </span>
    );
  }
  const words = scoreWords(t, language, job.score);
  const name = job.is_score_old ? `${words}. ${t("discover.score.old")}` : words;
  return (
    <span
      role="img"
      aria-label={name}
      title={name}
      className={`${box} ${tones[toneOf(job.score)].badge} ${job.is_score_old ? "outline outline-1 outline-current outline-dashed" : ""}`}
    >
      {count(language, job.score)}
    </span>
  );
}

export function Ring({ shell: { t, settings }, score }: { shell: Ready; score: number }) {
  const { language } = settings;
  const tone = toneOf(score);
  const words = scoreWords(t, language, score);
  const drawn: CSSProperties = { background: `conic-gradient(${tones[tone].ring} ${score * 3.6}deg, var(--ring) 0deg)` };
  return (
    <div role="img" aria-label={words} title={words} className="flex shrink-0 flex-col items-center gap-1.5">
      <span style={drawn} className="grid size-[72px] place-items-center rounded-full">
        <span className="grid size-[58px] place-items-center rounded-full bg-bg text-[22px] font-extrabold">{count(language, score)}</span>
      </span>
      <span className="text-[12px] font-bold">{t(`discover.score.${tone}`)}</span>
    </div>
  );
}
