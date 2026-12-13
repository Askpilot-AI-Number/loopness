import { expect, test } from "vitest";
import { formatPrice } from "./price";

test("a price with 2 decimals", () => {
  expect(formatPrice(1250)).toBe("12.50 EUR");
});

test("a price under 1 unit", () => {
  expect(formatPrice(5, "USD")).toBe("0.05 USD");
});

test("a negative price", () => {
  expect(formatPrice(-300)).toBe("-3.00 EUR");
});
