/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, test, vi } from "vitest";
import { Icon, type IconName } from "./icons";
import { type FakeCore, fakeCore, fakeDisplay, openPage } from "./tests/fakes";

async function launch(core: FakeCore = fakeCore(), display = fakeDisplay()) {
  mockIPC(core.answer);
  await openPage();
  await screen.findByRole("heading", { name: "General", level: 2 });
  return { core };
}

function classes(element: Element | null | undefined): string[] {
  return [...(element?.classList ?? [])];
}

function frame(): Element | null | undefined {
  return document.getElementById("root")?.firstElementChild;
}

function drawn(name: IconName, size: number): string {
  const host = document.createElement("div");
  host.innerHTML = renderToStaticMarkup(<Icon name={name} size={size} />);
  return host.innerHTML;
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test.each([
  [1280, "grid-cols-[216px_minmax(0,1fr)]", "grid-cols-[236px_minmax(0,1fr)]"],
  [1024, "grid-cols-[68px_minmax(0,1fr)]", "grid-cols-[212px_minmax(0,1fr)]"],
])("ui.md section 4.1: at %s px the busy screen and Settings share their columns", async (width, sidebar, sections) => {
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
  const busy = await screen.findByRole("main");
  expect(classes(frame())).toEqual(expect.arrayContaining(["grid", "h-screen", sidebar]));
  expect(classes(busy)).toEqual(expect.arrayContaining(["grid", sections]));
  open();
  await screen.findByRole("heading", { name: "General", level: 2 });
  expect(classes(frame())).toEqual(expect.arrayContaining(["grid", "h-screen", sidebar]));
  expect(classes(screen.getByRole("main"))).toEqual(expect.arrayContaining(["grid", sections]));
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

test.each([
  ["light", "Light", "translate-x-0"],
  ["system", "System", "translate-x-full"],
  ["dark", "Dark", "translate-x-[200%]"],
] as const)("ui.md section 3.3: with %s chosen, the pill sits under %s and only its words are in ink", async (theme, chosen, slide) => {
  await launch(fakeCore({ settings: { theme } }));
  const picker = screen.getByRole("radiogroup", { name: "How it looks" });
  expect(classes(picker.firstElementChild)).toEqual(expect.arrayContaining(["absolute", "bg-segOn", slide]));
  for (const radio of within(picker).getAllByRole<HTMLInputElement>("radio")) {
    const label = radio.closest("label");
    expect(classes(label)).toEqual(expect.arrayContaining(["flex", label?.textContent === chosen ? "text-ink" : "text-ink2"]));
    expect(classes(label)).not.toContain(label?.textContent === chosen ? "text-ink2" : "text-ink");
  }
});

test("the theme picker draws a sun, a gear and a moon, and the Settings nav a gear", async () => {
  await launch();
  const themes = screen.getByRole("radiogroup", { name: "How it looks" });
  expect([...themes.querySelectorAll("label svg")].map((icon) => icon.outerHTML)).toEqual([drawn("sun", 14), drawn("gear", 14), drawn("moon", 14)]);
  const sections = screen.getByRole("navigation", { name: "Settings sections" });
  expect([...sections.querySelectorAll("svg")].map((icon) => icon.outerHTML)).toEqual([drawn("gear", 16)]);
});

test("ui.md section 3.1: the chosen Settings section is the 1 on accSoft", async () => {
  await launch();
  const general = within(screen.getByRole("navigation", { name: "Settings sections" })).getByRole("button", { name: "General" });
  expect(classes(general)).toEqual(expect.arrayContaining(["flex", "bg-accSoft", "font-bold", "text-accText"]));
});

test("a row without an icon or a second line draws neither", async () => {
  await launch();
  for (const title of ["The app's language", "How it looks"]) {
    const words = screen.getByText(title);
    expect(words.parentElement?.previousElementSibling).toBeNull();
    expect(words.parentElement?.childElementCount).toBe(1);
  }
});
