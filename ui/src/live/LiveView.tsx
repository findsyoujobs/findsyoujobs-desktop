import { type KeyboardEvent, type MouseEvent, type PointerEvent, useCallback, useSyncExternalStore, type WheelEvent } from "react";
import type { ApplyStatus, LivePage, MouseAction } from "../api/types";
import { CodeCard, type Go } from "../applications/CodeCard";
import type { ApplicationsStore } from "../applications/tracker";
import { Avatar } from "../Avatar";
import { Casey } from "../Casey";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Icon, type IconName } from "../icons";
import type { Ready } from "../shell";
import type { LiveStore } from "./store";

const bars = ["h-[15px] w-2/5 rounded-[7px]", "h-[11px] w-[72%] rounded-[6px]", "h-[34px] rounded-lg", "h-[34px] rounded-lg", "h-[34px] w-3/5 rounded-lg"];

function Skeleton() {
  return (
    <div className="absolute inset-0 flex flex-col gap-3 bg-panel p-[18px]">
      {bars.map((bar, at) => (
        <span key={at} className={`${bar} bg-fill`} />
      ))}
    </div>
  );
}

type OnCanvas<Event> = Event & { currentTarget: HTMLCanvasElement };

function Picture({ t, store, page: { id, is_taken } }: { t: Translate; store: LiveStore; page: LivePage }) {
  const watch = useCallback((canvas: HTMLCanvasElement) => store.watch(id, canvas), [store, id]);

  function mouse(action: MouseAction, { currentTarget, button, nativeEvent: { offsetX, offsetY, buttons } }: OnCanvas<MouseEvent>, wheel = 0): void {
    if (button > 0) return;
    const { width, height, clientWidth, clientHeight } = currentTarget;
    const scale = Math.min(clientWidth / width, clientHeight / height);
    const inside = (part: number) => Math.min(1, Math.max(0, part));
    store.send({ type: "mouse", action, x: inside((offsetX - clientWidth / 2) / scale / width + 0.5), y: inside(offsetY / scale / height), held: buttons % 2 === 1, wheel });
  }

  function press(event: KeyboardEvent): void {
    const { type, key, code, keyCode: key_code, metaKey, ctrlKey, altKey, shiftKey } = event;
    if (metaKey || (ctrlKey && !altKey) || (key === "Tab" && shiftKey)) return;
    event.preventDefault();
    store.send({ type: "key", down: type === "keydown", key, code, key_code });
  }

  const hands = {
    role: "application", "aria-label": t("live.hands"), tabIndex: 0,
    onPointerDown(event: OnCanvas<PointerEvent>) {
      event.currentTarget.setPointerCapture(event.pointerId);
      mouse("mousePressed", event);
    },
    onPointerMove: (event: OnCanvas<PointerEvent>) => mouse("mouseMoved", event),
    onPointerUp: (event: OnCanvas<PointerEvent>) => mouse("mouseReleased", event),
    onWheel: (event: OnCanvas<WheelEvent>) => mouse("mouseWheel", event, event.deltaY),
    onKeyDown: press, onKeyUp: press,
  };
  return (
    <>
      <canvas ref={watch} {...(is_taken && hands)} className="size-full bg-white object-contain object-top" />
      {is_taken && <span className="pointer-events-none absolute start-3 bottom-3 flex h-7 items-center rounded-full bg-ink px-[11px] text-[11.5px] font-bold text-bg">{t("live.hands")}</span>}
    </>
  );
}

const tones = {
  acc: { box: "bg-accSoft", ink: "text-accText", dot: "bg-acc" },
  good: { box: "bg-goodSoft", ink: "text-goodInk", dot: "bg-good" },
  warn: { box: "bg-warnSoft", ink: "text-warnInk", dot: "bg-active" },
  plain: { box: "bg-fill", ink: "text-ink2", dot: "bg-mute" },
} as const;

type Look = { tone: keyof typeof tones; icon: IconName };
type Told = Look & { title: string; line?: string | undefined; act?: { name: string; go: () => void } | undefined };

/** How the end of a run looks in the strip. Every other end sent nothing. */
const ends: { [status in ApplyStatus]?: Look } = {
  submitted: { tone: "good", icon: "check" },
  already_applied: { tone: "good", icon: "check" },
  unconfirmed: { tone: "warn", icon: "alert" },
  waiting_for_user: { tone: "warn", icon: "alert" },
  blocked: { tone: "warn", icon: "shield" },
};

