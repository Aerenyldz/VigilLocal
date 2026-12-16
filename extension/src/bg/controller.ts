// Arka plan mantığı (spec §7.1): gezinme kontrolü, içerik betiği mesajları, rozet ve sağlık durumu.
import { checkDomOffline, checkUrlOffline, isTrustedHost } from "../lib/core";
import { checkDom, checkUrl, health } from "../lib/daemon_client";
import * as state from "../lib/state";
import type { DomSignals, Verdict, VerdictKind } from "../lib/types";

type Sender = chrome.runtime.MessageSender;
type Msg = { type: string; [k: string]: unknown };

const extPrefix = () => chrome.runtime.getURL("");
/** Sekme başına gezinme sırası: daha eski (yavaş) bir sonucun yenisinin üstüne yazmasını önler. */
const navSeq = new Map<number, number>();
const isWebUrl = (url: string) => /^https?:\/\//i.test(url) && !url.startsWith(extPrefix());
const domainOf = (url: string | undefined) => (url ? checkUrlOffline(url)?.registrable_domain ?? null : null);

async function setBadge(tabId: number, v: VerdictKind): Promise<void> {
  const text = v === "BLOCK" ? "✕" : v === "WARN" ? "!" : "";
  await chrome.action.setBadgeText({ tabId, text });
  if (text) await chrome.action.setBadgeBackgroundColor({ tabId, color: v === "BLOCK" ? "#dc2626" : "#f59e0b" });
}

function record(url: string, v: Verdict): state.TabRecord {
  return { url, host: v.host, domain: v.registrable_domain, verdict: v.verdict, score: v.score, reasons: v.reasons, source: v.source };
}

async function block(tabId: number, url: string, v: Verdict): Promise<void> {
  const id = await state.putBlockRecord({ url, host: v.host, domain: v.registrable_domain, reasons: v.reasons, score: v.score, tabId });
  await chrome.tabs.update(tabId, { url: chrome.runtime.getURL(`pages/blocked.html?id=${id}`) });
}

async function isTrustedOrException(url: string | undefined): Promise<boolean> {
  if (!url) return false;
  return isTrustedHost(url) || (await state.isException(domainOf(url)));
}

/** Sıra: istisna → geçiş izni → önbellek → daemon (300 ms) → çevrimdışı çekirdek. */
export async function handleNavigation(tabId: number, url: string, source: "navigation" | "redirect"): Promise<void> {
  if (!isWebUrl(url)) return;
  const offline = checkUrlOffline(url);
  if (!offline) return;
  const seq = (navSeq.get(tabId) ?? 0) + 1;
  navSeq.set(tabId, seq);
  const stale = () => navSeq.get(tabId) !== seq;
  const domain = offline.registrable_domain;
  if ((await state.isException(domain)) || (await state.hasPass(tabId, domain))) {
    if (stale()) return;
    await state.setTabState(tabId, { ...record(url, offline), verdict: "ALLOW", score: 0, reasons: [] });
    await setBadge(tabId, "ALLOW");
    return;
  }
  let v = await state.cacheGet(url);
  if (!v) {
    const fromDaemon = await checkUrl(url, source);
    if (fromDaemon) await state.cacheSet(url, fromDaemon);
    v = fromDaemon ?? offline;
  }
  if (stale()) return;
  await state.setTabState(tabId, record(url, v));
  await setBadge(tabId, v.verdict);
  if (v.verdict === "BLOCK") await block(tabId, url, v);
  else if (v.verdict === "WARN") pushTabState(tabId, record(url, v), v.score);
}

/** WARN kararını sayfadaki içerik betiğine iletir (betik kararı ilk sorduğunda henüz hazır olmayabilir). */
function pushTabState(tabId: number, rec: state.TabRecord, urlScore: number): void {
  const msg = { type: "TAB_STATE", state: { host: rec.host, trusted: false, passed: false, urlScore, verdict: rec.verdict, reasons: rec.reasons } };
  void Promise.resolve(chrome.tabs.sendMessage(tabId, msg)).catch(() => {});
}

/** Yönlendirme sonrası nihai adres başka bir host'a gittiyse yeniden kontrol. */
export async function handleCommitted(tabId: number, url: string): Promise<void> {
  if (!isWebUrl(url)) return;
  const prev = await state.getTabState(tabId);
  const host = checkUrlOffline(url)?.host;
  // Önceki durum yoksa (yavaş daemon, uyanan service worker) da nihai adres mutlaka kontrol edilir.
  if (!prev || prev.host !== host) await handleNavigation(tabId, url, "redirect");
}

