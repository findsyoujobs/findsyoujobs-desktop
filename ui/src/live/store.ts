import { CoreError, call, type Frame, frames, type Input, on } from "../api/client";
import type { Hand, LivePage } from "../api/types";

type Shown = Input<"browser.show">;
/** The pages that runs work on. `drawn` is the page whose picture is on the canvas, and `withheld` the page of a test run that the candidate asked for. */
export type LiveState = { pages: readonly LivePage[]; drawn?: number | undefined; withheld?: number; failed?: { error: unknown; retry: () => void } | undefined };
export type LiveStore = {
  read: () => LiveState;
  subscribe: (changed: () => void) => () => void;
  /** Asks which pages are live, and hears each change from then on. */
  open: () => void;
  /** Draws a page on `canvas` until the function it returns runs. */
  watch: (page: number, canvas: HTMLCanvasElement) => () => void;
  /** Gives a page to the candidate, or back to the app. */
  drive: (page: number, is_taken: boolean) => void;
  /** Sends what the candidate does on the canvas to the page they have. */
  send: (hand: Hand) => void;
};

const isMove = (hand: Hand | undefined) => hand?.type === "mouse" && hand.action === "mouseMoved";

function isSame(one: Shown | undefined, other: Shown | undefined): boolean {
  return one?.page === other?.page && one?.width === other?.width && one?.height === other?.height;
}

/** Brings the pictures of 1 live page to the window. The core makes them only while a canvas in a visible window shows them. */
export function startLive(): LiveStore {
  const watchers = new Set<() => void>();
  let state: LiveState = { pages: [] };
  let isOpen = false;
  let turn = Promise.resolve();
  let canvas: HTMLCanvasElement | undefined;
  let wanted: Shown | undefined;
  let shown: Shown | undefined;
  let isListening = false;
  let newest: Frame | undefined;
  let isDrawing = false;
  let hands: Hand[] = [];

  function show(next: Partial<LiveState>): void {
    state = { ...state, ...next };
    for (const changed of watchers) {
      changed();
    }
  }

  function fail(error: unknown): void {
    reportError(error);
    show({ failed: { error, retry } });
  }

  async function load(): Promise<void> {
    try {
      show(await call("browser.pages", {}));
    } catch (error: unknown) {
      fail(error);
    }
  }

  async function bring(): Promise<void> {
    const next = document.visibilityState === "visible" ? wanted : undefined;
    if (isSame(next, shown)) return;
    shown = next;
    try {
      if (!isListening) await frames(got);
      isListening = true;
      await (next === undefined ? call("browser.hide", {}) : call("browser.show", next));
    } catch (error: unknown) {
      if (next === undefined) reportError(error);
      else fail(error);
    }
  }

  function inTurn(work: () => Promise<void>): void {
    turn = turn.then(work);
  }

  function drive(page: number, is_taken: boolean): void {
    inTurn(() => call(is_taken ? "browser.take_control" : "browser.hand_back", { page }).then(load, (error: unknown) => {
      if (error instanceof CoreError && error.code === "stopped_before_submit") show({ withheld: page });
      else fail(error);
    }));
  }

  async function push(): Promise<void> {
    const events = hands;
    hands = [];
    const page = state.pages.find(({ id, is_taken }) => is_taken && id === wanted?.page);
    if (page !== undefined) await call("browser.input", { page: page.id, events }).catch(fail);
  }

  function retry(): void {
    show({ failed: undefined });
    shown = undefined;
    inTurn(load);
    inTurn(bring);
  }

  function got(frame: Frame): void {
    newest = frame;
    if (!isDrawing) void draw();
  }

  async function draw(): Promise<void> {
    isDrawing = true;
    try {
      while (newest !== undefined) {
        const { page, jpeg } = newest;
        newest = undefined;
        const picture = await createImageBitmap(jpeg);
        if (canvas !== undefined && page === wanted?.page) {
          canvas.width = picture.width;
          canvas.height = picture.height;
          const pen = canvas.getContext("2d");
          if (pen === null) throw new Error("the canvas of the live page has no pen");
          pen.drawImage(picture, 0, 0);
          show({ drawn: page, failed: undefined });
        }
        picture.close();
      }
    } catch (error: unknown) {
      fail(error);
    }
    isDrawing = false;
  }

  on("browser.pages_changed", () => {
    if (isOpen) inTurn(load);
  }).catch(reportError);
  document.addEventListener("visibilitychange", () => inTurn(bring));

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open() {
      isOpen = true;
      inTurn(load);
    },
    drive,
    send(hand) {
      if (isMove(hand) && isMove(hands.at(-1))) hands.pop();
      else if (hands.length === 0) inTurn(push);
      hands.push(hand);
    },
    watch(page, onto) {
      canvas = onto;
      const room = new ResizeObserver(([entry]) => {
        if (entry === undefined) return;
        const { width, height } = entry.contentRect;
        wanted = { page, width: Math.round(width * devicePixelRatio), height: Math.round(height * devicePixelRatio) };
        inTurn(bring);
      });
      room.observe(onto);
      return () => {
        room.disconnect();
        if (state.pages.some(({ id, application_id, is_taken }) => is_taken && application_id !== null && id === page)) drive(page, false);
        if (canvas !== onto) return;
        canvas = undefined;
        wanted = undefined;
        show({ drawn: undefined, failed: undefined });
        inTurn(bring);
      };
    },
  };
}
