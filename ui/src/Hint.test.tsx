/** @vitest-environment jsdom */
import { screen } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { flushSync } from "react-dom";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, test, vi } from "vitest";
import { Hint } from "./Hint";
import { hintOf } from "./tests/hints";

const words = "Writes a resume. Costs nothing.";
let root: Root;

function show(says = words, dir = "ltr"): void {
  flushSync(() =>
    root.render(
      <div dir={dir} style={{ direction: dir === "rtl" ? "rtl" : "ltr" }}>
        <Hint words={says}>
          {(hint) => (
            <button type="button" aria-describedby={hint}>
              Start
            </button>
          )}
        </Hint>
        <button type="button">Next</button>
      </div>,
    ),
  );
}

function launch(): ReturnType<typeof userEvent.setup> {
  const page = document.createElement("div");
  document.body.replaceChildren(page);
  root = createRoot(page);
  show();
  return userEvent.setup();
}

const start = (): HTMLElement => screen.getByRole("button", { name: "Start" });

/** Gives the button and the hint a place and a size, because jsdom draws nothing. */
function draw(button: { left: number; top: number }, hint = { width: 280, height: 60 }): void {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (this.role === "tooltip") return new DOMRect(0, 0, hint.width, hint.height);
    return new DOMRect(button.left, button.top, 120, 38);
  });
}

const place = (): string => screen.getByRole("tooltip").style.inset;

afterEach(() => {
  root.unmount();
  vi.restoreAllMocks();
});

test("the hint stays shut until the pointer comes, waits for it to rest, and leaves with it", async () => {
  const user = launch();
  expect(hintOf(start())).toBe(words);
  expect(screen.queryByRole("tooltip")).toBeNull();
  await user.hover(start());
  expect(screen.getByRole("tooltip").textContent).toBe(words);
  expect(screen.getByRole("tooltip").classList).toContain("after-a-rest");
  await user.hover(screen.getByRole("tooltip"));
  expect(screen.getByRole("tooltip")).toBeTruthy();
  await user.unhover(screen.getByRole("tooltip"));
  expect(screen.queryByRole("tooltip")).toBeNull();
});

test("the hint shows at once when the Tab key reaches the button, and shuts when the key goes on", async () => {
  const user = launch();
  await user.tab();
  expect(document.activeElement).toBe(start());
  expect(screen.getByRole("tooltip").classList).not.toContain("after-a-rest");
  await user.tab();
  expect(screen.queryByRole("tooltip")).toBeNull();
});

test("a focus that the keyboard did not bring shows no hint", () => {
  launch();
  const button = start();
  const matches = vi.spyOn(button, "matches").mockReturnValue(false);
  flushSync(() => button.focus());
  expect(matches).toHaveBeenCalledWith(":focus-visible");
  expect(screen.queryByRole("tooltip")).toBeNull();
});

test("a press shuts the hint", async () => {
  const user = launch();
  await user.hover(start());
  await user.click(start());
  expect(screen.queryByRole("tooltip")).toBeNull();
});

test("Escape shuts the hint and goes no further, and the next Escape does", async () => {
  const user = launch();
  const heard = vi.fn<(isHandled: boolean) => void>();
  const hear = (event: Event): void => heard(event.defaultPrevented);
  document.addEventListener("keydown", hear);
  await user.hover(start());
  await user.keyboard("a");
  expect(heard.mock.calls).toEqual([[false]]);
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("tooltip")).toBeNull();
  expect(heard.mock.calls).toEqual([[false]]);
  await user.keyboard("{Escape}");
  expect(heard.mock.calls).toEqual([[false], [false]]);
  document.removeEventListener("keydown", hear);
});

test("Escape keeps its own work while the pointer has not rested yet", async () => {
  const user = launch();
  const heard = vi.fn();
  document.addEventListener("keydown", heard);
  await user.hover(start());
  screen.getByRole("tooltip").style.visibility = "hidden";
  await user.keyboard("{Escape}");
  expect(heard).toHaveBeenCalledOnce();
  document.removeEventListener("keydown", heard);
});

test.each([
  ["under the button, from its start", { left: 100, top: 200 }, "ltr", "238px auto auto 100px"],
  ["under the button, from its right edge in Arabic", { left: 400, top: 200 }, "rtl", "238px auto auto 240px"],
  ["over the button at the window's end", { left: 100, top: 700 }, "ltr", "640px auto auto 100px"],
  ["inside the right edge", { left: 900, top: 200 }, "ltr", "238px auto auto 736px"],
  ["inside the left edge", { left: 20, top: 200 }, "rtl", "238px auto auto 8px"],
] as const)("the hint stands %s", async (_, button, dir, at) => {
  vi.stubGlobal("innerWidth", 1024);
  vi.stubGlobal("innerHeight", 768);
  const user = launch();
  show(words, dir);
  draw(button);
  await user.hover(start());
  expect(place()).toBe(at);
  vi.unstubAllGlobals();
});

test("the hint goes along when the page scrolls under it", async () => {
  const user = launch();
  draw({ left: 100, top: 200 });
  await user.tab();
  draw({ left: 100, top: 150 });
  start().dispatchEvent(new Event("scroll"));
  expect(place()).toBe("188px auto auto 100px");
});

test("a button with nothing to say has no hint, and stays the same button when it gets one", async () => {
  const user = launch();
  show("");
  const button = start();
  button.focus();
  expect(hintOf(button)).toBe("");
  await user.hover(button);
  expect(screen.queryByRole("tooltip")).toBeNull();
  show();
  expect(start()).toBe(button);
  expect(document.activeElement).toBe(button);
});
