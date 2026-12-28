// Katman 4: canlı form kalkanı. Kalkan kararı yereldir; daemon beklenmez.
import type { DomSignals, FieldKind } from "../lib/types";
import { renderReasons } from "../ui/reasons";
import { showShieldOverlay } from "../ui/block_overlay";
import { classifyField, classifyValue, collectSignals, findBrandHits } from "./field_classifier";
import { shouldShield } from "./policy";

export interface TabState {
  /** Kararın ait olduğu host; farklı bir sayfaya ait itme mesajları yok sayılır. */
  host?: string;
  trusted: boolean;
  passed: boolean;
  urlScore: number;
  verdict: "ALLOW" | "WARN" | "BLOCK" | null;
  reasons: string[];
}

export interface ShieldDeps {
  send(msg: { type: string; [k: string]: unknown }): Promise<unknown>;
  isTop: boolean;
  pageUrl: string;
  onWarn?(lines: string[]): void;
}

const SCAN_DEBOUNCE_MS = 500;
const PAGE_HOOK_STATE_EVENT = "__vigil_state_sync__";
const PAGE_HOOK_REPORT_EVENT = "__vigil_exfil_report__";

function genNonce(): string {
  if (typeof crypto !== "undefined" && typeof crypto.getRandomValues === "function") {
    const buf = new Uint8Array(16);
    crypto.getRandomValues(buf);
    return Array.from(buf, (b) => b.toString(16).padStart(2, "0")).join("");
  }
  return `${Math.random().toString(36).slice(2)}${Date.now().toString(36)}`.padEnd(24, "0");
}

const normHost = (h: string) => h.toLowerCase().replace(/\.$/, "");

/** about:blank / srcdoc çerçeveleri üst sayfanın kökenini miras alır; güven kararı o kökene göre verilir. */
export function effectiveFrameUrl(href: string, origin: string): string {
  if (/^https?:/i.test(href)) return href;
  if (origin && origin !== "null") return `${origin}/`;
  return href;
}

/** Shadow DOM içindeki alanlar için olayın gerçek hedefi. */
function realTarget(e: Event): EventTarget | null {
  return (e.composedPath?.()[0] as EventTarget | undefined) ?? e.target;
}

function shieldReason(kind: FieldKind, brandHits: string[]): string | null {
  switch (kind) {
    case "CARD": case "CVV": case "EXPIRY": return "CARD_FORM_ON_UNTRUSTED_DOMAIN";
    case "TCKN": return "TCKN_FORM_ON_UNTRUSTED_DOMAIN";
    case "SMS_CODE": return "SMS_CODE_FORM_ON_UNTRUSTED_DOMAIN";
    case "PASSWORD": return brandHits[0] ? `PASSWORD_FORM_WITH_BRAND:${brandHits[0]}` : null;
  }
}

function anySensitive(s: DomSignals): boolean {
  return s.has_card_field || s.has_cvv_field || s.has_expiry_field || s.has_tckn_field || s.has_sms_code_field || s.has_password_field;
}

