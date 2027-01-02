import { type ClipboardEvent, type KeyboardEvent, type MouseEvent, type PointerEvent, type ReactNode, useCallback, useRef, type WheelEvent } from "react";
import type { LivePage, MouseAction } from "../api/types";
import type { Translate } from "../i18n/i18n";
import { Icon, type IconName } from "../icons";
import { type LiveStore, paint } from "./store";

const bars = ["h-[15px] w-2/5 rounded-[7px]", "h-[11px] w-[72%] rounded-[6px]", "h-[34px] rounded-lg", "h-[34px] rounded-lg", "h-[34px] w-3/5 rounded-lg"];

const pill = "pointer-events-none absolute start-3 bottom-3 flex h-7 items-center rounded-full bg-ink px-[11px] text-11.5 font-bold text-bg";

/** What stands in for a page until its first picture. */
export function Skeleton() {
  return (
    <div className="absolute inset-0 flex flex-col gap-3 bg-panel p-[18px]">
      {bars.map((bar, at) => (
        <span key={at} className={`${bar} bg-fill`} />
      ))}
    </div>
  );
}

type OnCanvas<Event> = Event & { currentTarget: HTMLCanvasElement };

/** A live page as it looks now, in a frame that has the page's own shape, or that takes the whole room under a `cover`. The candidate types and clicks on it while they have it, and until then it says how to take it if they can. */
export function Picture({ t, store, page: { id, is_taken }, isAtWork, canTake = false, cover }: { t: Translate; store: LiveStore; page: LivePage; isAtWork: boolean; canTake?: boolean; cover: ReactNode }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const watch = useCallback((room: HTMLDivElement | null) => (canvas.current === null || room === null ? undefined : store.watch(id, canvas.current, room)), [store, id]);

  function mouse(action: MouseAction, { currentTarget, button, nativeEvent: { offsetX, offsetY, buttons } }: OnCanvas<MouseEvent>, wheel = 0): void {
    if (button > 0) return;
    const { clientWidth, clientHeight } = currentTarget;
    const inside = (part: number) => Math.min(1, Math.max(0, part));
    store.send({ type: "mouse", action, x: inside(offsetX / clientWidth), y: inside(offsetY / clientHeight), held: buttons % 2 === 1, wheel });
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
    onPaste(event: ClipboardEvent) {
      event.preventDefault();
      store.send({ type: "text", text: event.clipboardData.getData("text/plain") });
    },
  };
  return (
    <div ref={watch} className="relative flex min-h-0 flex-1 justify-center [container-type:size]">
      <div className={`relative rounded-xl bg-panel shadow-flat ${cover ? "size-full" : "h-fit"} ${isAtWork ? "at-page" : ""}`}>
        <canvas ref={canvas} {...(is_taken && hands)} className={`peer/page rounded-xl ${cover ? "absolute inset-0 size-full" : "max-h-[100cqh] max-w-[100cqw]"}`} />
        {is_taken && <span className={pill}>{t("live.hands")}</span>}
        {!is_taken && canTake && <span className={`${pill} invisible peer-hover/page:visible`}>{t("live.locked")}</span>}
        {cover && <div className="absolute inset-0 overflow-hidden rounded-xl">{cover}</div>}
      </div>
    </div>
  );
}

/** A picture of a page that the app no longer has open. */
export function Still({ name, picture }: { name: string; picture: ImageBitmap }) {
  const draw = useCallback((canvas: HTMLCanvasElement | null) => {
    if (canvas !== null) paint(canvas, picture);
  }, [picture]);
  return <canvas ref={draw} role="img" aria-label={name} className="w-full" />;
}

/** The address of a live page, or what stands in its place. */
export function Address({ url, icon = url.startsWith("https:") ? "lock" : undefined, says }: { url: string; icon?: IconName | undefined; says?: ReactNode }) {
  return (
    <div className="flex h-9 min-w-0 flex-1 items-center gap-2 rounded-[10px] bg-fill px-3">
      {icon && (
        <span className="shrink-0 text-ink3">
          <Icon name={icon} size={13} />
        </span>
      )}
      <bdi dir="ltr" className="min-w-0 flex-1 truncate text-12.5 text-ink2">{url}</bdi>
      {says !== undefined && <span className="shrink-0 text-11.5 font-semibold text-mute">{says}</span>}
    </div>
  );
}
