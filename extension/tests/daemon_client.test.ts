import { beforeEach, expect, test, vi } from "vitest";
import { installChromeFake } from "./chrome_fake";
import { checkUrl, health } from "../src/lib/daemon_client";
import { setDaemonUp } from "../src/lib/state";

beforeEach(() => {
  installChromeFake();
});

test("daemon timeout falls back within 300ms", async () => {
  globalThis.fetch = vi.fn((_u: any, init?: any) => new Promise((_res, rej) => {
    init?.signal?.addEventListener("abort", () => rej(new DOMException("aborted", "AbortError")));
  })) as any;
  const t = performance.now();
  const v = await checkUrl("https://a.com/", "navigation", 300);
  expect(v).toBeNull();
  expect(performance.now() - t).toBeLessThan(450);
});

test("daemonUp=false skips network", async () => {
  globalThis.fetch = vi.fn() as any;
  await setDaemonUp(false);
  expect(await checkUrl("https://a.com/", "navigation")).toBeNull();
  expect(globalThis.fetch).not.toHaveBeenCalled();
});

test("successful daemon answer is tagged and failures mark daemon down", async () => {
  globalThis.fetch = vi.fn(async () => new Response(JSON.stringify({ verdict: "WARN", score: 0.4, reasons: ["IP_HOST"], host: "8.8.8.8", registrable_domain: "8.8.8.8", matched_brand: null, rules_version: "x", latency_ms: 1 }))) as any;
  const v = await checkUrl("http://8.8.8.8/", "navigation");
  expect(v?.source).toBe("daemon");
  expect(v?.verdict).toBe("WARN");
  globalThis.fetch = vi.fn(async () => { throw new TypeError("connection refused"); }) as any;
  expect(await checkUrl("http://8.8.8.8/", "navigation")).toBeNull();
  globalThis.fetch = vi.fn() as any;
  expect(await checkUrl("http://8.8.8.8/", "navigation")).toBeNull();
  expect(globalThis.fetch).not.toHaveBeenCalled();
});

test("health reports reachability", async () => {
  globalThis.fetch = vi.fn(async () => new Response(JSON.stringify({ status: "ok" }))) as any;
  expect(await health()).toBe(true);
  globalThis.fetch = vi.fn(async () => { throw new TypeError("down"); }) as any;
  expect(await health()).toBe(false);
});
