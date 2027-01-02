import { CoreError, call, type Frame, frames, type Input, on } from "../api/client";
import type { Hand, LivePage, RunSteps, ScanRun } from "../api/types";

type Shown = Input<"browser.show">;
type Failed = { error: unknown; retry: () => void };
/** What the app last had on the screen for an application whose browser rests: the picture of its form, or its resume. */
type Last = { is: "picture"; picture: ImageBitmap; at: number } | { is: "paper"; html: string };
/** The pages that runs work on, and what the app knows of the application on the screen. `drawn` is the page whose picture is on the canvas, and `withheld` the page of a test run that the candidate asked for. */
export type LiveState = { pages: readonly LivePage[]; scan: ScanRun | null; drawn?: number | undefined; withheld?: number; failed?: Failed | undefined; steps?: RunSteps | undefined; last?: Last | undefined; resume?: string | undefined; unread?: Failed | undefined };
export type LiveStore = {
  read: () => LiveState;
  subscribe: (changed: () => void) => () => void;
  /** Keeps the steps of an application as they are now, until the function it returns runs. */
  follow: (application: string) => () => void;
  /** Draws a page on `canvas`, no larger than `room`, until the function it returns runs. */
  watch: (page: number, canvas: HTMLCanvasElement, room: HTMLElement) => () => void;
  /** Shows the resume of the application in place of its page, or takes it away. */
  reading: (isReading: boolean) => void;
  /** Makes the app stop before it presses Submit for an application, or takes that back. */
  pause: (application: string, is_on: boolean) => void;
  /** Gives a page to the candidate, or back to the app. */
  drive: (page: number, is_taken: boolean) => void;
  /** Sends what the candidate does on the canvas to the page they have. */
  send: (hand: Hand) => void;
};

const isMove = (hand: Hand | undefined) => hand?.type === "mouse" && hand.action === "mouseMoved";

function isSame(one: Shown | undefined, other: Shown | undefined): boolean {
  return one?.page === other?.page && one?.width === other?.width && one?.height === other?.height;
}

/** Draws a picture in its own size. The window's policy blocks an `img` whose bytes come from the core. */
export function paint(canvas: HTMLCanvasElement, picture: ImageBitmap): void {
  canvas.width = picture.width;
  canvas.height = picture.height;
  const pen = canvas.getContext("2d");
  if (pen === null) throw new Error("the canvas has no pen");
  pen.drawImage(picture, 0, 0);
}

/** Brings the pictures of 1 live page to the window. The core makes them only while a canvas in a visible window shows them. */
export function startLive(): LiveStore {
  const watchers = new Set<() => void>();
  let state: LiveState = { pages: [], scan: null };
  let turn = Promise.resolve();
  let canvas: HTMLCanvasElement | undefined;
  let wanted: Shown | undefined;
  let shown: Shown | undefined;
  let isListening = false;
  let newest: Frame | undefined;
  let isDrawing = false;
  let hands: Hand[] = [];
  let followed: string | undefined;
  let isReading = false;
  let isStale = false;
  let held: string | undefined;
  let isScanStale = false;
  let isReadingScan = false;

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

  async function rest(id: string, run: RunSteps): Promise<Last | undefined> {
    if (run.steps.length > 0 && run.ended_at === null) return undefined;
    const { picture } = await call("apply.picture", { id });
    if (picture !== null) {
      const png = Uint8Array.from(atob(picture.png), (letter) => letter.charCodeAt(0));
      return { is: "picture", picture: await createImageBitmap(new Blob([png])), at: picture.at };
    }
    const { document } = await call("documents.get", { id });
    return document === null ? undefined : { is: "paper", html: document.html };
  }

  /** Reads the steps once more after any change that comes while it reads, however many come. */
  async function read(): Promise<void> {
    isStale = true;
    if (isReading) return;
    isReading = true;
    while (isStale && followed !== undefined) {
      isStale = false;
      const id = followed;
      try {
        const steps = await call("apply.steps", { id });
        if (id === followed) show({ steps, unread: undefined });
        const newest = `${id} ${steps.ended_at} ${steps.steps.length}`;
        if (held === newest) continue;
        const last = await rest(id, steps);
        if (id !== followed) continue;
        held = newest;
        show({ last });
      } catch (error: unknown) {
        reportError(error);
        if (id === followed) show({ unread: { error, retry: () => void read() } });
      }
    }
    isReading = false;
  }

  /** Asks once more after any change that comes while it asks. A scan of 366 boards changes more often than the window can ask. */
  async function readScan(): Promise<void> {
    isScanStale = true;
    if (isReadingScan) return;
    isReadingScan = true;
    while (isScanStale) {
      isScanStale = false;
      try {
        show(await call("scan.steps", {}));
      } catch (error: unknown) {
        reportError(error);
      }
    }
    isReadingScan = false;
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

  async function open(id: string): Promise<void> {
    try {
      const { document } = await call("documents.get", { id });
      if (id === followed && document !== null) show({ resume: document.html, unread: undefined });
    } catch (error: unknown) {
      reportError(error);
      if (id === followed) show({ unread: { error, retry: () => void open(id) } });
    }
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
          paint(canvas, picture);
          show({ drawn: page, failed: undefined });
        }
        picture.close();
      }
    } catch (error: unknown) {
      fail(error);
    }
    isDrawing = false;
  }

  inTurn(load);
  void readScan();
  on("scan.changed", () => void readScan()).catch(reportError);
  on("browser.pages_changed", () => {
    inTurn(load);
    void read();
  }).catch(reportError);
  on("operation.changed", ({ kind, progress }) => {
    if (kind !== "apply" && kind !== "tailor") return;
    if (progress === null) held = undefined;
    void read();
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
    follow(application) {
      followed = application;
      held = undefined;
      show({ steps: undefined, last: undefined, resume: undefined, unread: undefined });
      void read();
      return () => {
        if (followed === application) followed = undefined;
      };
    },
    reading(isReading) {
      if (!isReading) show({ resume: undefined });
      else if (followed !== undefined) void open(followed);
    },
    pause: (id, is_on) => inTurn(() => call("apply.pause", { id, is_on }).then(load, fail)),
    drive,
    send(hand) {
      if (isMove(hand) && isMove(hands.at(-1))) hands.pop();
      else if (hands.length === 0) inTurn(push);
      hands.push(hand);
    },
    watch(page, onto, room) {
      canvas = onto;
      const sizes = new ResizeObserver(([entry]) => {
        if (entry === undefined) return;
        const { width, height } = entry.contentRect;
        wanted = { page, width: Math.round(width * devicePixelRatio), height: Math.round(height * devicePixelRatio) };
        inTurn(bring);
      });
      sizes.observe(room);
      return () => {
        sizes.disconnect();
        if (state.pages.some(({ id, application_id, is_taken, pause }) => is_taken && pause !== "reached" && application_id !== null && id === page)) drive(page, false);
        if (canvas !== onto) return;
        canvas = undefined;
        wanted = undefined;
        show({ drawn: undefined, failed: undefined });
        inTurn(bring);
      };
    },
  };
}
