import { expect, test } from "vitest";
import { computeDualDHashFromRgba } from "../src/bg/visual_hash";

test("known vector matches tools/build_visual_hashes.py bit-for-bit", () => {
  const rgba9x8 = new Uint8ClampedArray(9 * 8 * 4);
  for (let y = 0; y < 8; y++) {
    for (let x = 0; x < 9; x++) {
      const o = (y * 9 + x) * 4;
      const v = 255 - x * 28;
      rgba9x8[o] = v; rgba9x8[o + 1] = v; rgba9x8[o + 2] = v; rgba9x8[o + 3] = 255;
    }
  }
  const rgba8x9 = new Uint8ClampedArray(8 * 9 * 4);
  for (let y = 0; y < 9; y++) {
    for (let x = 0; x < 8; x++) {
      const o = (y * 8 + x) * 4;
      const v = y * 28;
      rgba8x9[o] = v; rgba8x9[o + 1] = v; rgba8x9[o + 2] = v; rgba8x9[o + 3] = 255;
    }
  }
  expect(computeDualDHashFromRgba(rgba9x8, rgba8x9)).toBe("ffffffffffffffff0000000000000000");
});

test("blank/solid frame returns null to avoid false matches", () => {
  const solid = new Uint8ClampedArray(9 * 8 * 4).fill(255);
  expect(computeDualDHashFromRgba(solid, solid)).toBeNull();
});

test("invalid buffer lengths return null", () => {
  expect(computeDualDHashFromRgba(new Uint8ClampedArray(12), new Uint8ClampedArray(12))).toBeNull();
});
