// The web service of the sample project of loopness.

/** A price in cents as a text with 2 decimals and the currency: 1250 gives "12.50 EUR". */
export function formatPrice(cents: number, currency = "EUR"): string {
  const sign = cents < 0 ? "-" : "";
  const value = Math.abs(cents);
  return `${sign}${Math.floor(value / 100)}.${String(value % 100).padStart(2, "0")} ${currency}`;
}
