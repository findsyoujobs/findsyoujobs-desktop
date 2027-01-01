import type { ReactNode } from "react";
import type { FormRun, RunStep, StepField } from "../api/types";
import type { SendingStore } from "../applications/forms";
import { WasItSent } from "../applications/Sending";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import type { LiveState } from "./store";

const dots = { done: "bg-goodSoft text-goodInk", now: "bg-active", waiting: "bg-accText", planned: "bg-segTodo", stopped: "bg-bad" } as const;
const chips: { [source in NonNullable<StepField["source"]>]?: string } = { applicant: "bg-accSoft text-accText", resume: "bg-goodSoft text-goodInk", model: "bg-warnSoft text-warnInk" };
/** What the title of a step leaves out. */
const lines: { [kind in RunStep["kind"]]?: "pressed" | "submit" | "unread" | "either" | "unsent" } = {
  pressed: "pressed", submit: "submit", next_page: "unread", next_page_or_submit: "either", next_page_or_stop: "unsent", stop_before_submit: "unsent",
};

type Act = { name: string; tip: string; go: () => void };
type Props = { shell: Ready; steps: LiveState["steps"]; unread: LiveState["unread"]; run: FormRun | undefined; sending: SendingStore; hand: Act | undefined; wide: boolean };
type Look = { dot: keyof typeof dots; title: string; time?: string | undefined; children?: ReactNode; isCurrent?: boolean };

/** Keeps what the app does now on the screen, until the user points at the log to read it. */
function bring(row: HTMLElement | null): void {
  if (row?.closest("ol")?.matches(":hover") === false) row.scrollIntoView({ block: "nearest" });
}

function Done({ says, size }: { says: string; size: number }) {
  return (
    <span role="img" aria-label={says} title={says}>
      <Icon name="check" size={size} />
    </span>
  );
}

function Row({ t, dot, title, time, children, isCurrent = false }: Look & Pick<Ready, "t">) {
  const isDone = dot === "done";
  return (
    <li ref={isCurrent ? bring : undefined} aria-current={isCurrent ? "step" : undefined} className="group flex gap-2.5">
      <span className="flex w-3.5 shrink-0 flex-col items-center">
        <span className={`grid shrink-0 place-items-center rounded-full ${isDone ? "mt-[3px] size-3.5" : "mt-[5px] size-2.5"} ${dots[dot]}`}>{isDone && <Done says={t("steps.done")} size={10} />}</span>
        <span className="w-0.5 flex-1 bg-line group-last:hidden" />
      </span>
      <div className="min-w-0 flex-1 pb-3">
        {time !== undefined && <p className="text-11 font-semibold text-mute">{time}</p>}
        <p className={`text-13 leading-1.35 font-bold ${dot === "planned" ? "text-ink2" : ""}`}>{title}</p>
        {children}
      </div>
    </li>
  );
}

function Field({ t, field: { section, label, answer, source, state, filled_at }, at }: Pick<Ready, "t"> & { field: StepField; at: (time: number) => string }) {
  const isBusy = state === "typing" || state === "writing";
  return (
    <li ref={isBusy ? bring : undefined} className="flex items-start gap-2 border-t border-line py-[7px] first:border-0">
      <span className="min-w-0 flex-1 wrap-anywhere">
        <span dir="auto" title={section || undefined} className="block text-11 text-ink3">{label}</span>
        {answer !== "" && <span dir="auto" title={answer} className="line-clamp-2 text-12.5 leading-1.35 font-semibold">{answer}</span>}
      </span>
      <span className="flex shrink-0 flex-col items-end gap-[3px] text-10.5 font-semibold">
        {source !== null && <span title={t(`sending.source.${source}`)} className={`rounded-full px-[7px] py-0.5 font-bold ${chips[source] ?? "bg-panel text-ink2"}`}>{t(`steps.source.${source}`)}</span>}
        {filled_at !== null && <span className="text-goodInk"><Done says={t("steps.held", { time: at(filled_at) })} size={13} /></span>}
        {isBusy && <span className="text-warnInk">{t(`steps.${state}`)}</span>}
        {state === "failed" && <span className="text-bad">{t("sending.not_filled")}</span>}
      </span>
    </li>
  );
}

/** What the app did with the form, what it does now and what it does next. */
export function StepLog({ shell: { t, settings }, steps, unread, run, sending, hand, wide }: Props) {
  const clock = new Intl.DateTimeFormat(settings.language, { timeStyle: "medium" });
  const at = (time: number): string => clock.format(time);
  const rows = steps?.steps ?? [];
  const ended_at = steps?.ended_at ?? null;
  const current = rows.map(({ state }) => state === "now" || state === "waiting").lastIndexOf(true);
  const next = rows.findIndex(({ state }) => state === "planned");
  return (
    <section aria-label={t("steps.title")} className={`flex shrink-0 flex-col border-s border-line bg-panel ${wide ? "w-[360px]" : "w-[300px]"}`}>
      <h2 className="px-3.5 pt-[13px] pb-[11px] text-14 font-extrabold">{t("steps.title")}</h2>
      <ol tabIndex={0} aria-label={t("steps.title")} className="scroll-pane min-h-0 flex-1 scroll-pb-[40%] px-3.5 pb-casey motion-safe:scroll-smooth">
        {rows.map(({ kind, state, at: began, page, fields }, index) => {
          const line = lines[kind];
          const isCurrent = index === current;
          return (
            <Row key={index} t={t} dot={state} isCurrent={isCurrent} title={kind === "page" ? t("steps.page", { number: page }) : t(`steps.kind.${kind}`)} time={began === null ? index === next ? t("steps.next") : undefined : at(began)}>
              {line && <p className="mt-[3px] text-12 leading-1.45 text-ink3">{t(`steps.line.${line}`)}</p>}
              {fields.length > 0 && <ul className="mt-[7px] rounded-[10px] bg-fill px-2.5">{fields.map((field, place) => <Field key={place} t={t} field={field} at={at} />)}</ul>}
              {isCurrent && state === "waiting" && hand && <button type="button" title={hand.tip} onClick={hand.go} className="mt-2 h-[31px] rounded-[9px] bg-acc px-3 text-12.5 font-bold text-white">{hand.name}</button>}
            </Row>
          );
        })}
        {run && ended_at !== null && (
          <Row t={t} isCurrent dot={run.status === "submitted" || run.status === "already_applied" ? "done" : "stopped"} title={t(`sending.status.${run.status}`)} time={at(ended_at)}>
            {run.status === "unconfirmed" && <div className="mt-2"><WasItSent t={t} store={sending} run={run} /></div>}
          </Row>
        )}
      </ol>
      {unread && <div className="p-3.5"><Failure t={t} title={t("steps.unread")} error={unread.error} again={t("failed.retry")} retry={unread.retry} /></div>}
    </section>
  );
}
