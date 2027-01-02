import { type ReactNode, useCallback, useState, useSyncExternalStore } from "react";
import type { Application, LivePage, StepField } from "../api/types";
import { CodeCard, type Go } from "../applications/CodeCard";
import { StagePicker } from "../applications/Detail";
import { Page } from "../applications/Tailored";
import type { ApplicationsState, ApplicationsStore, Opened } from "../applications/tracker";
import { Avatar } from "../Avatar";
import { Casey } from "../Casey";
import { Failure } from "../Failure";
import { Hint } from "../Hint";
import { Icon, type IconName } from "../icons";
import { Menu, type Place, under } from "../Menu";
import type { Ready } from "../shell";
import { Address, Picture, Skeleton, Still } from "./Picture";
import { type Act, isStarting, type Step, stepsOf, timeOf } from "./steps";
import type { LiveState, LiveStore } from "./store";

const tool = "grid size-[34px] shrink-0 place-items-center rounded-[9px] bg-fill text-ink2";
const quiet = "h-[34px] shrink-0 rounded-[9px] bg-fill px-[13px] text-13 font-semibold";

type Hand = { name: string; tip: string; go: () => void };
type Props = { shell: Ready; live: LiveStore; applications: ApplicationsStore; wide: boolean; go: Go; card: (id: string) => void };

/** Keeps what the app does now on the screen, until the user points at the list to read it. */
function bring(row: HTMLElement | null): void {
  if (row?.closest("ol")?.matches(":hover") === false) row.scrollIntoView({ block: "nearest" });
}

function Fields({ fields }: { fields: readonly StepField[] }) {
  return (
    <dl className="mt-2 flex flex-col gap-2 rounded-xl bg-panel px-3 py-2.5 text-12.5 leading-1.4 shadow-cardSh">
      {fields.map(({ section, label, answer }, at) => (
        <div key={at} className="flex items-baseline gap-2.5">
          <dt dir="auto" title={section || undefined} className="min-w-0 flex-1 wrap-anywhere text-ink3">{label}</dt>
          <dd dir="auto" className="max-w-[58%] text-end font-semibold wrap-anywhere">{answer}</dd>
        </div>
      ))}
    </dl>
  );
}

const dots = { done: "bg-goodSoft text-goodInk", now: "border-2 border-blue", ask: "border-2 border-active", next: "border-2 border-ring", waits: "border-2 border-active", stopped: "bg-fill text-ink2", failed: "bg-warnSoft text-warnInk" } as const;
const halts = { stopped: "applications.needs.is.stopped", failed: "applications.needs.is.not_sent" } as const;

