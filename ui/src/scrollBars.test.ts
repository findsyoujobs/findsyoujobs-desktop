/** @vitest-environment jsdom */
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { quietScrollBars } from "./scrollBars";
import { fakeDisplay } from "./tests/fakes";

type Bar = { area: Element; frames: PropertyIndexedKeyframes; lasts: number; state: "plays" | "held"; currentTime: number };

let bars: Bar[];
let list: HTMLElement;

/** An area with its content in 390 by 400 px and a scroll bar of 10 px at its right edge. */
function area(contentHeight: number): HTMLElement {
  const made = document.body.appendChild(document.createElement("div"));
  made.getBoundingClientRect = () => new DOMRect(100, 50, 400, 400);
  for (const [name, value] of Object.entries({ clientWidth: 390, clientHeight: 400, scrollWidth: 390, scrollHeight: contentHeight })) {
    Object.defineProperty(made, name, { value });
  }
  return made;
}

function point(target: Element, clientX: number): void {
  target.dispatchEvent(new MouseEvent("pointermove", { bubbles: true, clientX, clientY: 200 }));
}

beforeAll(quietScrollBars);

beforeEach(() => {
  fakeDisplay();
  bars = [];
  document.body.innerHTML = "";
  Object.assign(HTMLElement.prototype, {
    animate(this: Element, frames: PropertyIndexedKeyframes, lasts: number) {
      const bar: Bar = { area: this, frames, lasts, state: "plays", currentTime: 0 };
      bars.push(bar);
      return Object.assign(bar, { play: () => (bar.state = "plays"), pause: () => (bar.state = "held") });
    },
  });
  list = area(2000);
});

afterEach(() => {
  document.documentElement.dispatchEvent(new Event("pointerleave"));
  vi.unstubAllGlobals();
});

test("ui.md section 3.3: at rest no bar shows, and a scroll shows the bar of its own area for 1 second, then fades it", () => {
  const other = area(2000);
  point(list, 200);
  expect(bars).toEqual([]);

  list.dispatchEvent(new Event("scroll"));
  expect(bars).toMatchObject([{ area: list, lasts: 1240, state: "plays" }]);
  expect(bars[0]?.frames).toMatchObject({ "--bar": ["var(--ringStrong)", "var(--ringStrong)", "transparent"], offset: [0, 1000 / 1240, 1], easing: "ease" });

  other.dispatchEvent(new Event("scroll"));
  expect(bars.map(({ area }) => area)).toEqual([list, other]);
});

test("each further scroll starts the second again", () => {
  list.dispatchEvent(new Event("scroll"));
  for (const bar of bars) bar.currentTime = 900;
  list.dispatchEvent(new Event("scroll"));
  expect(bars).toMatchObject([{ currentTime: 0, state: "plays" }]);
});

test("the bar stays while the pointer is on it, also through a scroll, and fades once the pointer is off", () => {
  point(list, 495);
  expect(bars).toMatchObject([{ area: list, state: "held", currentTime: 0 }]);
  list.dispatchEvent(new Event("scroll"));
  expect(bars).toMatchObject([{ state: "held" }]);
  point(list, 300);
  expect(bars).toMatchObject([{ state: "plays", currentTime: 0 }]);
});

test("a pointer that leaves the window lets the bar fade", () => {
  point(list, 495);
  document.documentElement.dispatchEvent(new Event("pointerleave"));
  expect(bars).toMatchObject([{ state: "plays" }]);
});

test("an area with nothing to scroll has no bar to show", () => {
  point(area(400), 495);
  expect(bars).toEqual([]);
});

test("with prefers-reduced-motion, the bar goes without a fade", () => {
  fakeDisplay({ calm: true });
  list.dispatchEvent(new Event("scroll"));
  expect(bars[0]?.frames.easing).toBe("step-end");
});
