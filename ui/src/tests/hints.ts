import { expect } from "vitest";

/** The words of a control's hint, which a screen reader reads after its name. They show only on hover and on focus. */
export function hintOf(control: HTMLElement): string {
  const id = control.getAttribute("aria-describedby");
  if (id === null) return "";
  const hint = document.getElementById(id);
  expect([hint?.role, hint?.hidden]).toEqual(["tooltip", true]);
  return hint?.textContent ?? "";
}
