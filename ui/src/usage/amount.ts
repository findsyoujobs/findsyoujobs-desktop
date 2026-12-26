import { latin } from "../wanted/amount";

/** The highest spend limit the core takes. */
export const mostLimit = 100_000;

function digits(language: string, amount: number): Intl.NumberFormatPart[] {
  return new Intl.NumberFormat(language, { numberingSystem: "latn", minimumFractionDigits: 2, maximumFractionDigits: 2 }).formatToParts(amount);
}

/** Dollars as the language writes them, without the sign: "25.00" in English and "25,00" in German. */
export function amountWords(language: string, amount: number): string {
  return digits(language, amount)
    .map(({ value }) => value)
    .join("");
}

/**
 * The dollars the user typed, null for an empty field, or undefined when it is no amount the core takes.
 * The last thousands mark counts only before exactly 3 digits, so "3.50" in German is no amount instead of 350.
 */
export function amountOf(language: string, text: string): number | null | undefined {
  const parts = digits(language, 1_234_567.89);
  const mark = (type: "group" | "decimal"): string | undefined => parts.find((part) => part.type === type)?.value;
  const marks: Readonly<Record<string, string>> = { "٫": ".", "٬": ",", [mark("group") ?? ""]: ",", [mark("decimal") ?? ""]: "." };
  const typed = [...text.replace(/\p{Nd}/gu, latin).replace(/[\s$]/g, "")].map((letter) => marks[letter] ?? letter).join("");
  if (typed === "") return null;
  if (!/^(\d+|\d{1,3}(,\d{2,3})*,\d{3})(\.\d{1,2})?$/.test(typed)) return undefined;
  const amount = Number(typed.replaceAll(",", ""));
  return amount <= mostLimit ? amount : undefined;
}