function StepRow({ shell, step: { says, is, at, line, fields = [], act, other, asksCode }, next, isPaused, press, children }: { shell: Ready; step: Step; next: Step | undefined; isPaused: boolean; press: (of: Act["of"]) => void; children: ReactNode }) {
  const { t } = shell;
  const [isSeen, setSeen] = useState(false);
  const isCurrent = is === "now" || is === "ask";
  return (
    <li ref={isCurrent ? bring : undefined} aria-current={isCurrent ? "step" : undefined} className={`relative flex gap-3 ${next?.isFar ? "pb-11" : "pb-3.5"}`}>
      {next && <span aria-hidden="true" className={`absolute start-[9px] top-[22px] -bottom-0.5 border-s-2 ${next.isFar ? "border-dotted border-mute" : is === "done" ? "border-goodSoft" : "border-line"}`} />}
      <span {...(is === "stopped" || is === "failed" ? { role: "img", "aria-label": t(halts[is]) } : { "aria-hidden": true })} className={`relative grid size-5 shrink-0 place-items-center rounded-full ${dots[is]}`}>
        {(is === "stopped" || is === "failed") && <Icon name="x" size={12} />}
        {is === "done" && <Icon name="check" size={12} />}
        {isCurrent && <span className={`size-2 rounded-full pulse ${is === "ask" ? "bg-active" : "bg-blue"}`} />}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex min-h-5 items-baseline gap-2">
          <span className={`min-w-0 flex-1 text-13.5 leading-1.5 ${isCurrent ? "font-bold" : is === "next" ? "font-medium text-ink3" : "font-semibold"}`}>{says}</span>
          {fields.length > 0 && <button type="button" aria-expanded={isSeen} onClick={() => setSeen(!isSeen)} className="shrink-0 text-12.5 font-bold text-accText">{t("row.see")}</button>}
          {(is === "now" || at) && <span className="shrink-0 text-11.5 text-mute">{is === "now" ? t("row.now") : timeOf(shell, at ?? 0)}</span>}
        </div>
        {isPaused && is === "now" ? <p role="status" className="mt-[3px] text-13 leading-1.45 text-ink3">{t("row.paused")}</p> : line && <p role={is === "now" ? "status" : undefined} className={`mt-[3px] text-13 leading-1.45 wrap-anywhere whitespace-pre-line ${is === "now" ? "thinking" : "text-ink3"}`}>{line}</p>}
        <div className="flex flex-wrap gap-x-2">
          {[act, other].map((one) => one && <button key={one.of} type="button" title={one.tip} onClick={() => press(one.of)} className={`mt-2 min-h-9 rounded-[9px] px-3.5 text-13 font-bold ${is === "ask" && one === act ? "bg-acc text-white" : "bg-fill"}`}>{one.name}</button>)}
        </div>
        {asksCode && <div className="mt-2">{children}</div>}
        {isSeen && <Fields fields={fields} />}
      </div>
    </li>
  );
}

function Header({ shell: { t }, applications, opened, application: { card, location, url }, stop, mayBeOut, open }: { shell: Ready; applications: ApplicationsStore; opened: Opened; application: Application; stop: (() => void) | undefined; mayBeOut: boolean; open: () => void }) {
  const [more, setMore] = useState<Place>();
  const away = card.is_archived ? "restore" : card.is_sent ? "archive" : "remove";
  const settle: { icon: IconName; name: string } = card.is_settled ? { icon: "up", name: t("row.reopen") } : { icon: "check", name: t("nav.settle") };
  return (
    <header className="flex h-16 shrink-0 items-center gap-2 border-b border-line px-4">
      <Avatar company={card.company} size="live" />
      <div className="ms-1 min-w-0 flex-1">
        <h1 title={card.title} className="flex text-18 font-extrabold tracking-panel"><bdi className="truncate">{card.title}</bdi></h1>
        <p className="flex text-12.5 text-ink3"><bdi className="truncate">{[card.company, location].filter(Boolean).join(" · ")}</bdi></p>
      </div>
      {stop && <Hint words={t(mayBeOut ? "live.stop_out_tip" : "live.stop_tip")}>{(hint) => <button type="button" aria-describedby={hint} onClick={stop} className={quiet}>{t("live.stop")}</button>}</Hint>}
      <StagePicker t={t} stage={opened.moving ?? card.stage} move={(stage) => applications.move(card.id, stage)} />
      {url !== null && <button type="button" aria-label={t("applications.detail.open_posting")} title={t("applications.detail.open_posting")} onClick={() => applications.openLink(card.id, url, "posting")} className={tool}><Icon name="external" size={16} /></button>}
      <button type="button" aria-label={settle.name} title={settle.name} onClick={() => applications.settle(card.id, !card.is_settled)} className={tool}><Icon name={settle.icon} size={16} /></button>
      <button type="button" aria-label={t("nav.more")} title={t("nav.more")} aria-haspopup="dialog" onClick={({ currentTarget }) => setMore(under(currentTarget))} className={tool}><Icon name="more" size={16} /></button>
      <button type="button" aria-label={t("applications.detail.close")} title={t("applications.detail.close")} onClick={applications.close} className={tool}><Icon name="x" size={16} /></button>
      {more && (
        <Menu name={t("nav.more")} place={more} close={() => setMore(undefined)} items={[
          { name: t("live.application"), tip: t("applications.history.title"), go: open },
          { name: t(`applications.put.${away}`), tip: t(`applications.put.${away}_tip`), go: () => applications.put(away, card) },
        ]} />
      )}
    </header>
  );
}