function Address({ url, says }: { url: string; says: string }) {
  return (
    <div className="flex h-[34px] shrink-0 items-center gap-2 rounded-[9px] bg-fill px-2.5">
      {url.startsWith("https:") && (
        <span className="shrink-0 text-ink3">
          <Icon name="lock" size={13} />
        </span>
      )}
      <bdi dir="ltr" className="min-w-0 flex-1 truncate text-[12.5px] text-ink2">{url}</bdi>
      <span className="shrink-0 text-[11.5px] font-semibold text-mute">{says}</span>
    </div>
  );
}

function Strip({ tone, icon, title, line, act }: Told) {
  const { box, ink } = tones[tone];
  return (
    <div className={`flex min-h-[52px] shrink-0 items-center gap-3 rounded-[11px] px-3 py-[9px] ${box}`}>
      <span className={`shrink-0 ${ink}`}>
        <Icon name={icon} size={17} />
      </span>
      <p role="status" className="min-w-0 flex-1 text-[12.5px] leading-[1.45] text-ink2">
        <b className={ink}>{title}</b> {line}
      </p>
      {act && <button type="button" onClick={act.go} className="h-8 shrink-0 rounded-[9px] bg-panel px-[13px] text-[12.5px] font-bold whitespace-nowrap shadow-flat">{act.name}</button>}
    </div>
  );
}

type Props = { shell: Ready; store: LiveStore; applications: ApplicationsStore; go: Go };

