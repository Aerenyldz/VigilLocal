// RAM-only exfiltration evaluation rules shared by page_hook.ts (MAIN world) and content.ts (ISOLATED world).
// Zero network, zero disk storage, zero logging of payloads or field values.
import exfilData from "../../../brand-vault/exfil_endpoints.json";
import { looksLikeCard } from "./luhn";
import { isValidTckn } from "./tckn";

const KNOWN_EXFIL_HOSTS = new Set<string>(exfilData.known_exfil_hosts.map((h) => h.toLowerCase()));
const KNOWN_EXFIL_PREFIXES: string[] = exfilData.known_exfil_prefixes.map((p) => p.toLowerCase());
const TRUSTED_PAYMENT_DOMAINS = new Set<string>(exfilData.trusted_payment_domains.map((d) => d.toLowerCase()));
const ANALYTICS_DOMAINS = new Set<string>(exfilData.analytics_ignore_domains.map((d) => d.toLowerCase()));

// Common multi-label public suffixes (especially TR) so foo.com.tr and bar.com.tr are NOT treated as same-site.
const MULTI_PART_SUFFIXES = new Set<string>([
  "com.tr", "org.tr", "net.tr", "gov.tr", "edu.tr", "pol.tr", "tsk.tr", "bel.tr", "k12.tr", "av.tr", "gen.tr", "web.tr", "biz.tr", "info.tr", "tv.tr", "bbs.tr", "name.tr", "tel.tr", "dr.tr", "mil.tr",
  "co.uk", "org.uk", "gov.uk", "ac.uk", "net.uk",
  "com.au", "net.au", "org.au", "com.br", "co.jp", "co.kr", "com.cn", "com.de", "com.fr", "com.mx", "co.za", "co.in", "com.ua", "com.ru",
]);

const SENSITIVE_KEY_RE = /(^|[_\-.[\s])(card[_\-\s]?(no|num(ber)?)|cc[_\-\s]?num|kart[_\-\s]?(no|num)|cvv2?|cvc2?|csc|skt|expir\w*|tckn|tc[_\-\s]?kimlik|kimlik[_\-\s]?no|sms[_\-\s]?code|otp|dogrulama[_\-\s]?kodu|password|passwd|pwd|sifre|parola)($|[_\-.\]\s]|\b)/i;

const normHost = (h: string) => h.toLowerCase().replace(/\.$/, "");

export function registrableDomainOf(host: string): string {
  const h = normHost(host);
  if (!h || isIpLiteral(h)) return h;
  const parts = h.split(".").filter(Boolean);
  if (parts.length <= 2) return h;
  const last2 = `${parts[parts.length - 2]}.${parts[parts.length - 1]}`;
  if (MULTI_PART_SUFFIXES.has(last2)) {
    return parts.slice(-3).join(".");
  }
  return last2;
}

export function sameSiteRegistrable(hostA: string, hostB: string): boolean {
  const a = registrableDomainOf(hostA);
  const b = registrableDomainOf(hostB);
  return !!a && !!b && a === b;
}

function isIpv4Literal(host: string): boolean {
  const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(host);
  if (!m) return false;
  return m.slice(1).every((o) => Number(o) >= 0 && Number(o) <= 255);
}

function isIpv4Local(host: string): boolean {
  const parts = host.split(".").map(Number);
  if (parts.length !== 4 || parts.some((n) => Number.isNaN(n))) return false;
  const [a, b] = parts;
  return a === 127 || a === 10 || a === 0 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) || (a === 169 && b === 254);
}

function isIpLiteral(host: string): boolean {
  const h = host.replace(/^\[|\]$/g, "").toLowerCase();
  return isIpv4Literal(h) || h.includes(":");
}

function isLocalHost(host: string): boolean {
  const h = normHost(host).replace(/^\[|\]$/g, "");
  if (h === "localhost" || h === "::1" || h === "::") return true;
  if (isIpv4Literal(h)) return isIpv4Local(h);
  if (/^(fc|fd|fe8|fe9|fea|feb)/i.test(h)) return true;
  return false;
}

export function isKnownExfilUrl(targetUrl: string): string | null {
  let u: URL;
  try {
    u = new URL(targetUrl);
  } catch {
    return null;
  }
  if (u.protocol !== "http:" && u.protocol !== "https:") return null;
  const host = normHost(u.hostname);
  if (!host) return null;
  if (isIpLiteral(host) && !isLocalHost(host)) return host;
  for (const h of KNOWN_EXFIL_HOSTS) {
    if (host === h || host.endsWith(`.${h}`)) return host;
  }
  const hostPath = `${host}${u.pathname.toLowerCase()}`;
  for (const prefix of KNOWN_EXFIL_PREFIXES) {
    if (hostPath.startsWith(prefix)) return host;
  }
  return null;
}

export function isTrustedPaymentHost(host: string): boolean {
  const h = normHost(host);
  if (!h || isLocalHost(h)) return true;
  const reg = registrableDomainOf(h);
  return TRUSTED_PAYMENT_DOMAINS.has(reg) || TRUSTED_PAYMENT_DOMAINS.has(h);
}

export function isAnalyticsHost(host: string): boolean {
  const reg = registrableDomainOf(host);
  return ANALYTICS_DOMAINS.has(reg);
}

