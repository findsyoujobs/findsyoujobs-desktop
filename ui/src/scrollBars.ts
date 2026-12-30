const shownFor = 1000;
const fadesFor = 240;
const color = "var(--ringStrong)";
const bars = new WeakMap<Element, Animation>();
let pointed: Element | undefined;

function fade(area: Element): Animation {
  const isCalm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const duration = shownFor + fadesFor;
  return area.animate({ "--bar": [color, color, "transparent"], offset: [0, shownFor / duration, 1], easing: isCalm ? "step-end" : "ease" }, duration);
}

/** Shows the scroll bars of `area`. They fade once it rests and the pointer is off them. */
function show(area: Element): void {
  const bar = bars.get(area) ?? fade(area);
  bars.set(area, bar);
  bar.currentTime = 0;
  if (area === pointed) bar.pause();
  else bar.play();
}

/** The area whose scroll bar is under the pointer. A bar lies between the area's content and its edge. */
function areaAt({ target, clientX, clientY }: PointerEvent): Element | undefined {
  if (!(target instanceof Element)) return undefined;
  const { clientLeft, clientTop, clientWidth, clientHeight, scrollWidth, scrollHeight } = target;
  const { left, top } = target.getBoundingClientRect();
  const x = clientX - left - clientLeft;
  const y = clientY - top - clientTop;
  const scrolls = scrollWidth > clientWidth || scrollHeight > clientHeight;
  return scrolls && (x < 0 || x >= clientWidth || y >= clientHeight) ? target : undefined;
}

function point(area: Element | undefined): void {
  if (area === pointed) return;
  const last = pointed;
  pointed = area;
  if (last) show(last);
  if (area) show(area);
}

/** Hides every scroll bar until its area scrolls or the pointer is on it. index.css draws a bar in the colour `--bar`. */
export function quietScrollBars(): void {
  document.addEventListener("scroll", ({ target }) => {
    if (target instanceof Element) show(target);
  }, { capture: true, passive: true });
  document.addEventListener("pointermove", (event) => point(areaAt(event)), { passive: true });
  document.documentElement.addEventListener("pointerleave", () => point(undefined));
}
