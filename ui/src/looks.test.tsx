/** @vitest-environment jsdom */
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { Casey } from "./Casey";

function casey(width: number): SVGSVGElement | null {
  const host = document.createElement("div");
  host.innerHTML = renderToStaticMarkup(<Casey width={width} />);
  return host.querySelector("svg");
}

test.each([
  [52, "37"],
  [44, "31"],
])("ui.md section 4.1: Casey drawn %s px wide is %s px tall, and a screen reader skips it", (width, height) => {
  const drawing = casey(width);
  expect([drawing?.getAttribute("width"), drawing?.getAttribute("height")]).toEqual([String(width), height]);
  expect(drawing?.getAttribute("aria-hidden")).toBe("true");
});

test("ui.md section 3.4: Casey is drawn in its outline, latches and blush, with every shape coloured", () => {
  const shapes = [...(casey(52)?.querySelectorAll("*") ?? [])];
  const colours = shapes.flatMap((shape) => ["fill", "stroke"].map((paint) => shape.getAttribute(paint)).filter((value) => value !== null));
  expect([...new Set(colours)].sort()).toEqual(
    ["#1F2328", "#F2C14E", "#FF5A4A", "#D9955B", "#B06B3A", "#8A4F27", "#F7DEC0", "#FBE3A0", "#fff", "rgba(0,0,0,.16)", "rgba(190,236,255,.6)"].sort(),
  );
});