function valueLooksSensitive(val: string): boolean {
  const s = val.trim();
  if (!s) return false;
  if (s.length >= 11 && isValidTckn(s)) return true;
  if (s.length >= 12 && looksLikeCard(s)) return true;
  return false;
}

function scanObject(obj: Record<string, unknown>, depth: number): boolean {
  if (depth > 3) return false;
  let checked = 0;
  for (const [k, v] of Object.entries(obj)) {
    if (++checked > 80) break;
    if (typeof v === "string") {
      if (v.trim() && (SENSITIVE_KEY_RE.test(k) || valueLooksSensitive(v))) return true;
    } else if (typeof v === "number") {
      if (SENSITIVE_KEY_RE.test(k) || valueLooksSensitive(String(v))) return true;
    } else if (v && typeof v === "object" && !Array.isArray(v)) {
      if (scanObject(v as Record<string, unknown>, depth + 1)) return true;
    }
  }
  return false;
}

/** RAM-only inspection of request body for sensitive card/TCKN/CVV/OTP/password data. Never stored or logged. */
export function payloadHasSensitiveData(body: unknown): boolean {
  if (body == null) return false;
  try {
    if (typeof FormData !== "undefined" && body instanceof FormData) {
      let count = 0;
      for (const [k, v] of body.entries()) {
        if (++count > 80) break;
        if (typeof v === "string" && v.trim()) {
          if (SENSITIVE_KEY_RE.test(k) || valueLooksSensitive(v)) return true;
        }
      }
      return false;
    }
    if (typeof URLSearchParams !== "undefined" && body instanceof URLSearchParams) {
      let count = 0;
      for (const [k, v] of body.entries()) {
        if (++count > 80) break;
        if (v.trim() && (SENSITIVE_KEY_RE.test(k) || valueLooksSensitive(v))) return true;
      }
      return false;
    }
    if (typeof body === "string") {
      if (body.length > 65_536) return false;
      const trimmed = body.trim();
      if (!trimmed) return false;
      if (trimmed.startsWith("{")) {
        try {
          const parsed = JSON.parse(trimmed) as unknown;
          if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
            return scanObject(parsed as Record<string, unknown>, 0);
          }
        } catch { /* fall through to regex scan */ }
      }
      if (trimmed.includes("=")) {
        try {
          const usp = new URLSearchParams(trimmed);
          let count = 0;
          for (const [k, v] of usp.entries()) {
            if (++count > 80) break;
            if (v.trim() && (SENSITIVE_KEY_RE.test(k) || valueLooksSensitive(v))) return true;
          }
          return false;
        } catch { /* fall through */ }
      }
      // Raw string fallback: check for standalone 13-19 digit card or 11-digit TCKN
      const digitRuns = trimmed.match(/\b(?:\d[ -]?){11,19}\b/g);
      if (digitRuns) {
        for (const run of digitRuns.slice(0, 10)) {
          if (valueLooksSensitive(run)) return true;
        }
      }
      return false;
    }
    if (typeof body === "object" && !(body instanceof Blob) && !(body instanceof ArrayBuffer) && !ArrayBuffer.isView(body)) {
      return scanObject(body as Record<string, unknown>, 0);
    }
  } catch {
    return false;
  }
  return false;
}

export interface ExfilEvalResult {
  action: "allow" | "warn" | "block";
  reason: "EXFIL_KNOWN_ENDPOINT" | "EXFIL_SENSITIVE_CROSS_DOMAIN" | "EXFIL_CROSS_DOMAIN_POST" | null;
  detail: string | null;
  hasSensitivePayload: boolean;
}

export function evaluateRequest(opts: {
  pageUrl: string;
  targetUrl: string;
  method: string;
  body: unknown;
  pageHasSensitiveForm: boolean;
}): ExfilEvalResult {
  const safe: ExfilEvalResult = { action: "allow", reason: null, detail: null, hasSensitivePayload: false };
  let page: URL;
  let target: URL;
  try {
    page = new URL(opts.pageUrl);
    target = new URL(opts.targetUrl, opts.pageUrl);
  } catch {
    return safe;
  }
  if (target.protocol !== "http:" && target.protocol !== "https:") return safe;
  if (isLocalHost(page.hostname)) return safe;

  const hasSensitivePayload = payloadHasSensitiveData(opts.body);
  const methodUpper = (opts.method || "GET").toUpperCase();
  const isWrite = methodUpper === "POST" || methodUpper === "PUT" || methodUpper === "PATCH" || methodUpper === "BEACON" || methodUpper === "FORM";

  const knownEp = isKnownExfilUrl(target.href);
  if (knownEp) {
    if (opts.pageHasSensitiveForm || hasSensitivePayload) {
      return { action: "block", reason: "EXFIL_KNOWN_ENDPOINT", detail: knownEp, hasSensitivePayload };
    }
    return safe;
  }

  if (!sameSiteRegistrable(page.hostname, target.hostname) && !isTrustedPaymentHost(target.hostname)) {
    const regTarget = registrableDomainOf(target.hostname);
    if (hasSensitivePayload) {
      return { action: "block", reason: "EXFIL_SENSITIVE_CROSS_DOMAIN", detail: regTarget, hasSensitivePayload };
    }
    if (opts.pageHasSensitiveForm && isWrite && !isAnalyticsHost(target.hostname)) {
      return { action: "warn", reason: "EXFIL_CROSS_DOMAIN_POST", detail: regTarget, hasSensitivePayload: false };
    }
  }

  return safe;
}
