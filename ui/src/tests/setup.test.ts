/** @vitest-environment jsdom */
import { screen, waitFor } from "@testing-library/dom";
import { expect, test, vi } from "vitest";

const LATE_MS = 1_200;

test("what a busy machine shows only after 1.2 s still ends every kind of wait", async () => {
  const late = document.createElement("p");
  late.textContent = "late";
  AbortSignal.timeout(LATE_MS).addEventListener("abort", () => document.body.append(late));
  const seen = (): void => expect(document.body.textContent).toBe("late");
  await Promise.all([vi.waitFor(seen), waitFor(seen), screen.findByText("late")]);
});
