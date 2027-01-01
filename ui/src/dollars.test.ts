import { expect, test } from "vitest";
import { cents } from "./dollars";
import { languages } from "./i18n/i18n";

test.each([
  [0, "$0.00"],
  [0.000136, "<$0.01"],
  [0.0099, "<$0.01"],
  [0.01, "$0.01"],
  [0.0149, "$0.01"],
  [4.12, "$4.12"],
])("ui.md section 4.1: a spend of %d dollars reads %s in the sidebar", (amount, words) => {
  expect(cents("en", amount)).toBe(words);
});

test.each(Object.keys(languages))("ui.md section 4.1: a spend under 1 cent says so in %s", (language) => {
  expect(cents(language, 0.000136)).toBe(`<${cents(language, 0.01)}`);
  expect(cents(language, 0.01)).toMatch(/0[.,]01/);
});
