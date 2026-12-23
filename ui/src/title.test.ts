import { expect, test } from "vitest";
import html from "../index.html?raw";

test("the document title is the app's name", () => {
  expect(html).toMatch(/<title>Finds you jobs<\/title>/);
});
