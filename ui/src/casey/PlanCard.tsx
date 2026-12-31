import type { Plan, PlanStep } from "../api/types";
import { count } from "../discover/words";
import { dollars } from "../dollars";
import { Icon } from "../icons";
import { planCost } from "../settings/cost";
import type { ModelsState } from "../settings/models";
import type { Ready } from "../shell";

function said({ t, settings: { language } }: Ready, { state, usd }: PlanStep, isStopped: boolean): string {
  switch (state) {
    case "todo":
      return isStopped ? t("casey.plan.todo") : "";
    case "running":
      return t("casey.busy");
    case "done":
      return usd === null ? t("discover.done") : dollars(language, usd);
    case "failed":
    case "stopped":
    case "waiting":
      return t(`casey.plan.${state}`);
  }
}

const rings = { todo: "border-ring", running: "border-acc", done: "border-good bg-good text-white", failed: "border-bad", stopped: "border-ring text-ink3", waiting: "border-acc" } as const satisfies Record<PlanStep["state"], string>;

type PlanProps = { shell: Ready; models: ModelsState; plan: Plan; stop: (() => void) | undefined; isStopped: boolean };

/** What Casey does in the turn, how far it is and what it costs. `stop` is missing once the turn is over, and `isStopped` says that the user ended it. */
export function PlanCard({ shell, models, plan: { steps }, stop, isStopped }: PlanProps) {
  const { t, settings: { language } } = shell;
  const done = steps.filter(({ state }) => state === "done").length;
  const sends = steps.findIndex((step) => step.sends);
  const out = sends === -1 ? t("casey.plan.nothing") : t("casey.plan.until", { number: count(language, sends + 1) });
  const cost = planCost(shell, models, steps.flatMap(({ work }) => work ?? []));
  return (
    <section aria-label={t("casey.plan.title")} className="flex flex-col gap-2.5 rounded-[14px] bg-panel p-3 ring-1 ring-line">
      <div className="flex items-baseline gap-2">
        <h3 className="text-13.5 font-extrabold">{t("casey.plan.title")}</h3>
        <span className="ms-auto text-11.5 font-bold text-accText">{t("casey.plan.done", { done: count(language, done), all: count(language, steps.length) })}</span>
      </div>
      <ol className="flex flex-col gap-2">
        {steps.map((step, place) => (
          <li key={place} className="flex items-start gap-[9px]">
            <span aria-hidden="true" className={`mt-px grid size-[18px] shrink-0 place-items-center rounded-full border-[1.5px] ${rings[step.state]}`}>
              {step.state === "done" && <Icon name="check" size={11} />}
              {step.state === "stopped" && <Icon name="stop" size={13} />}
            </span>
            <span dir="auto" className={`min-w-0 flex-1 text-13 leading-1.4 break-words ${step.state === "todo" ? "text-ink3" : ""}`}>{step.text}</span>
            <span className={`shrink-0 pt-0.5 text-11.5 font-bold ${step.state === "running" ? "text-accText" : "text-mute"}`}>{said(shell, step, isStopped)}</span>
          </li>
        ))}
      </ol>
      <div className="flex items-center gap-2 border-t border-line pt-2.5">
        <p className="flex-1 text-11.5 leading-1.45 text-mute">{[cost, out].filter(Boolean).join(" ")}</p>
        {stop && <button type="button" onClick={stop} className="h-[30px] shrink-0 rounded-lg bg-fill px-3 text-12.5 font-semibold">{t("discover.score.stop")}</button>}
      </div>
    </section>
  );
}