export function installShield(doc: Document, deps: ShieldDeps): { dispose(): void; applyTabState(s: TabState): void } {
  // Güven bilgisi gelene kadar çerçeve güvenilmeyen sayılır (fail-safe).
  const st = { trusted: false, passed: false, urlScore: 0, warnLocked: false, tabReasons: [] as string[], pageHasSensitiveForm: false };
  const hookNonce = genNonce();
  const win = doc.defaultView;
  const syncHookState = () => {
    if (!win) return;
    try {
      win.dispatchEvent(new win.CustomEvent(PAGE_HOOK_STATE_EVENT, {
        detail: { nonce: hookNonce, trusted: st.trusted, passed: st.passed, pageHasSensitiveForm: st.pageHasSensitiveForm },
      }));
    } catch { /* ignore */ }
  };
  let overlayOpen = false;
  let lastSent = "";
  let scanTimer: ReturnType<typeof setTimeout> | undefined;
  let host = "";
  try { host = new URL(deps.pageUrl).hostname; } catch { /* yoksay */ }

  let warnShown = false;
  const applyTabState = (s: TabState | undefined | null) => {
    if (!s || (s.host && normHost(s.host) !== normHost(host))) return;
    st.passed = st.passed || !!s.passed;
    st.urlScore = Math.max(st.urlScore, s.urlScore ?? 0);
    if (s.reasons?.length) st.tabReasons = s.reasons;
    if (s.verdict === "WARN" && !st.passed) {
      st.warnLocked = true;
      if (!warnShown) {
        warnShown = true;
        deps.onWarn?.(renderReasons(st.tabReasons, host));
      }
    }
    syncHookState();
  };

  deps.send({ type: "IS_TRUSTED", url: deps.pageUrl }).then((t) => { st.trusted = t === true; syncHookState(); }).catch(() => {});
  if (deps.isTop) {
    deps.send({ type: "GET_TAB_STATE" }).then((raw) => applyTabState(raw as TabState | undefined)).catch(() => {});
  }
  syncHookState();

  const ctx = (kind: FieldKind) => ({
    trusted: st.trusted,
    passed: st.passed,
    brandMismatch: kind === "PASSWORD" ? findBrandHits(doc).length > 0 : false,
    urlScore: st.urlScore,
  });

  const openShield = (kind: FieldKind, extraReasons: string[] = []) => {
    if (overlayOpen) return;
    overlayOpen = true;
    const first = shieldReason(kind, kind === "PASSWORD" ? findBrandHits(doc) : []);
    const allReasons = [...extraReasons, ...(first ? [first] : []), ...st.tabReasons];
    const lines = renderReasons(allReasons, host);
    showShieldOverlay({
      host,
      lines: lines.length ? lines : ["Bu site bilinen güvenilir kurumlar listesinde yok."],
      onLeave: () => {
        overlayOpen = false;
        void deps.send({ type: "LEAVE_PAGE" }).catch(() => {});
      },
      onProceed: (alwaysTrust) => {
        overlayOpen = false;
        st.passed = true;
        st.warnLocked = false;
        syncHookState();
        void deps.send({ type: "GRANT_PASS", alwaysTrust }).catch(() => {});
      },
    });
  };

  const onFocus = (e: Event) => {
    const t = realTarget(e) as Element | null;
    if (!t || st.trusted) return;
    const kind = classifyField(t);
    if (kind && shouldShield(kind, ctx(kind))) {
      (t as HTMLElement).blur?.();
      openShield(kind);
    }
  };

  const onInput = (e: Event) => {
    const t = realTarget(e);
    if (st.trusted || !(t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement)) return;
    const kind = classifyValue(t.value);
    if (kind && shouldShield(kind, ctx(kind))) {
      t.value = "";
      (t as HTMLElement).blur?.();
      openShield(kind);
    }
  };

  const onSubmit = (e: Event) => {
    const form = e.target;
    if (st.trusted || !(form instanceof HTMLFormElement)) return;
    const kinds = Array.from(form.querySelectorAll("input, select, textarea"))
      .map((el) => classifyField(el))
      .filter((k): k is FieldKind => k !== null);
    if (!kinds.length) return;
    const shieldKind = kinds.find((k) => shouldShield(k, ctx(k)));
    if (shieldKind || (st.warnLocked && !st.passed)) {
      e.preventDefault();
      e.stopImmediatePropagation();
      openShield(shieldKind ?? kinds[0]);
    }
  };

  const onExfilReport = (e: Event) => {
    if (st.trusted || st.passed) return;
    const d = (e as CustomEvent).detail as {
      action?: "warn" | "block";
      reason?: string;
      detail?: string;
      method?: string;
      targetUrl?: string;
      hasSensitivePayload?: boolean;
      pageHasSensitiveForm?: boolean;
    } | undefined;
    if (!d || !d.reason || !d.detail) return;
    if (d.action === "block") {
      openShield("CARD", [`${d.reason}:${d.detail}`]);
      if (d.targetUrl) {
        void deps.send({
          type: "EXFIL_EVENT",
          url: deps.pageUrl,
          targetUrl: d.targetUrl,
          method: d.method ?? "POST",
          hasSensitivePayload: !!d.hasSensitivePayload,
          pageHasSensitiveForm: !!d.pageHasSensitiveForm || st.pageHasSensitiveForm,
        }).catch(() => {});
      }
    } else if (d.action === "warn" && deps.isTop) {
      const s = collectSignals(doc, deps.pageUrl);
      s.exfil_cross_domain_target = d.detail;
      const key = JSON.stringify(s);
      if (key !== lastSent) {
        lastSent = key;
        void deps.send({ type: "DOM_SIGNALS", url: deps.pageUrl, signals: s }).catch(() => {});
      }
    }
  };

  const scan = () => {
    if (st.trusted) return;
    const s = collectSignals(doc, deps.pageUrl);
    const sensitive = anySensitive(s);
    if (sensitive !== st.pageHasSensitiveForm) {
      st.pageHasSensitiveForm = sensitive;
      syncHookState();
    }
    if (!deps.isTop) return;
    const hasBrandForm = !!(s.has_text_input && s.brand_hits.length > 0);
    if (!sensitive && !hasBrandForm && !s.exfil_known_endpoint) return;
    const key = JSON.stringify(s);
    if (key === lastSent) return;
    lastSent = key;
    void deps.send({ type: "DOM_SIGNALS", url: deps.pageUrl, signals: s }).catch(() => {});
  };
  const scheduleScan = () => {
    clearTimeout(scanTimer);
    scanTimer = setTimeout(scan, SCAN_DEBOUNCE_MS);
  };

  doc.addEventListener("focusin", onFocus, true);
  doc.addEventListener("input", onInput, true);
  doc.addEventListener("submit", onSubmit, true);
  win?.addEventListener(PAGE_HOOK_REPORT_EVENT, onExfilReport, true);
  const observer = new MutationObserver(scheduleScan);
  observer.observe(doc.documentElement, { childList: true, subtree: true });
  if (doc.readyState === "loading") doc.addEventListener("DOMContentLoaded", scheduleScan, { once: true });
  else scheduleScan();

  return {
    applyTabState,
    dispose() {
      doc.removeEventListener("focusin", onFocus, true);
      doc.removeEventListener("input", onInput, true);
      doc.removeEventListener("submit", onSubmit, true);
      win?.removeEventListener(PAGE_HOOK_REPORT_EVENT, onExfilReport, true);
      observer.disconnect();
      clearTimeout(scanTimer);
    },
  };
}
