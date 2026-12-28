// Hassas alan tanıma. Değerler yalnızca olay anında desen kontrolünden geçer; hiçbir yere yazılmaz.
import { isKnownExfilUrl, isTrustedPaymentHost, registrableDomainOf, sameSiteRegistrable } from "../lib/exfil_rules";
import { looksLikeCard } from "../lib/luhn";
import { isValidTckn } from "../lib/tckn";
import type { DomSignals, FieldKind } from "../lib/types";
import { BRANDS, fold } from "../lib/vault_data";

type Field = HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;

const IGNORED_TYPES = new Set(["hidden", "checkbox", "radio", "submit", "button", "image", "file", "reset", "range", "color"]);
const MAX_FIELDS = 500;
const MAX_BRAND_ELEMENTS = 300;
const MAX_BRAND_CHARS = 50_000;

const TEXT_RULES: [FieldKind, RegExp][] = [
  ["CVV", /\b(cvv2?|cvc2?|cvn|csc|guvenlik kodu|kart dogrulama( kodu)?|security code|card code|kart sifresi|atm sifresi|pin)\b/],
  ["EXPIRY", /\b(son kullanma( tarihi)?|skt|exp|expir\w*|exp date|gecerlilik( tarihi)?|mm ?\/ ?yy|ay ?\/ ?yil)\b/],
  ["TCKN", /\b(tckn|tc ?no|tc ?kimlik( no| numarasi)?|t ?c ?kimlik( no| numarasi)?|kimlik ?(no|numarasi)|identity ?(no|number)|national ?id|tc)\b/],
  ["SMS_CODE", /\b(sms( kodu| code| sifresi)?|dogrulama kodu|onay kodu|otp|tek kullanimlik( sifre| kod)?|verification code|one ?time( code| password)?)\b/],
  ["CARD", /\b(cc ?num(ber)?|ccnum|card ?(no|num(ber)?)|cardnumber|kart ?(no|num(arasi)?)|kartno|kredi karti( no| numarasi)?|banka karti( no| numarasi)?|pan)\b/],
];
const PASSWORD_TEXT = /\b(sifre|parola|password|passwd|pwd)\b/;

function normalize(s: string): string {
  return fold(s).replace(/[_\-.:[\](),]+/g, " ").replace(/\s+/g, " ").trim();
}

function describe(el: Field): string {
  const parts = [el.getAttribute("name"), el.id, el.getAttribute("placeholder"), el.getAttribute("aria-label"), el.getAttribute("title")];
  for (const l of Array.from(el.labels ?? [])) parts.push(l.textContent);
  return normalize(parts.filter(Boolean).join(" "));
}

function fromAutocomplete(el: Field): FieldKind | null {
  const ac = (el.getAttribute("autocomplete") ?? "").toLowerCase().split(/\s+/);
  if (ac.includes("cc-number")) return "CARD";
  if (ac.includes("cc-csc")) return "CVV";
  if (ac.some((t) => t.startsWith("cc-exp"))) return "EXPIRY";
  if (ac.includes("one-time-code")) return "SMS_CODE";
  if (ac.includes("current-password") || ac.includes("new-password")) return "PASSWORD";
  return null;
}

/** Sıra: autocomplete → metin desenleri (CVV, SKT, TCKN, SMS, kart) → type=password → şifre metni. */
export function classifyField(el: Element): FieldKind | null {
  if (!(el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement)) return null;
  const type = el instanceof HTMLInputElement ? (el.getAttribute("type") ?? "text").toLowerCase() : "";
  if (IGNORED_TYPES.has(type)) return null;
  const auto = fromAutocomplete(el);
  if (auto) return auto;
  const text = describe(el);
  for (const [kind, re] of TEXT_RULES) if (re.test(text)) return kind;
  if (type === "password") return "PASSWORD";
  if (PASSWORD_TEXT.test(text)) return "PASSWORD";
  return null;
}

/** Yazılan değer kart numarası veya T.C. kimlik no deseninde mi? Değer saklanmaz. */
export function classifyValue(value: string): "CARD" | "TCKN" | null {
  if (looksLikeCard(value)) return "CARD";
  if (isValidTckn(value.trim())) return "TCKN";
  return null;
}

/** Alt bilgi/menü/buton içindeki ya da başka siteye giden linkteki öğeler (sosyal medya ikonları) marka sayılmaz. */
function isDecorative(el: Element, doc: Document): boolean {
  if (el.closest("footer, nav, button")) return true;
  const link = el.closest("a[href]");
  if (!link) return false;
  try {
    return new URL(link.getAttribute("href") ?? "", doc.baseURI).hostname !== new URL(doc.baseURI).hostname;
  } catch {
    return false;
  }
}