/** The browser of a row while it works, or what the app last had on the screen for it. */
function Pane({ shell, live, applications, page, hand, isOpening, isWaiting, state: { drawn, withheld, failed, last } }: Pick<Props, "shell" | "live" | "applications"> & { page: LivePage | undefined; hand: Hand | undefined; isOpening: boolean; isWaiting: boolean; state: LiveState }) {
  const { t } = shell;
  const isAtWork = page !== undefined && !page.is_taken && !isWaiting;
  const isLoading = (page !== undefined && drawn !== page.id) || isOpening;
  const resting = page || isOpening ? undefined : last;
  const rests = resting === undefined ? t("live.nothing") : resting.is === "paper" ? t("tailored.title") : t("row.picture", { when: timeOf(shell, resting.at) });
  return (
    <section aria-label={page || isOpening ? t("live.page") : rests} aria-busy={isLoading && failed === undefined} className="flex min-h-0 min-w-0 flex-col gap-3 px-4 pt-3.5 pb-casey">
      <div className="flex h-9 shrink-0 items-center gap-2">
        {page && <Address url={page.url} says={page.is_taken ? t("live.by_hand") : isAtWork ? <span className="inline-flex items-center gap-1.5 text-12 font-bold text-blueInk"><span className="size-[7px] rounded-full bg-blue pulse" />{t("row.live")}</span> : undefined} />}
        {resting && <Address icon="doc" url={rests} />}
        {hand && <Hint words={hand.tip}>{(hint) => <button type="button" aria-describedby={hint} onClick={hand.go} className={`h-9 shrink-0 rounded-[10px] px-3.5 text-13 font-bold whitespace-nowrap ${page?.is_taken ? "bg-acc text-white" : "bg-fill"}`}>{hand.name}</button>}</Hint>}
      </div>
      {page && withheld === page.id && <p role="status" className="shrink-0 text-13 leading-1.45 whitespace-pre-line text-ink2">{t("live.test_strip")}</p>}
      <div className={`relative min-h-0 flex-1 ${isAtWork ? "at-page" : ""}`}>
        <div className="absolute inset-0 overflow-hidden rounded-xl bg-panel shadow-flat">
          {page && <Picture key={page.id} t={t} store={live} page={page} />}
          {isLoading && <Skeleton />}
          {resting?.is === "picture" && <div tabIndex={0} role="group" aria-label={rests} className="scroll-pane h-full bg-white outline-offset-[-2px]"><Still name={rests} picture={resting.picture} /></div>}
          {resting?.is === "paper" && <div tabIndex={0} role="group" aria-label={rests} className="scroll-pane h-full p-4 outline-offset-[-2px]"><Page name={t("tailored.preview")} store={applications.tailored} html={resting.html} /></div>}
          {!page && !isOpening && !resting && !failed && <div className="grid h-full place-items-center content-center gap-3"><Casey width={96} pose="calm" /><p className="text-13 text-ink3">{t("live.nothing")}</p></div>}
          {failed && <div className="absolute inset-0 bg-panel p-[18px]"><Failure t={t} title={t("live.failed")} error={failed.error} again={t("failed.retry")} retry={failed.retry} /></div>}
        </div>
      </div>
    </section>
  );
}

function Failures({ shell: { t }, state, sending, tracked: { opened, unsettled }, applications }: { shell: Ready; state: LiveState; sending: ReturnType<ApplicationsStore["sending"]["read"]>; tracked: ApplicationsState; applications: ApplicationsStore }) {
  const { failed } = sending;
  const unsaved = opened?.unsaved;
  return (
    <>
      {opened?.detail.phase === "unopened" && <Failure t={t} title={t("applications.detail.unopened")} error={opened.detail.error} again={t("failed.retry")} retry={() => applications.open(opened.id)} />}
      {unsaved && <Failure t={t} title={unsaved.what === "stage" ? t("unsaved.title", { value: t("applications.detail.stage") }) : t("applications.detail.posting_unopened")} error={unsaved.error} again={t("failed.retry")} retry={unsaved.retry} />}
      {unsettled && unsettled.id === opened?.id && <Failure t={t} title={t("applications.failed.settle")} error={unsettled.error} />}
      {failed && failed.act !== "code" && <Failure t={t} title={t(`sending.failed.${failed.act}`)} error={failed.error} again={t("failed.retry")} retry={failed.retry} />}
      {state.unread && <Failure t={t} title={t("sending.unopened")} error={state.unread.error} again={t("failed.retry")} retry={state.unread.retry} />}
    </>
  );
}

