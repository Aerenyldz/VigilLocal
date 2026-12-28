// MAIN world interceptor (document_start): catches fetch, XMLHttpRequest, sendBeacon and programmatic form submits
// BEFORE page scripts can cache originals. Zero payload/body data leaves this closure.
import { evaluateRequest } from "./lib/exfil_rules";

const STATE_EVENT = "__vigil_state_sync__";
const REPORT_EVENT = "__vigil_exfil_report__";

export interface HookController {
  dispose(): void;
}

export function installPageHook(win: Window & typeof globalThis = window): HookController {
  const w = win as any;
  if (w.__vigilPageHookInstalled) return { dispose() {} };
  try {
    Object.defineProperty(w, "__vigilPageHookInstalled", { value: true, configurable: true, enumerable: false });
  } catch { /* ignore */ }

  // Capture originals in closure immediately at document_start so page scripts cannot tamper with them.
  const OrigCustomEvent = win.CustomEvent;
  const origDispatch = win.dispatchEvent.bind(win);
  const origAddListener = win.addEventListener.bind(win);
  const origRemoveListener = win.removeEventListener.bind(win);
  const origFetch = typeof win.fetch === "function" ? win.fetch.bind(win) : null;
  const origXhrOpen = win.XMLHttpRequest?.prototype?.open;
  const origXhrSend = win.XMLHttpRequest?.prototype?.send;
  const origSendBeacon = win.navigator?.sendBeacon ? win.navigator.sendBeacon.bind(win.navigator) : null;
  const origFormSubmit = win.HTMLFormElement?.prototype?.submit;
  const origFormRequestSubmit = win.HTMLFormElement?.prototype?.requestSubmit;
  const OrigFormData = win.FormData;

  const state = {
    trusted: false,
    passed: false,
    pageHasSensitiveForm: false,
    nonce: null as string | null,
  };

  // One-time nonce binding so malicious page JS cannot spoof trusted/passed state.
  // Content script passes the nonce on its first event; subsequent updates must match it.
  const onState = (e: Event) => {
    const detail = (e as CustomEvent).detail;
    if (!detail || typeof detail !== "object") return;
    if (typeof detail.nonce !== "string" || detail.nonce.length < 16) return;
    if (state.nonce === null) {
      state.nonce = detail.nonce;
    } else if (state.nonce !== detail.nonce) {
      return;
    }
    if (typeof detail.trusted === "boolean") state.trusted = detail.trusted;
    if (typeof detail.passed === "boolean") state.passed = detail.passed;
    if (typeof detail.pageHasSensitiveForm === "boolean") state.pageHasSensitiveForm = detail.pageHasSensitiveForm;
  };
  origAddListener(STATE_EVENT, onState, true);

  const report = (payload: {
    action: "warn" | "block";
    reason: string;
    detail: string;
    method: string;
    targetUrl: string;
    hasSensitivePayload: boolean;
  }) => {
    // Only send target origin/host + method + boolean flags — NEVER body, query string, or values.
    let safeTarget = "";
    try {
      const u = new URL(payload.targetUrl, win.location.href);
      safeTarget = `${u.origin}${u.pathname}`;
    } catch {
      safeTarget = payload.detail;
    }
    origDispatch(
      new OrigCustomEvent(REPORT_EVENT, {
        detail: {
          action: payload.action,
          reason: payload.reason,
          detail: payload.detail,
          method: payload.method,
          targetUrl: safeTarget,
          hasSensitivePayload: payload.hasSensitivePayload,
          pageHasSensitiveForm: state.pageHasSensitiveForm,
        },
      }),
    );
  };

  const check = (targetUrl: string, method: string, body: unknown): boolean => {
    if (state.trusted || state.passed) return true;
    const res = evaluateRequest({
      pageUrl: win.location.href,
      targetUrl,
      method,
      body,
      pageHasSensitiveForm: state.pageHasSensitiveForm,
    });
    if (res.action === "block" && res.reason && res.detail) {
      report({
        action: "block",
        reason: res.reason,
        detail: res.detail,
        method,
        targetUrl,
        hasSensitivePayload: res.hasSensitivePayload,
      });
      return false;
    }
    if (res.action === "warn" && res.reason && res.detail) {
      report({
        action: "warn",
        reason: res.reason,
        detail: res.detail,
        method,
        targetUrl,
        hasSensitivePayload: false,
      });
    }
    return true;
  };

  if (origFetch) {
    w.fetch = function (input: RequestInfo | URL, init?: RequestInit) {
      let url = "";
      let method = "GET";
      let body: unknown = init?.body ?? null;
      try {
        if (typeof input === "string") url = input;
        else if (input instanceof URL) url = input.href;
        else if (input && typeof (input as Request).url === "string") {
          url = (input as Request).url;
          if (!init?.method && (input as Request).method) method = (input as Request).method;
        }
        if (init?.method) method = init.method;
      } catch { /* ignore */ }
      if (url && !check(url, method, body)) {
        const err = typeof DOMException !== "undefined"
          ? new DOMException("VigilLocal: şüpheli veri gönderimi engellendi", "AbortError")
          : new Error("VigilLocal: şüpheli veri gönderimi engellendi");
        return Promise.reject(err);
      }
      return origFetch(input, init);
    };
  }

  const xhrMeta = new WeakMap<XMLHttpRequest, { method: string; url: string }>();
  if (origXhrOpen && origXhrSend) {
    win.XMLHttpRequest.prototype.open = function (this: XMLHttpRequest, method: string, url: string | URL, ...rest: any[]) {
      try {
        xhrMeta.set(this, { method: String(method || "GET"), url: typeof url === "string" ? url : url.href });
      } catch { /* ignore */ }
      return (origXhrOpen as any).call(this, method, url, ...rest);
    };
    win.XMLHttpRequest.prototype.send = function (this: XMLHttpRequest, body?: Document | XMLHttpRequestBodyInit | null) {
      const meta = xhrMeta.get(this);
      if (meta && !check(meta.url, meta.method, body)) {
        try {
          this.dispatchEvent(new Event("error"));
          this.dispatchEvent(new Event("abort"));
          this.dispatchEvent(new Event("loadend"));
        } catch { /* ignore */ }
        return;
      }
      return origXhrSend.call(this, body);
    };
  }

  if (origSendBeacon && win.navigator) {
    try {
      win.navigator.sendBeacon = function (url: string | URL, data?: BodyInit | null): boolean {
        const u = typeof url === "string" ? url : url.href;
        if (!check(u, "BEACON", data)) return false;
        return origSendBeacon(url, data);
      };
    } catch { /* navigator may be read-only in some environments */ }
  }

  const checkForm = (form: HTMLFormElement): boolean => {
    const action = form.getAttribute("action") || win.location.href;
    let body: unknown = null;
    try {
      if (OrigFormData) body = new OrigFormData(form);
    } catch { /* ignore */ }
    return check(action, "FORM", body);
  };

  if (origFormSubmit) {
    win.HTMLFormElement.prototype.submit = function (this: HTMLFormElement) {
      if (!checkForm(this)) return;
      return origFormSubmit.call(this);
    };
  }
  if (origFormRequestSubmit) {
    win.HTMLFormElement.prototype.requestSubmit = function (this: HTMLFormElement, submitter?: HTMLElement | null) {
      if (!checkForm(this)) return;
      return origFormRequestSubmit.call(this, submitter as any);
    };
  }

  return {
    dispose() {
      origRemoveListener(STATE_EVENT, onState, true);
      if (origFetch) w.fetch = origFetch;
      if (origXhrOpen) win.XMLHttpRequest.prototype.open = origXhrOpen;
      if (origXhrSend) win.XMLHttpRequest.prototype.send = origXhrSend;
      if (origSendBeacon) try { win.navigator.sendBeacon = origSendBeacon; } catch { /* ignore */ }
      if (origFormSubmit) win.HTMLFormElement.prototype.submit = origFormSubmit;
      if (origFormRequestSubmit) win.HTMLFormElement.prototype.requestSubmit = origFormRequestSubmit;
      delete w.__vigilPageHookInstalled;
    },
  };
}

if (typeof window !== "undefined") {
  installPageHook(window);
}
