/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { afterEach, expect, test, vi } from "vitest";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "./tests/fakes";

async function launch(core: FakeCore = fakeCore(), display = fakeDisplay()) {
  mockIPC(core.answer);
  await openPage();
  await screen.findByRole("navigation", { name: "Screens" });
  return { core, display };
}

function classes(element: Element | null | undefined): string[] {
  return [...(element?.classList ?? [])];
}

function frame(): Element | null | undefined {
  return document.getElementById("root")?.firstElementChild;
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test.each([
  [1280, "grid-cols-[216px_minmax(0,1fr)]"],
  [1024, "grid-cols-[68px_minmax(0,1fr)]"],
])("ui.md section 4.1: at %s px the busy screen and the sidebar share their columns", async (width, sidebar) => {
  const core = fakeCore();
  let open = (): void => undefined;
  core.holds.set(
    "settings.get",
    new Promise<void>((resolve) => {
      open = resolve;
    }),
  );
  mockIPC(core.answer);
  fakeDisplay({ width });
  await openPage();
  await screen.findByRole("main");
  expect(classes(frame())).toEqual(expect.arrayContaining(["grid", "h-screen", sidebar]));
  open();
  await screen.findByRole("navigation", { name: "Screens" });
  expect(classes(frame())).toEqual(expect.arrayContaining(["grid", "h-screen", sidebar]));
});

test.each([
  [1280, "justify-start", "52", "37"],
  [1024, "justify-center", "44", "31"],
])("ui.md section 4.1: at %s px the sidebar lines up with %s, and Casey is %s by %s", async (width, justify, casey, height) => {
  await launch(fakeCore(), fakeDisplay({ width }));
  const sidebar = screen.getByRole("navigation", { name: "Screens" });
  expect(classes(sidebar.firstElementChild)).toEqual(expect.arrayContaining(["flex", justify]));
  expect(classes(within(sidebar).getByRole("button", { name: "Settings" }))).toEqual(expect.arrayContaining(["flex", "bg-navSel", "text-accText", justify]));
  const drawing = sidebar.querySelector("svg");
  expect([drawing?.getAttribute("width"), drawing?.getAttribute("height")]).toEqual([casey, height]);
  expect(drawing?.getAttribute("aria-hidden")).toBe("true");
});

test("ui.md section 3.4: Casey is drawn in its outline, latches and blush, with every shape coloured", async () => {
  await launch();
  const shapes = [...(screen.getByRole("navigation", { name: "Screens" }).querySelector("svg")?.querySelectorAll("*") ?? [])];
  const colours = shapes.flatMap((shape) => ["fill", "stroke"].map((paint) => shape.getAttribute(paint)).filter((value) => value !== null));
  expect([...new Set(colours)].sort()).toEqual(
    ["#1F2328", "#F2C14E", "#FF5A4A", "#D9955B", "#B06B3A", "#8A4F27", "#F7DEC0", "#FBE3A0", "#fff", "rgba(0,0,0,.16)", "rgba(190,236,255,.6)"].sort(),
  );
});