const SCAM_PHRASE_RULES: [string, RegExp][] = [
  ["ceza", /(^|[^a-z0-9])ceza/],
  ["borc", /(^|[^a-z0-9])borc/],
  ["odeme", /(^|[^a-z0-9])odeme/],
  ["iade", /(^|[^a-z0-9])iade/],
  ["tebligat", /(^|[^a-z0-9])tebligat/],
  ["icra", /(^|[^a-z0-9])icra/],
  ["son-gun", /(^|[^a-z0-9])son\s+gun/],
  ["askiya", /(^|[^a-z0-9])askiya/],
  ["dogrula", /(^|[^a-z0-9])dogrula/],
  ["kargo-ucreti", /(^|[^a-z0-9])kargo\s+ucret/],
  ["gumruk", /(^|[^a-z0-9])gumruk/],
  ["kazandiniz", /(^|[^a-z0-9])kazandiniz/],
  ["hediye", /(^|[^a-z0-9])hediye/],
  ["aidat", /(^|[^a-z0-9])aidat/],
];

function collectHeadingText(doc: Document, selector: string, includeImgAttrs: boolean): string {
  const pieces: string[] = [doc.title];
  let total = doc.title.length;
  const els = Array.from(doc.querySelectorAll(selector)).filter((el) => !isDecorative(el, doc));
  for (let i = 0; i < els.length && i < MAX_BRAND_ELEMENTS && total < MAX_BRAND_CHARS; i++) {
    const el = els[i];
    const t = includeImgAttrs && el instanceof HTMLImageElement ? `${el.alt} ${el.title}` : el.textContent ?? "";
    pieces.push(t);
    total += t.length;
  }
  return fold(pieces.join(" \n ")).slice(0, MAX_BRAND_CHARS);
}

/** Sayfa başlığı, başlıklar ve görsel açıklamalarında geçen marka id'leri (en fazla 20). */
export function findBrandHits(doc: Document): string[] {
  const text = collectHeadingText(doc, "h1, h2, h3, img[alt], img[title]", true);
  const compact = text.replace(/[\s-]+/g, "");
  const hits: string[] = [];
  for (const b of BRANDS) {
    const hit = b.keywords.some((k) =>
      k.mode === "substring" ? compact.includes(k.text) : new RegExp(`(^|[^a-z0-9])${k.text}([^a-z0-9]|$)`).test(text),
    );
    if (hit) hits.push(b.id);
    if (hits.length >= 20) break;
  }
  return hits;
}

/** Sayfa başlığı, başlıklar ve form etiketlerinde geçen tuzak ifade kimlikleri (en fazla 10). */
export function findScamPhrases(doc: Document): string[] {
  const text = collectHeadingText(doc, "h1, h2, h3, legend, label, button", false);
  const hits: string[] = [];
  for (const [id, re] of SCAM_PHRASE_RULES) {
    if (re.test(text)) hits.push(id);
    if (hits.length >= 10) break;
  }
  return hits;
}

export function collectSignals(doc: Document, pageUrl: string): DomSignals {
  const s: DomSignals = {
    has_card_field: false, has_cvv_field: false, has_expiry_field: false, has_tckn_field: false,
    has_sms_code_field: false, has_password_field: false, form_action_external: false,
    is_https: pageUrl.startsWith("https:"), brand_hits: [], has_text_input: false, scam_phrases: [],
    exfil_known_endpoint: null, exfil_cross_domain_target: null, exfil_sensitive_payload: false,
  };
  let pageHost = "";
  try { pageHost = new URL(pageUrl).hostname; } catch { /* yoksay */ }
  const fields = Array.from(doc.querySelectorAll("input, select, textarea")).slice(0, MAX_FIELDS);
  for (const el of fields) {
    const type = el instanceof HTMLInputElement ? (el.getAttribute("type") ?? "text").toLowerCase() : "";
    if (!IGNORED_TYPES.has(type)) s.has_text_input = true;
    const kind = classifyField(el);
    if (!kind) continue;
    if (kind === "CARD") s.has_card_field = true;
    if (kind === "CVV") s.has_cvv_field = true;
    if (kind === "EXPIRY") s.has_expiry_field = true;
    if (kind === "TCKN") s.has_tckn_field = true;
    if (kind === "SMS_CODE") s.has_sms_code_field = true;
    if (kind === "PASSWORD") s.has_password_field = true;
    const form = (el as Field).form;
    const action = form?.getAttribute("action");
    if (action && pageHost) {
      try {
        const actionUrl = new URL(action, pageUrl);
        const target = actionUrl.hostname;
        const knownEp = isKnownExfilUrl(actionUrl.href);
        if (knownEp) {
          s.form_action_external = true;
          s.exfil_known_endpoint = knownEp;
        } else if (target && !sameSiteRegistrable(target, pageHost) && !isTrustedPaymentHost(target)) {
          s.form_action_external = true;
          s.exfil_cross_domain_target ??= registrableDomainOf(target);
        }
      } catch { /* geçersiz action yoksayılır */ }
    }
  }
  s.brand_hits = findBrandHits(doc);
  s.scam_phrases = findScamPhrases(doc);
  return s;
}
