/** An amount of US dollars as the app's language writes it. A model call can cost far less than a cent. */
export function dollars(language: string, amount: number): string {
  return new Intl.NumberFormat(language, { style: "currency", currency: "USD", maximumSignificantDigits: 3 }).format(amount);
}
