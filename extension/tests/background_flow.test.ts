import { beforeAll, beforeEach, expect, test, vi } from "vitest";
import { installChromeFake, loadRealCore } from "./chrome_fake";
import { checkSelfUpdate, handleMessage, handleNavigation } from "../src/bg/controller";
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
  expect(s).toMatchObject({ verdict: "ALLOW", urlScore: 0, reasons: [] }); // example.com'un kendi kararı; WARN taşınmaz
});

test("commit with no previous tab state still checks the final URL", async () => {
  await state.setDaemonUp(false);
  const { handleCommitted } = await import("../src/bg/controller");
  await handleCommitted(20, "https://ptt-odeme-tr.xyz/");
  expect(fake.tabs.update).toHaveBeenCalledTimes(1);
});

test("a slower, older navigation result never overwrites the newer one", async () => {
  let release!: (r: Response) => void;
  const slow = new Promise<Response>((res) => { release = res; });
  globalThis.fetch = vi.fn()
    .mockImplementationOnce(() => slow)
    .mockImplementationOnce(async () => new Response(JSON.stringify(blockBody))) as any;
  const first = handleNavigation(21, "https://bit.ly/x", "navigation");
  await handleNavigation(21, "https://ptt-odeme-tr.xyz/", "redirect");
  release(new Response(JSON.stringify({ ...blockBody, verdict: "ALLOW", score: 0.1, reasons: ["URL_SHORTENER"], host: "bit.ly", registrable_domain: "bit.ly" })));
  await first;
  expect((await state.getTabState(21))?.host).toBe("ptt-odeme-tr.xyz");
});

test("GET_TAB_STATE matches hosts written with a trailing dot", async () => {
  await state.setDaemonUp(false);
  await handleNavigation(22, "https://edevlet-odeme.com./", "navigation");
  const s = (await handleMessage({ type: "GET_TAB_STATE" }, { tab: { id: 22 }, url: "https://edevlet-odeme.com./", frameId: 0 } as any)) as any;
  expect(s.verdict).toBe("WARN");
});

test("GET_TAB_STATE falls back to the offline verdict before navigation state exists", async () => {
  const s = (await handleMessage({ type: "GET_TAB_STATE" }, { tab: { id: 23 }, url: "https://edevlet-odeme.com/", frameId: 0 } as any)) as any;
  expect(s.verdict).toBe("WARN");
  expect(s.urlScore).toBeGreaterThanOrEqual(0.31);
});

test("WARN from navigation and from DOM is pushed to the page", async () => {
  daemonSays({ ...blockBody, verdict: "WARN", score: 0.55, host: "edevlet-odeme.com", registrable_domain: "edevlet-odeme.com" });
  await handleNavigation(24, "https://edevlet-odeme.com/", "navigation");
  expect(fake.tabs.sendMessage).toHaveBeenCalledWith(24, expect.objectContaining({ type: "TAB_STATE", state: expect.objectContaining({ verdict: "WARN" }) }));
  fake.tabs.sendMessage.mockClear();
  daemonSays({ ...blockBody, verdict: "WARN", score: 0.45, reasons: ["CARD_FORM_ON_UNTRUSTED_DOMAIN"], host: "kucuk.com", registrable_domain: "kucuk.com" });
  const signals = { has_card_field: true, has_cvv_field: false, has_expiry_field: false, has_tckn_field: false, has_sms_code_field: false, has_password_field: false, form_action_external: false, is_https: true, brand_hits: [] };
  await handleMessage({ type: "DOM_SIGNALS", url: "https://kucuk.com/", signals }, { tab: { id: 25 }, frameId: 0, url: "https://kucuk.com/" } as any);
  // Şifre kalkanı kuralı yalnızca ADRES skoruna bakar (spec §7.3); sayfa skoru urlScore olarak gönderilmez.
  expect(fake.tabs.sendMessage).toHaveBeenCalledWith(25, expect.objectContaining({ type: "TAB_STATE", state: expect.objectContaining({ verdict: "WARN", urlScore: 0 }) }));
});

test("DOM check falls back to the offline core when the engine is down", async () => {
  await state.setDaemonUp(false);
  const signals = { has_card_field: false, has_cvv_field: false, has_expiry_field: false, has_tckn_field: false, has_sms_code_field: false, has_password_field: false, form_action_external: false, is_https: true, brand_hits: ["ispark"], has_text_input: true, scam_phrases: ["ceza"] };
  await handleMessage({ type: "DOM_SIGNALS", url: "https://zuck.cc/tr/", signals }, { tab: { id: 30 }, frameId: 0, url: "https://zuck.cc/tr/" } as any);
  expect(fake.tabs.update).toHaveBeenCalledTimes(1);
  expect((await state.getTabState(30))?.source).toBe("offline");
});

test("self-update reloads only when disk buildId differs from running build", async () => {
  daemonSays({ buildId: "v1" });
  expect(await checkSelfUpdate("v1")).toBe(false);
  expect(fake.runtime.reload).not.toHaveBeenCalled();

  daemonSays({ buildId: "v2" });
  expect(await checkSelfUpdate("v1")).toBe(true);
  expect(fake.runtime.reload).toHaveBeenCalledTimes(1);
});

test("async TLS enrichment upgrades WARN to BLOCK and timeout does not mark daemon offline", async () => {
  const { checkTls } = await import("../src/lib/daemon_client");
  await state.setDaemonUp(true);
  globalThis.fetch = vi.fn(async () => { throw new DOMException("timeout", "AbortError"); }) as any;
  expect(await checkTls("https://yavas-site-ornek.com/", {
    has_card_field: true, has_cvv_field: false, has_expiry_field: false, has_tckn_field: false,
    has_sms_code_field: false, has_password_field: false, form_action_external: false, is_https: true, brand_hits: [],
  }, 100)).toBeNull();
  expect(await state.isDaemonUp()).toBe(true);

  const warnResp = { ...blockBody, verdict: "WARN", score: 0.55, host: "zuck-tls.cc", registrable_domain: "zuck-tls.cc", matched_brand: "ispark" };
  const blockResp = { ...warnResp, verdict: "BLOCK", score: 0.66, reasons: ["BRAND_PAGE_WITH_FORM:ispark", "TLS_NEW_FREE_CERT_7D:3 gün"] };
  globalThis.fetch = vi.fn(async (input: RequestInfo | URL) => {
    const u = String(input);
    return new Response(JSON.stringify(u.endsWith("/v1/check/tls") ? blockResp : warnResp));
  }) as any;
  const signals = { has_card_field: false, has_cvv_field: false, has_expiry_field: false, has_tckn_field: false, has_sms_code_field: false, has_password_field: false, form_action_external: false, is_https: true, brand_hits: ["ispark"], has_text_input: true };
  await handleMessage({ type: "DOM_SIGNALS", url: "https://zuck-tls.cc/", signals }, { tab: { id: 40 }, frameId: 0, url: "https://zuck-tls.cc/" } as any);
  // Asenkron TLS çağrısının sonuçlanmasını bekle
  await new Promise((r) => setTimeout(r, 20));
  expect((await state.getTabState(40))?.verdict).toBe("BLOCK");
  expect(fake.tabs.update).toHaveBeenCalledTimes(1);
});
