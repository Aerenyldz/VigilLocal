import { beforeAll, beforeEach, expect, test, vi } from "vitest";
import { installChromeFake, loadRealCore } from "./chrome_fake";
import { handleMessage, handleNavigation } from "../src/bg/controller";
import * as state from "../src/lib/state";

let fake: ReturnType<typeof installChromeFake>;
const daemonSays = (body: object) => { globalThis.fetch = vi.fn(async () => new Response(JSON.stringify(body))) as any; };

beforeAll(async () => { await loadRealCore(); });
beforeEach(() => { fake = installChromeFake(); globalThis.fetch = vi.fn(async () => { throw new TypeError("down"); }) as any; });

const blockBody = { verdict: "BLOCK", score: 0.69, reasons: ["BRAND_IMPERSONATION:ptt"], host: "ptt-odeme-tr.xyz", registrable_domain: "ptt-odeme-tr.xyz", matched_brand: "ptt", rules_version: "x", latency_ms: 1 };

test("BLOCK redirects to blocked.html without URL in query", async () => {
  daemonSays(blockBody);
  await handleNavigation(1, "https://ptt-odeme-tr.xyz/borc?tc=123", "navigation");
  const target = (fake.tabs.update.mock.calls as unknown as [number, { url: string }][])[0]?.[1]?.url;
  expect(target).toMatch(/\/pages\/blocked\.html\?id=[\w-]+$/);
  expect(target).not.toContain("ptt-odeme");
});

test("offline fallback blocks known-bad when daemon down", async () => {
  await state.setDaemonUp(false);
  await handleNavigation(1, "https://ptt-odeme-tr.xyz/", "navigation");
  expect(fake.tabs.update).toHaveBeenCalledTimes(1);
  expect((await state.getTabState(1))?.source).toBe("offline");
});

test("pass scope: same domain no loop, other domain checked", async () => {
  await state.setDaemonUp(false);
  await state.grantPass(1, "ptt-odeme-tr.xyz");
  await handleNavigation(1, "https://ptt-odeme-tr.xyz/odeme", "redirect");
  expect(fake.tabs.update).not.toHaveBeenCalled();
  await handleNavigation(1, "https://trendyol-iade.xyz/", "redirect");
  expect(fake.tabs.update).toHaveBeenCalledTimes(1);
});

test("non-http and extension pages ignored", async () => {
  for (const u of ["chrome://settings", "file:///C:/a.html", `chrome-extension://${"a".repeat(32)}/pages/blocked.html?id=x`, "about:blank"]) {
    await handleNavigation(1, u, "navigation");
  }
  expect(globalThis.fetch).not.toHaveBeenCalled();
  expect(fake.tabs.update).not.toHaveBeenCalled();
});

test("WARN sets yellow badge and tab state", async () => {
  daemonSays({ ...blockBody, verdict: "WARN", score: 0.55 });
  await handleNavigation(2, "https://edevlet-odeme.com/", "navigation");
  expect(fake.tabs.update).not.toHaveBeenCalled();
  expect(fake.action.setBadgeText).toHaveBeenCalledWith({ tabId: 2, text: "!" });
  expect((await state.getTabState(2))?.verdict).toBe("WARN");
});

test("GRANT_PASS with alwaysTrust stores only the registrable domain", async () => {
  await handleMessage({ type: "GRANT_PASS", alwaysTrust: true }, { tab: { id: 1 }, url: "https://www.kucukdukkan.com/odeme?x=1", frameId: 0 } as any);
  expect(await state.listExceptions()).toEqual(["kucukdukkan.com"]);
  expect(await state.hasPass(1, "kucukdukkan.com")).toBe(true);
});

test("blocked page can grant a pass for its tab and domain", async () => {
  await handleMessage({ type: "GRANT_PASS", alwaysTrust: false, tabId: 7, domain: "ptt-odeme-tr.xyz" }, { url: "chrome-extension://x/pages/blocked.html" } as any);
  expect(await state.hasPass(7, "ptt-odeme-tr.xyz")).toBe(true);
  expect(await state.listExceptions()).toEqual([]);
});

test("DOM_SIGNALS BLOCK from top frame redirects; sub-frames ignored", async () => {
  daemonSays(blockBody);
  const signals = { has_card_field: true, has_cvv_field: false, has_expiry_field: false, has_tckn_field: false, has_sms_code_field: false, has_password_field: false, form_action_external: false, is_https: true, brand_hits: [] };
  await handleMessage({ type: "DOM_SIGNALS", url: "https://kucuk.com/", signals }, { tab: { id: 4 }, frameId: 3, url: "https://kucuk.com/" } as any);
  expect(fake.tabs.update).not.toHaveBeenCalled();
  await handleMessage({ type: "DOM_SIGNALS", url: "https://kucuk.com/", signals }, { tab: { id: 4 }, frameId: 0, url: "https://kucuk.com/" } as any);
  expect(fake.tabs.update).toHaveBeenCalledTimes(1);
});

test("IS_TRUSTED and GET_TAB_STATE answer content scripts", async () => {
  expect(await handleMessage({ type: "IS_TRUSTED", url: "https://www.paytr.com/odeme" }, { tab: { id: 1 } } as any)).toBe(true);
  expect(await handleMessage({ type: "IS_TRUSTED", url: "https://kucuk.com/" }, { tab: { id: 1 } } as any)).toBe(false);
  await state.setDaemonUp(false);
  await handleNavigation(9, "https://edevlet-odeme.com/", "navigation");
  const s = (await handleMessage({ type: "GET_TAB_STATE" }, { tab: { id: 9 }, url: "https://edevlet-odeme.com/", frameId: 0 } as any)) as any;
  expect(s).toMatchObject({ trusted: false, passed: false, verdict: "WARN" });
  expect(s.urlScore).toBeGreaterThanOrEqual(0.31);
});

test("LEAVE_PAGE goes back in the sender tab", async () => {
  await handleMessage({ type: "LEAVE_PAGE" }, { tab: { id: 6 } } as any);
  expect(fake.tabs.goBack).toHaveBeenCalledWith(6);
});

test("GET_TAB_STATE ignores a verdict that belongs to another host in the same tab", async () => {
  await state.setDaemonUp(false);
  await handleNavigation(11, "https://edevlet-odeme.com/", "navigation");
  const s = (await handleMessage({ type: "GET_TAB_STATE" }, { tab: { id: 11 }, url: "https://example.com/", frameId: 0 } as any)) as any;
  expect(s).toMatchObject({ verdict: null, urlScore: 0, reasons: [] });
});