export async function handleMessage(msg: Msg, sender: Sender): Promise<unknown> {
  const tabId = sender.tab?.id;
  switch (msg.type) {
    case "IS_TRUSTED":
      return isTrustedOrException(String(msg.url ?? ""));

    case "GET_TAB_STATE": {
      if (tabId === undefined) return null;
      const offline = sender.url ? checkUrlOffline(sender.url) : null;
      const domain = offline?.registrable_domain ?? null;
      // Aynı sekmede önceki sitenin kararı yeni siteye taşınmasın; henüz karar yoksa çevrimdışı çekirdeğe sor.
      let ts: { host: string; score: number; verdict: VerdictKind; reasons: string[] } | null = await state.getTabState(tabId);
      if (!ts || ts.host !== offline?.host) ts = offline;
      return {
        trusted: await isTrustedOrException(sender.url),
        passed: !!domain && ((await state.hasPass(tabId, domain)) || (await state.isException(domain))),
        urlScore: ts?.score ?? 0,
        verdict: ts?.verdict ?? null,
        reasons: ts?.reasons ?? [],
      };
    }

    case "DOM_SIGNALS": {
      if (tabId === undefined || sender.frameId !== 0) return null;
      const url = String(msg.url ?? sender.url ?? "");
      const domain = domainOf(url);
      if (!domain || (await isTrustedOrException(url)) || (await state.hasPass(tabId, domain))) return null;
      const signals = msg.signals as DomSignals;
      const v = (await checkDom(url, signals)) ?? checkDomOffline(url, signals);
      if (!v) return null;
      const prev = await state.getTabState(tabId);
      const rank = { ALLOW: 0, WARN: 1, BLOCK: 2 } as const;
      if (!prev || rank[v.verdict] > rank[prev.verdict]) {
        await state.setTabState(tabId, record(url, v));
        await setBadge(tabId, v.verdict);
        // Şifre kalkanı yalnızca adres skoruna bakar; sayfa (DOM) skoru urlScore olarak gönderilmez.
        const urlScore = prev && prev.host === v.host ? prev.score : 0;
        if (v.verdict === "WARN") pushTabState(tabId, record(url, v), urlScore);
      }
      if (v.verdict === "BLOCK") await block(tabId, url, v);
      return null;
    }

    case "GRANT_PASS": {
      // Sekme/domain'i yalnızca eklentinin kendi engel sayfası belirtebilir; içerik betikleri kendi sekmesi için ister.
      const fromExtensionPage = (sender.url ?? "").startsWith("chrome-extension://");
      const targetTab = fromExtensionPage && typeof msg.tabId === "number" ? msg.tabId : tabId;
      const domain = fromExtensionPage && typeof msg.domain === "string" ? msg.domain : domainOf(sender.url);
      if (targetTab === undefined || !domain) return null;
      await state.grantPass(targetTab, domain);
      if (msg.alwaysTrust === true) await state.addException(domain);
      await setBadge(targetTab, "ALLOW");
      return null;
    }

    case "LEAVE_PAGE":
      if (tabId !== undefined) {
        await chrome.tabs.goBack(tabId).catch(() => chrome.tabs.update(tabId, { url: "chrome://newtab/" }));
      }
      return null;

    default:
      return null;
  }
}

declare const __VIGIL_BUILD_ID__: string | undefined;

export async function checkSelfUpdate(currentBuildId = typeof __VIGIL_BUILD_ID__ !== "undefined" ? __VIGIL_BUILD_ID__ : "dev"): Promise<boolean> {
  if (currentBuildId === "dev") return false;
  try {
    const r = await fetch(chrome.runtime.getURL("build.json"), { cache: "no-store" });
    if (!r.ok) return false;
    const disk = (await r.json()) as { buildId?: string };
    if (disk.buildId && disk.buildId !== currentBuildId) {
      chrome.runtime.reload();
      return true;
    }
  } catch { /* testlerde veya build.json yoksa sessizce geç */ }
  return false;
}

export async function refreshHealth(): Promise<boolean> {
  if (await checkSelfUpdate()) return false;
  const up = await health();
  await state.setDaemonUp(up);
  await chrome.action.setBadgeText({ text: up ? "" : "OFF" });
  if (!up) await chrome.action.setBadgeBackgroundColor({ color: "#6b7280" });
  await chrome.action.setTitle({ title: up ? "VigilLocal — koruma açık" : "VigilLocal — Yerel Motor Kapalı (temel koruma açık)" });
  return up;
}
