import { useSyncExternalStore } from "react";
import type { ErrorCode } from "../api/types";
import { Failure } from "../Failure";
import { limitWords, mostCost } from "../settings/cost";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { because, canGoOnSooner, goesOn, joined, placeOf, ways } from "../usage/holds";
import type { UsageStore } from "../usage/store";
import { Needs, type Setting } from "./Fit";
import type { DiscoverState, DiscoverStore, Shown } from "./store";
import { count } from "./words";

const quiet = "min-h-[31px] shrink-0 rounded-[9px] bg-panel px-3 text-13 font-semibold shadow-flat";
const link = "min-h-[24px] text-12.5 font-bold text-accText";
const main = "min-h-[31px] shrink-0 rounded-[9px] bg-acc px-3 text-13 font-bold text-white";
const priceId = "scoring-price";
const small = "text-12.5 leading-1.45";

/** Where the user fixes what made the calls fail, or nothing if another press is all they can do. */
function fixOf(error: ErrorCode): "resume" | "models" | undefined {
  if (["network", "cancelled", "provider_changed", "price_reached"].includes(error)) return undefined;
  return error === "no_resume" ? "resume" : "models";
}

function Head({ words, isGoing = false, name, press }: { words: string; isGoing?: boolean; name: string; press: (() => void) | undefined }) {
  return (
    <div className="flex min-h-[31px] items-center gap-3">
      <p role={isGoing ? "status" : undefined} className={`min-w-0 flex-1 text-13 ${isGoing ? "font-bold text-accText" : "font-semibold"}`}>
        {words}
      </p>
      {press && (
        <button type="button" aria-describedby={isGoing ? undefined : priceId} onClick={press} className={isGoing ? quiet : main}>
          {name}
        </button>
      )}
    </div>
  );
}

type Props = { shell: Ready; store: DiscoverStore; models: ModelsStore; usage: UsageStore; state: DiscoverState; shown: Shown; open: (setting: Setting) => void };

/** The jobs in sight that need a score and their price, the run that goes on, and why the last one ended early. It keeps its place and height through a run, so the rows below it stay. While no run can start, it is as tall as its words. */
export function ScoringBar({ shell, store, models, usage, state: { failed, isHeld }, shown: { list, scoring }, open }: Props) {
  const { t, settings } = shell;
  const known = useSyncExternalStore(models.subscribe, models.read);
  const { usage: spend } = useSyncExternalStore(usage.subscribe, usage.read);
  const { missing, run, ended } = scoring;
  const { to_score, gave_up_by, price } = list;
  const number = (value: number): string => count(settings.language, value);
  const needs = run === null ? missing : null;
  const act = (["score", "stop"] as const).find((name) => name === failed?.act);
  const gaveUp = run === null ? gave_up_by : null;
  const hold = run?.waits_for ?? null;
  const isShown = run !== null || to_score.length > 0 || gaveUp !== null || isHeld || ended !== null;

  const rest = run === null ? 0 : run.total - run.scored;
  const [priced, calls, before] = to_score.length > 0 ? [to_score.length, to_score.length, rest] : [run?.total ?? 0, rest, 0];
  const isPriced = to_score.length > 0 || (run !== null && hold === null && !run.is_resumed);
  const most = to_score.length === 0 ? (run?.most_usd ?? null) : price && price.each_usd !== null ? price.each_usd * priced : null;
  const cost = joined(ended === null ? t("discover.score.cost") : "", mostCost(shell, known, price, most));
  const limit = spend.phase === "shown" && most !== null ? limitWords(shell, spend.summary, most / priced, calls, before) : "";
  const warnings = [
    hold && joined(because(shell, hold), goesOn(shell, hold)),
    ended && joined(t(ended.error === null ? "wanted.interrupted" : `error.${ended.error}`), t("discover.score.tally", { scored: number(ended.scored), left: number(ended.left) })),
    gaveUp && joined(t("discover.score.gave_up", { number: number(list.gave_up) }), t(`error.${gaveUp}`)),
  ].filter((words) => words !== null);
  const errors = [ended?.error, gaveUp].filter((error) => error != null);
  const places = new Set([hold && canGoOnSooner(hold) ? placeOf(hold) : undefined, ...errors.map(fixOf)].filter((place) => place !== undefined));

  return (
    <>
      {act !== undefined && <Failure t={t} title={t(`discover.failed.${act}`)} error={failed?.error} />}
      {isShown && (
        <section className={`flex ${needs === null ? "min-h-[156px] max-[1180px]:min-h-[176px]" : ""} flex-col gap-1 rounded-xl bg-fill px-3 py-2`}>
          {needs !== null ? (
            <Needs shell={shell} missing={needs} open={open} />
          ) : (
            <>
              {run !== null && (
                <Head isGoing words={t(hold ? "discover.score.waits" : "discover.score.going", { done: number(run.scored), total: number(run.total) })} name={t("discover.score.stop")} press={store.stopScoring} />
              )}
              {run?.is_resumed && <p className={`${small} text-ink2`}>{t("discover.score.resumed")}</p>}
              {(to_score.length > 0 || run === null) && <Head words={t("discover.score.to_score", { number: number(to_score.length) })} name={t("discover.score.now")} press={to_score.length > 0 ? store.score : undefined} />}
              {warnings.map((words) => (
                <p key={words} className={`${small} font-semibold text-warnInk`}>
                  {words}
                </p>
              ))}
              {isPriced && (
                <p id={priceId} className={`${small} text-ink2`}>
                  {cost}
                  {limit !== "" && <span className="font-semibold text-warnInk">{` ${limit}`}</span>}
                </p>
              )}
              <div className="flex flex-wrap gap-x-4">
                {[...places].map((place) => (
                  <button key={place} type="button" onClick={() => open(place)} className={link}>
                    {t(ways[place])}
                  </button>
                ))}
                {run === null && isHeld && (
                  <button type="button" onClick={store.sortAgain} className={link}>
                    {t("discover.score.sort_again")}
                  </button>
                )}
              </div>
            </>
          )}
        </section>
      )}
    </>
  );
}
