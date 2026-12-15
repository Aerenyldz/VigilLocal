import { beforeEach, expect, test, vi } from "vitest";
import { installChromeFake } from "./chrome_fake";
import * as state from "../src/lib/state";

let fake: ReturnType<typeof installChromeFake>;
beforeEach(() => { fake = installChromeFake(); vi.useRealTimers(); });

test("exceptions store domain only", async () => {
  await state.addException("kucukdukkan.com");
  await state.addException("kucukdukkan.com");
  expect(await state.listExceptions()).toEqual(["kucukdukkan.com"]);
  expect(JSON.stringify(fake.storage.local._dump())).not.toContain("http");
  await state.removeException("kucukdukkan.com");
  expect(await state.isException("kucukdukkan.com")).toBe(false);
});

test("pass expires after 30 minutes and is per tab", async () => {
  vi.useFakeTimers();
  await state.grantPass(1, "a.com");
  expect(await state.hasPass(1, "a.com")).toBe(true);
  expect(await state.hasPass(2, "a.com")).toBe(false);
  vi.advanceTimersByTime(30 * 60 * 1000 + 1);
  expect(await state.hasPass(1, "a.com")).toBe(false);
});

test("block record round trip uses random id", async () => {
  const id = await state.putBlockRecord({ url: "https://x.xyz/", host: "x.xyz", domain: "x.xyz", reasons: [], score: 1, tabId: 3 });
  expect(id).toMatch(/^[\w-]{16,}$/);
  expect((await state.getBlockRecord(id))?.host).toBe("x.xyz");
});

test("clearTab removes passes and tab state of a closed tab", async () => {
  await state.grantPass(5, "a.com");
  await state.setTabState(5, { url: "https://a.com", host: "a.com", domain: "a.com", verdict: "WARN", score: 0.4, reasons: [], source: "offline" });
  await state.clearTab(5);
  expect(await state.hasPass(5, "a.com")).toBe(false);
  expect(await state.getTabState(5)).toBeNull();
});
