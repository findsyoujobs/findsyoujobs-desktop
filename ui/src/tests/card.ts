import { screen } from "@testing-library/dom";
import type { UserEvent } from "@testing-library/user-event";
import type { FakeCore } from "./fakes";

/** Waits for the open step of the card, or for the title of a screen outside it. */
export function heading(name: string, level = 2): Promise<HTMLElement> {
  return screen.findByRole("heading", { level, name });
}

/** Each row of the card as its parts, and the open row as its name alone. */
export function card(): string[] {
  const list = screen.getByRole("list", { name: /^Set up your job search/ });
  return [...list.children].map((row) =>
    row.getAttribute("aria-current") === "step"
      ? `[${row.querySelector("h2")?.textContent}]`
      : [...(row.firstElementChild?.children ?? [])].map((part) => part.textContent).filter((text) => text !== "").join(" | "),
  );
}

export async function press(user: UserEvent, name: string | RegExp): Promise<void> {
  await user.click(await screen.findByRole("button", { name }));
}

/** Skips the 2 optional steps, keeps the answer about autopilot, and waits for the app. */
export async function skipToDiscover(user: UserEvent): Promise<void> {
  for (const step of ["Job-search mailbox", "LinkedIn"]) {
    await heading(step);
    await press(user, "Skip this step");
  }
  await heading("Autopilot");
  await press(user, "Finish setup");
  await heading("Discover", 1);
}

export function button(name: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

/** The bar with the button of the open step. No part of the card that scrolls holds it, and a sticky bar keeps old words on the screen in WebKit. */
export function foot(name: string): HTMLElement {
  const bar = button(name).closest<HTMLElement>("section > :last-child");
  if (bar === null || bar.closest("ol .scroll-pane, .sticky") !== null) throw new Error(`the button ${name} can scroll out of sight`);
  return bar;
}

export function asked(core: FakeCore, name: string): unknown[] {
  return core.sent.filter((call) => call.name === name).map(({ input }) => input);
}