/** 1 application: its steps on one side, and its browser on the other. */
export function RowView({ shell, live, applications, wide, go, card: openCard }: Props) {
  const { t } = shell;
  const state = useSyncExternalStore(live.subscribe, live.read);
  const tracked = useSyncExternalStore(applications.subscribe, applications.read);
  const sending = useSyncExternalStore(applications.sending.subscribe, applications.sending.read);
  const { opened } = tracked;
  const id = opened?.id;
  const follow = useCallback(() => (id === undefined ? undefined : live.follow(id)), [live, id]);
  if (opened === undefined || id === undefined) return null;
  const application = opened.detail.phase === "found" ? opened.detail.application : undefined;
  const isOwn = sending.id === id && sending.form.phase === "shown";
  const form = isOwn && sending.form.phase === "shown" ? sending.form.form : undefined;
  const page = state.pages.find(({ application_id }) => application_id === id);
  const isTaken = page?.is_taken === true;
  const step = isOwn ? sending.step : undefined;
  const going = form?.going ?? null;
  const isWithheld = page !== undefined && state.withheld === page.id;
  const canTake = page !== undefined && (isTaken || (!isWithheld && state.drawn === page.id && page.answers !== null && step !== "sending"));
  const hand = canTake ? { name: t(isTaken ? "live.hand_back" : "live.take"), tip: t(isTaken ? "live.hand_back_tip" : "live.take_tip"), go: () => live.drive(page.id, !isTaken) } : undefined;
  const press = (of: Act["of"]) => {
    const run = form?.runs[0];
    if (of === "card") openCard(id);
    else if (of === "page") hand?.go();
    else if (run) applications.sending.settle(run.id, false);
  };
  const steps = application ? stepsOf(shell, { application, form, run: state.steps, step, isTaken }) : [];
  return (
    <main ref={follow} className="flex min-h-0 min-w-0 flex-col">
      {application ? <Header shell={shell} applications={applications} opened={opened} application={application} open={() => openCard(id)} mayBeOut={state.steps?.may_be_out === true} stop={going && step !== "sending" ? () => applications.sending.stop(going.operation_id) : undefined} /> : <div className="h-16 shrink-0 border-b border-line" />}
      <div className={`grid min-h-0 flex-1 ${wide ? "grid-cols-[372px_minmax(0,1fr)]" : "grid-cols-[320px_minmax(0,1fr)]"}`}>
        <section aria-label={t("applications.history.title")} aria-busy={opened.detail.phase === "loading"} className="flex min-h-0 flex-col border-e border-line">
          <div tabIndex={0} role="group" aria-label={t("applications.history.title")} className="scroll-pane flex min-h-0 flex-1 flex-col gap-3 ps-4 pe-1.5 pt-4 pb-2 outline-offset-[-2px]">
            <Failures shell={shell} state={state} sending={sending} tracked={tracked} applications={applications} />
            <ol>
              {steps.map((one, at) => (
                <StepRow key={at} shell={shell} step={one} next={steps[at + 1]} isPaused={isTaken} press={press}>
                  {application && <CodeCard shell={shell} store={applications.sending} company={application.card.company} go={go} />}
                </StepRow>
              ))}
            </ol>
          </div>
        </section>
        <Pane shell={shell} live={live} applications={applications} page={page} hand={hand} isOpening={page === undefined && going?.state === "running" && isStarting(step)} isWaiting={step === "aside" || (application !== undefined && application.card.run_wants !== null)} state={state} />
      </div>
    </main>
  );
}
