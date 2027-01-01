import { within } from "@testing-library/dom";

/** The names of the buttons with the accent fill inside `view`. */
export function filled(view: HTMLElement): (string | null)[] {
  return within(view).getAllByRole("button").filter(({ classList }) => classList.contains("bg-acc")).map(({ textContent }) => textContent);
}
