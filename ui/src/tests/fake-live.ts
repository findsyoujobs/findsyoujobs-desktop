import { vi } from "vitest";
import type { Input } from "../api/client";
import type { LivePage, ScanRun } from "../api/types";

type Channel = { onmessage: (message: ArrayBuffer) => void };

/** The live pages of a fake core, and the channel their pictures come through. */
export function fakeLive() {
  let pages: LivePage[] = [];
  let scan: ScanRun | null = null;
  let shown: Input<"browser.show"> | undefined;
  let channel: Channel | undefined;

  function driven(input: unknown, is_taken: boolean): object {
    const { page } = input as Input<"browser.take_control">;
    pages = pages.map((one) => (one.id === page ? { ...one, is_taken, pause: is_taken ? one.pause : "no" } : one));
    return {};
  }

  return {
    shown: () => shown,
    hold(...open: LivePage[]): void {
      pages = open;
    },
    scans(run: ScanRun): void {
      scan = run;
    },
    connect(to: Channel): void {
      if (channel !== undefined) throw new Error("the window asked for the pictures twice");
      channel = to;
    },
    /** Sends 1 picture as the core does. `jpeg` stands for its bytes. */
    send(page: number, jpeg: string): void {
      const bytes = new TextEncoder().encode(jpeg);
      const message = new Uint8Array(4 + bytes.length);
      new DataView(message.buffer).setUint32(0, page);
      message.set(bytes, 4);
      channel?.onmessage(message.buffer);
    },
    run(name: string, input: unknown): unknown {
      switch (name) {
        case "browser.pages":
          return { pages };
        case "scan.steps":
          return { scan };
        case "apply.steps":
          return { ended_at: null, may_be_out: false, pause: null, steps: [] };
        case "apply.picture":
          return { picture: null };
        case "browser.show":
          shown = input as Input<"browser.show">;
          return {};
        case "browser.hide":
          shown = undefined;
          return {};
        case "browser.take_control":
          return driven(input, true);
        case "browser.hand_back":
          return driven(input, false);
        case "apply.pause": {
          const { id, is_on } = input as Input<"apply.pause">;
          pages = pages.map((one) => (one.application_id === id ? { ...one, pause: is_on ? "asked" : "no" } : one));
          return {};
        }
        case "browser.input":
          return {};
        default:
          return undefined;
      }
    },
  };
}

/** Gives jsdom a screen: room for the live page, and pictures that the canvas draws. */
export function fakeScreen(first: { width: number; height: number }) {
  const observers = new Map<Element, ResizeObserver>();
  const drawn: string[] = [];
  let size = first;
  let hidden = false;

  class FakeObserver implements ResizeObserver {
    constructor(private readonly told: ResizeObserverCallback) {}

    tell(element: Element, room: { width: number; height: number }): void {
      this.told([{ target: element, contentRect: room } as ResizeObserverEntry], this);
    }

    observe(element: Element): void {
      observers.set(element, this);
      this.tell(element, first);
    }

    unobserve(element: Element): void {
      observers.delete(element);
    }

    disconnect(): void {
      for (const [element, observer] of observers) {
        if (observer === this) observers.delete(element);
      }
    }
  }

  vi.stubGlobal("ResizeObserver", FakeObserver);
  vi.spyOn(HTMLCanvasElement.prototype, "clientWidth", "get").mockImplementation(() => size.width);
  vi.spyOn(HTMLCanvasElement.prototype, "clientHeight", "get").mockImplementation(() => size.height);
  HTMLCanvasElement.prototype.setPointerCapture = () => undefined;
  vi.stubGlobal("devicePixelRatio", 2);
  vi.stubGlobal("createImageBitmap", async (jpeg: Blob) => {
    const words = await jpeg.text();
    if (words === "broken") throw new Error("the picture is broken");
    return { words, width: 756, height: 469, close: () => undefined };
  });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation((() => ({ drawImage: ({ words }: { words: string }) => drawn.push(words) })) as never);
  vi.spyOn(document, "visibilityState", "get").mockImplementation(() => (hidden ? "hidden" : "visible"));

  return {
    drawn,
    resize(room: { width: number; height: number }): void {
      size = room;
      for (const [element, observer] of observers) (observer as FakeObserver).tell(element, room);
    },
    hide(now: boolean): void {
      hidden = now;
      document.dispatchEvent(new Event("visibilitychange"));
    },
  };
}
