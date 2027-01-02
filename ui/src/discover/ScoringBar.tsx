import { useSyncExternalStore } from "react";
import type { ErrorCode } from "../api/types";
import { Failure } from "../Failure";
import { Hint } from "../Hint";
import { limitWords, mostCost, withMost, withPrice } from "../settings/cost";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { because, canGoOnSooner, goesOn, joined, placeOf, ways } from "../usage/holds";
import type { UsageStore } from "../usage/store";
import { Needs, type Setting } from "./Fit";
import type { DiscoverState, DiscoverStore, Shown } from "./store";
import { count } from "./words";

const quiet = "min-h-[31px] shrink-0 rounded-[9px] bg-panel px-3 text-13 font-semibold shadow-flat";
const link = "min-h-[24px] text-12.5 font-bold text-accText";
const small = "text-12.5 leading-1.45";

/** Where the user fixes what made the calls fail, or nothing if another press is all they can do. */
function fixOf(error: ErrorCode): "resume" | "models" | undefined {
  if (["network", "cancelled", "provider_changed", "price_reached"].includes(error)) return undefined;
  return error === "no_resume" ? "resume" : "models";
}

function Head({ words, isGoing = false, name, hint = "", press }: { words: string; isGoing?: boolean; name: string; hint?: string; press: (() => void) | undefined }) {
  return (
    <div className="flex min-h-[31px] items-center gap-3">
      <p role={isGoing ? "status" : undefined} className={`min-w-0 flex-1 text-13 ${isGoing ? "font-bold text-accText" : "font-semibold"}`}>
        {words}
      </p>
      {press && (
        <Hint words={hint}>
          {(id) => (
            <button type="button" aria-describedby={id} onClick={press} className={quiet}>
              {name}
            </button>
          )}
        </Hint>
      )}
    </div>
  );
}

type Props = { shell: Ready; store: DiscoverStore; models: ModelsStore; usage: UsageStore; state: DiscoverState; shown: Shown; open: (setting: Setting) => void };

/** The jobs in sight that need a score and their price, the run that goes on, and why the last one ended early. A run that the app started by itself has no press and no price. It keeps its height from a press to the end of the run, so the rows below it stay. A run that ends early adds its line. While no run can start, it is as tall as its words. */
export function ScoringBar({ shell, store, models, usage, state: { failed, isHeld }, shown: { list, scoring }, open }: Props) {
  const { t, settings } = shell;
  const known = useSyncExternalStore(models.subscribe, models.read);
  const { usage: spend } = useSyncExternalStore(usage.subscribe, usage.read);
  const { missing, run, ended } = scoring;
  const { gave_up_by, price } = list;
  const unscored = run === null ? null : run.left;
  const to_score = unscored === null ? list.to_score : [];
  const number = (value: number): string => count(settings.language, value);
  const needs = run === null ? missing : null;
  const act = (["score", "stop"] as const).find((name) => name === failed?.act);
  const gaveUp = run === null ? gave_up_by : null;
  const hold = run?.waits_for ?? null;
  const isShown = run !== null || to_score.length > 0 || gaveUp !== null || isHeld || ended !== null;

  const rest = run === null ? 0 : run.total - run.scored;
  const [priced, calls, before] = to_score.length > 0 ? [to_score.length, to_score.length, rest] : [run?.total ?? 0, rest, 0];
  const runMost = unscored === null ? (run?.most_usd ?? null) : null;
  const most = to_score.length === 0 ? runMost : price && price.each_usd !== null ? price.each_usd * priced : null;
  const canStart = to_score.length > 0 || hold === null;
  const limit = canStart && spend.phase === "shown" && most !== null ? limitWords(shell, spend.summary, most / priced, calls, before) : "";
  const isStopped = ended?.error === "cancelled";
  const end = ended && joined(t(isStopped ? "discover.score.stopped" : ended.error === null ? "wanted.interrupted" : `error.${ended.error}`), t("discover.score.tally", { scored: number(ended.scored), left: number(ended.left) }));
  const warnings = [
    hold && joined(because(shell, hold), goesOn(shell, hold)),
    isStopped ? null : end,
    gaveUp && joined(t("discover.score.gave_up", { number: number(list.gave_up) }), t(`error.${gaveUp}`)),
  ].filter((words) => words !== null);
  const errors = [ended?.error, gaveUp].filter((error) => error != null);
  const places = new Set([hold && canGoOnSooner(hold) ? placeOf(hold) : undefined, ...errors.map(fixOf)].filter((place) => place !== undefined));

  return (
    <>
      {act !== undefined && <Failure t={t} title={t(`discover.failed.${act}`)} error={failed?.error} />}
      {isShown && (
        <section className={`flex ${needs === null ? "min-h-[76px] max-[1180px]:min-h-[88px]" : ""} flex-col gap-1 rounded-xl bg-fill px-3 py-2`}>
          {needs !== null ? (
            <Needs shell={shell} missing={needs} open={open} />
          ) : (
            <>
              {run !== null && (
                <Head
                  isGoing
                  words={
                    unscored === null
                      ? withMost(shell, t(hold ? "discover.score.waits" : "discover.score.going", { done: number(run.scored), total: number(run.total) }), run.most_usd)
                      : t(hold ? "discover.score.new_waits" : "discover.score.new", { left: number(unscored) })
                  }
                  name={t("discover.score.stop")}
                  hint={unscored === null ? "" : t("discover.score.until_scan")}
                  press={store.stopScoring}
                />
              )}
              {run?.is_resumed && unscored === null && <p className={`${small} text-ink2`}>{t("discover.score.resumed")}</p>}
              {(to_score.length > 0 || run === null) && (
                <Head
                  words={withPrice(shell, known, t("discover.score.to_score", { number: number(to_score.length) }), price, to_score.length)}
                  name={t("discover.score.now")}
                  hint={joined(t("discover.score.cost"), mostCost(shell, known, price, most))}
                  press={to_score.length > 0 ? store.score : undefined}
                />
              )}
              {isStopped && <p className={`${small} text-ink2`}>{end}</p>}
              {warnings.map((words) => (
                <p key={words} className={`${small} font-semibold text-warnInk`}>
                  {words}
                </p>
              ))}
              {limit !== "" && <p className={`${small} font-semibold text-warnInk`}>{limit}</p>}
              <div className="flex flex-wrap gap-x-4">
                {[...places].map((place) => (
                  <button key={place} type="button" onClick={() => open(place)} className={link}>
                    {t(ways[place])}
                  </button>
                ))}
                {(run === null || unscored !== null) && isHeld && (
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