/** The form that the app fills now for the application the user opened, as it stands in the app's own Chrome. */
export function LiveView({ shell, store, applications, go }: Props) {
  const { t, settings } = shell;
  const { pages, drawn, failed } = useSyncExternalStore(store.subscribe, store.read);
  const { opened, list } = useSyncExternalStore(applications.subscribe, applications.read);
  const { form, step, failed: unstopped } = useSyncExternalStore(applications.sending.subscribe, applications.sending.read);
  const card = list.phase === "listed" ? list.cards.find(({ id }) => id === opened?.id) : undefined;
  const page = pages.find(({ application_id }) => application_id === opened?.id);
  const url = page?.url ?? (opened?.detail.phase === "found" ? opened.detail.application.url : null);
  const going = form.phase === "shown" ? form.form.going : undefined;
  const isQueued = going?.state === "queued";
  const isClosed = page === undefined && !isQueued && ["filling", "captcha", "sending", "code"].includes(step ?? "");
  const isOver = going === null || isClosed;
  const isIdle = isOver && pages.length === 0;
  const isResting = isOver || isQueued;
  const isShown = page !== undefined && drawn === page.id;
  const isWatching = isShown && page.answers !== null;
  const isTaken = page?.is_taken === true;
  const isPuzzle = !isTaken && step === "captcha";
  const waits = !isOver && !isTaken && card !== undefined && form.phase === "shown" && form.form.code !== null;
  const frames = page?.frames_a_second ?? 0;
  const hand = page && (isTaken || (isWatching && step !== "sending")) ? { name: t(isTaken ? "live.hand_back" : "live.take"), tip: t(isTaken ? "live.hand_back_tip" : "live.take_tip"), go: () => store.drive(page.id, !isTaken) } : undefined;
  let pill: { tone: keyof typeof tones; words: string } = { tone: "acc", words: t(isWatching ? "live.watching" : "live.opening") };
  if (isPuzzle) pill = { tone: "warn", words: t("live.asked") };
  if (waits) pill = { tone: "acc", words: t("code.waiting") };
  if (isTaken) pill = { tone: "good", words: t("live.taken") };
  if (isQueued) pill = { tone: "plain", words: t("applications.stage.queued") };

  function queue(): void {
    applications.close();
    go("applications");
  }

  function told(): Told {
    const run = form.phase === "shown" && going === null ? form.form.runs[0] : undefined;
    if (run !== undefined) return { ...(ends[run.status] ?? { tone: "plain", icon: "x" }), title: t(`sending.status.${run.status}`), act: { name: t("live.application"), go: () => go("applications") } };
    if (isOver) return { tone: "plain", icon: "clock", title: t("live.nothing") };
    if (isQueued) return { tone: "plain", icon: "clock", title: t("live.queued"), line: t("live.turn") };
    const [title = "", line] = t(isTaken ? "live.taken_strip" : "live.captcha_strip").split("\n");
    if (isTaken) return { tone: "good", icon: "eye", title, line, act: hand };
    if (isPuzzle) return { tone: "warn", icon: "alert", title, line, act: hand };
    if (step === "sending") return { tone: "acc", icon: "eye", title: t("sending.step.sending") };
    if (!isWatching || page.answers === null) return { tone: "plain", icon: "clock", title: t("live.form") };
    const { answers } = page;
    return { tone: "acc", icon: "eye", title: t("live.typing"), line: t(answers.filled === 1 ? "live.answer" : "live.answers", { number: count(settings.language, answers.filled), left: count(settings.language, answers.left) }) };
  }

  return (
    <main className="flex min-h-0 min-w-0 flex-col">
      <header className="flex min-h-16 shrink-0 items-center gap-2.5 border-b border-line px-4 py-3">
        {card && <Avatar company={card.company} size="live" />}
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-[18px] font-extrabold tracking-[-0.01em]">{isIdle ? t("live.title") : card && `${card.title}, ${card.company}`}</h1>
          {isIdle && <p className="mt-px truncate text-[12px] text-ink3">{t("live.idle")}</p>}
        </div>
        {!isOver && (
          <span role="status" className={`inline-flex h-[30px] shrink-0 items-center gap-[7px] rounded-full px-3 text-[12.5px] font-bold ${tones[pill.tone].box} ${tones[pill.tone].ink}`}>
            <span className={`size-2 rounded-full ${tones[pill.tone].dot}`} />
            {pill.words}
          </span>
        )}
        {hand && !isOver && <button type="button" title={hand.tip} onClick={hand.go} className={`h-[34px] shrink-0 rounded-[9px] px-[13px] text-[13px] ${isTaken ? "bg-acc font-bold text-white" : "bg-panel font-semibold shadow-flat"}`}>{hand.name}</button>}
        {going && !isOver && step !== "sending" && (
          <button type="button" title={t("live.stop_tip")} onClick={() => applications.sending.stop(going.operation_id)} className="h-[34px] shrink-0 rounded-[9px] bg-fill px-[13px] text-[13px] font-semibold">
            {t("live.stop")}
          </button>
        )}
      </header>
      <div className="flex min-h-0 flex-1 flex-col gap-2.5 p-3.5">
        {!isResting && url !== null && <Address url={url} says={isTaken ? t("live.by_hand") : t(frames === 1 ? "live.frame" : "live.frames", { number: count(settings.language, frames) })} />}
        <section aria-label={t("live.page")} aria-busy={!isShown && !isResting && failed === undefined} className={`relative min-h-0 flex-1 overflow-hidden rounded-xl bg-panel ${isResting || isTaken || isPuzzle ? "shadow-flat" : "shadow-glow"}`}>
          {page && <Picture key={page.id} t={t} store={store} page={page} />}
          {!isShown && !isResting && <Skeleton />}
          {isResting && (
            <div className="absolute inset-0 flex flex-col items-center justify-center gap-3 bg-panel p-6 text-center">
              <Casey width={96} isCalm />
              {isIdle && <p className="text-[15px] font-bold">{t("live.none")}</p>}
              <button type="button" onClick={queue} className="h-9 rounded-[9px] bg-acc px-[15px] text-[13px] font-bold text-white">{t("live.queue")}</button>
            </div>
          )}
          {failed && (
            <div className="absolute inset-0 bg-panel p-[18px]">
              <Failure t={t} title={t("live.failed")} error={failed.error} again={t("failed.retry")} retry={failed.retry} />
            </div>
          )}
        </section>
        {unstopped && unstopped.act !== "code" && <Failure t={t} title={t(`sending.failed.${unstopped.act}`)} error={unstopped.error} again={t("failed.retry")} retry={unstopped.retry} />}
        {waits ? <CodeCard shell={shell} store={applications.sending} company={card.company} go={go} /> : <Strip {...told()} />}
      </div>
    </main>
  );
}
