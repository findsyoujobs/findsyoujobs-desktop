import type { Settings } from "../api/types";

const mostPay = 2_000_000_000;
/** The digit 0 of Arabic, Persian and Devanagari. The other 9 follow it. */
const zeros = [0x660, 0x6f0, 0x966];

export function latin(digit: string): string {
  const code = digit.charCodeAt(0);
  const zero = zeros.find((first) => code >= first && code < first + 10);
  return zero === undefined ? digit : String(code - zero);
}

/** An amount as the user's country writes it: "30,00,000" in India. */
export function amountWords({ language, country }: Settings, amount: number): string {
  return new Intl.NumberFormat(country === null ? language : `${language}-${country}`, { numberingSystem: "latn" }).format(amount);
}

/** The whole number the user typed, null when they typed nothing, or undefined when it is no whole number from `least` on. */
export function amountOf(text: string, least: number): number | null | undefined {
  const typed = text.replace(/\p{Nd}/gu, latin).replace(/[\s'’]/g, "");
  if (typed === "") return null;
  if (!/^(\d+|\d{1,3}([.,٬])(\d{2,3}\2)*\d{3})$/.test(typed)) return undefined;
  const amount = Number(typed.replace(/\D/g, ""));
  return amount >= least && amount <= mostPay ? amount : undefined;
}
