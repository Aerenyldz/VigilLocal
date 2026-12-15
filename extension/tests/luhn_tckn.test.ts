import { describe, expect, test } from "vitest";
import { isLuhnValid, looksLikeCard } from "../src/lib/luhn";
import { isValidTckn } from "../src/lib/tckn";

describe("Luhn", () => {
  test("accepts valid card numbers with spaces or dashes", () => {
    expect(looksLikeCard("4111 1111 1111 1111")).toBe(true);
    expect(looksLikeCard("5555-5555-5555-4444")).toBe(true);
    expect(isLuhnValid("79927398713")).toBe(true);
  });
  test("rejects wrong checksum, too short, too long and non-digits", () => {
    expect(looksLikeCard("4111 1111 1111 1112")).toBe(false);
    expect(looksLikeCard("411111111111")).toBe(false); // 12 hane
    expect(looksLikeCard("41111111111111111111")).toBe(false); // 20 hane
    expect(looksLikeCard("4111 abcd 1111 1111")).toBe(false);
    expect(looksLikeCard("")).toBe(false);
  });
});

describe("TCKN", () => {
  test("accepts algorithmically valid numbers", () => {
    expect(isValidTckn("10000000146")).toBe(true);
  });
  test("rejects wrong check digits, leading zero and wrong length", () => {
    expect(isValidTckn("10000000147")).toBe(false);
    expect(isValidTckn("01234567890")).toBe(false);
    expect(isValidTckn("1000000014")).toBe(false);
    expect(isValidTckn("1000000014a")).toBe(false);
  });
});
