/** An amount of US dollars as the app's language writes it. A model call can cost far less than a cent. */
export function dollars(language: string, amount: number): string {
  const isSmall = amount > 0 && amount < 0.1;
  return new Intl.NumberFormat(language, { style: "currency", currency: "USD", ...(isSmall && { maximumSignificantDigits: 3 }) }).format(amount);
}
