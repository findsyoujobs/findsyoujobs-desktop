/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, test, vi } from "vitest";
import { Casey, Face, type FaceState, type Pose } from "./Casey";
import { Icon, type IconName } from "./icons";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "./tests/fakes";

async function launch(core: FakeCore = fakeCore(), display = fakeDisplay()) {
  mockIPC(core.answer);
  await openPage();
  const user = userEvent.setup();
  await openSettings(user);
  return { core, user };
}

function classes(element: Element | null | undefined): string[] {
  return [...(element?.classList ?? [])];
}

function frame(): Element | null | undefined {
  return document.getElementById("root")?.firstElementChild;
}

function host(drawing: ReactElement): HTMLElement {
  const page = document.createElement("div");
  page.innerHTML = renderToStaticMarkup(drawing);
  return page;
}

function drawn(name: IconName, size: number): string {
  return host(<Icon name={name} size={size} />).innerHTML;
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test.each([
  [1280, "grid-cols-[216px_minmax(0,1fr)]", "grid-cols-[236px_minmax(0,1fr)]"],
  [1024, "grid-cols-[68px_minmax(0,1fr)]", "grid-cols-[212px_minmax(0,1fr)]"],
])("ui.md section 4.1: at %s px the busy screen and Settings share the sidebar's column", async (width, sidebar, sections) => {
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
  await openSettings(userEvent.setup());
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

test("ui.md section 3.4: each mood of the chat has its own face and arms, without the lens", () => {
  const moods: Pose[] = ["wink", "joy", "think", "calm"];
  const drawings = moods.map((pose) => host(<Casey width={96} pose={pose} />).querySelector("svg"));
  expect(new Set(drawings.map((drawing) => drawing?.innerHTML)).size).toBe(4);
  expect(drawings.map((drawing) => [drawing?.getAttribute("height"), drawing?.innerHTML.includes("rgba(190,236,255,.6)")])).toEqual(moods.map(() => ["84", false]));
});

test("ui.md section 3.4: the 12 faces differ in their hue, and each state has its own mark", () => {
  const states: FaceState[] = ["idle", "open", "unread", "working"];
  const face = (number: number, state: FaceState) => host(<Face face={number} size={40} state={state} />).querySelector("span");
  expect(Array.from({ length: 12 }, (_, number) => face(number, "idle")?.style.getPropertyValue("--hue"))).toEqual(["15", "45", "75", "105", "135", "165", "195", "225", "255", "285", "315", "345"]);
  expect(states.map((state) => classes(face(0, state)))).toEqual([["face"], ["face", "face-open"], ["face", "face-unread"], ["face", "face-working"]]);
});

test.each([
  ["light", "Light", "translate-x-0"],
  ["system", "System", "translate-x-full"],
  ["dark", "Dark", "translate-x-[200%]"],
] as const)("ui.md section 3.3: with %s chosen, the pill sits under %s and only its words are in ink", async (theme, chosen, slide) => {
  await launch(fakeCore({ settings: { theme } }));
  const picker = screen.getByRole("radiogroup", { name: "How it looks" });
  expect(classes(picker)).toContain("grid-cols-3");
  expect(classes(picker.firstElementChild)).toEqual(expect.arrayContaining(["absolute", "bg-segOn", "w-[calc((100%-6px)/3)]", slide]));
  for (const radio of within(picker).getAllByRole<HTMLInputElement>("radio")) {
    const label = radio.closest("label");
    expect(classes(label)).toEqual(expect.arrayContaining(["flex", label?.textContent === chosen ? "text-ink" : "text-ink2"]));
    expect(classes(label)).not.toContain(label?.textContent === chosen ? "text-ink2" : "text-ink");
  }
});

test.each([
  ["hour", "translate-x-0"],
  ["app_open", "translate-x-[300%]"],
  ["off", "translate-x-[400%]"],
] as const)("with a scan %s, the pill is a fifth of the control and sits under the choice", async (scan_every, slide) => {
  const { user } = await launch(fakeCore({ prefs: { scan_every } }));
  await user.click(within(screen.getByRole("navigation", { name: "Settings sections" })).getByRole("button", { name: "Job search" }));
  const picker = await screen.findByRole("radiogroup", { name: "Look for new jobs" });
  expect(classes(picker)).toContain("grid-cols-5");
  expect(classes(picker.firstElementChild)).toEqual(expect.arrayContaining(["w-[calc((100%-6px)/5)]", slide]));
});

test("the theme picker draws a sun, a gear and a moon, and the Settings nav a gear, a spark, a lens, a briefcase, people twice, an envelope and an i", async () => {
  await launch();
  const themes = screen.getByRole("radiogroup", { name: "How it looks" });
  expect([...themes.querySelectorAll("label svg")].map((icon) => icon.outerHTML)).toEqual([drawn("sun", 14), drawn("gear", 14), drawn("moon", 14)]);
  const sections = screen.getByRole("navigation", { name: "Settings sections" });
  expect([...sections.querySelectorAll("svg")].map((icon) => icon.outerHTML)).toEqual([drawn("gear", 16), drawn("spark", 16), drawn("search", 16), drawn("briefcase", 16), drawn("people", 16), drawn("people", 16), drawn("mail", 16), drawn("info", 16)]);
});

test("ui.md section 3.1: the chosen Settings section is the 1 on accSoft, and moves with the choice", async () => {
  const { user } = await launch();
  const nav = within(screen.getByRole("navigation", { name: "Settings sections" }));
  const general = nav.getByRole("button", { name: "General" });
  const about = nav.getByRole("button", { name: "About" });
  const chosen = ["flex", "bg-accSoft", "font-bold", "text-accText"];
  const other = ["flex", "font-semibold", "text-ink2"];
  expect(classes(general)).toEqual(expect.arrayContaining(chosen));
  expect(classes(about)).toEqual(expect.arrayContaining(other));
  expect(classes(about)).not.toContain("bg-accSoft");

  await user.click(about);
  await screen.findByRole("heading", { name: "About", level: 2 });
  expect(classes(about)).toEqual(expect.arrayContaining(chosen));
  expect(classes(general)).toEqual(expect.arrayContaining(other));
  expect(classes(general)).not.toContain("bg-accSoft");
});

test("a row without an icon or a second line draws neither", async () => {
  await launch();
  for (const title of ["The app's language", "Your country", "How it looks"]) {
    const words = screen.getByText(title);
    expect(words.parentElement?.previousElementSibling).toBeNull();
    expect(words.parentElement?.childElementCount).toBe(1);
  }
});

test("About draws each row's icon, and accents only the version's", async () => {
  const { user } = await launch();
  await user.click(screen.getByRole("button", { name: "About" }));
  const about = within(await screen.findByRole("region", { name: "About" }));
  const rows = ["finds you jobs", "Licence", "Fonts and data"].map((title) => about.getByText(title).closest("p")?.parentElement);
  const boxes = rows.map((words) => words?.previousElementSibling);
  expect(boxes.map((box) => box?.innerHTML)).toEqual([drawn("info", 16), drawn("doc", 16), drawn("people", 16)]);
  expect(classes(boxes[0])).toEqual(expect.arrayContaining(["grid", "bg-accSoft", "text-accText"]));
  for (const box of boxes.slice(1)) {
    expect(classes(box)).toEqual(expect.arrayContaining(["grid", "bg-fill", "text-ink3"]));
    expect(classes(box)).not.toContain("bg-accSoft");
  }
  expect(rows.map((words) => words?.lastElementChild?.tagName)).toEqual(["P", "P", "P"]);
});
