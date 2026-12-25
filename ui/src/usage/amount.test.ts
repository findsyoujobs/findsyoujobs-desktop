import { expect, test } from "vitest";
import { amountOf, amountWords } from "./amount";

test.each([
  ["en", "25", 25],
  ["en", "$3.50", 3.5],
  ["en", "1,000.25", 1_000.25],
  ["en", " 0 ", 0],
  ["en", "100,000", 100_000],
  ["en", "", null],
  ["de", "3,50", 3.5],
  ["de", "1.000", 1_000],
  ["fr", "1 000,5", 1_000.5],
  ["ar", "٢٥٫٥٠", 25.5],
  ["hi", "२५.५", 25.5],
])("in %s, %j is %j dollars", (language, text, amount) => {
  expect(amountOf(language, text)).toBe(amount);
});

test.each([
  ["de", "3.50"],
  ["en", "3,50"],
  ["en", "1,00"],
  ["en", "1.000"],
  ["en", "-1"],
  ["en", "1e3"],
  ["en", "a lot"],
  ["en", "100,000.01"],
])("in %s, %j is no amount, so it never becomes another one", (language, text) => {
  expect(amountOf(language, text)).toBeUndefined();
});

test.each(["en", "de", "es", "fr", "hi", "it", "ja", "nl", "pl", "pt", "ru", "zh", "ar"])("in %s, the field reads back what it shows", (language) => {
  for (const amount of [0, 3, 25.5, 1_234.56, 100_000]) {
    expect(amountOf(language, amountWords(language, amount))).toBe(amount);
  }
});
