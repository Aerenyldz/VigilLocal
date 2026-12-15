import { expect, test } from "vitest";
import { shouldShield } from "../src/shield/policy";

const base = { trusted: false, passed: false, brandMismatch: false, urlScore: 0 };

test("approved password policy", () => {
  expect(shouldShield("PASSWORD", base)).toBe(false);
  expect(shouldShield("PASSWORD", { ...base, brandMismatch: true })).toBe(true);
  expect(shouldShield("PASSWORD", { ...base, urlScore: 0.31 })).toBe(true);
  expect(shouldShield("PASSWORD", { ...base, urlScore: 0.3 })).toBe(false);
});

test("card, cvv, expiry, tckn and sms always shield on untrusted sites", () => {
  for (const k of ["CARD", "CVV", "EXPIRY", "TCKN", "SMS_CODE"] as const) expect(shouldShield(k, base)).toBe(true);
});

test("trusted site or granted pass never shields", () => {
  expect(shouldShield("CARD", { ...base, passed: true })).toBe(false);
  expect(shouldShield("CARD", { ...base, trusted: true })).toBe(false);
  expect(shouldShield("PASSWORD", { ...base, trusted: true, brandMismatch: true })).toBe(false);
});
