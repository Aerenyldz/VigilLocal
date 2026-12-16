// @vitest-environment jsdom
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installShield } from "../src/shield/shield";

type Msg = { type: string; [k: string]: unknown };
let sent: Msg[];
let handle: { dispose(): void };

function deps(state: Partial<{ trusted: boolean; passed: boolean; urlScore: number; verdict: string | null; reasons: string[] }> = {}) {
  return {
    send: vi.fn(async (m: Msg) => {
      sent.push(m);
      if (m.type === "IS_TRUSTED") return state.trusted ?? false;
      if (m.type === "GET_TAB_STATE")
        return { trusted: state.trusted ?? false, passed: state.passed ?? false, urlScore: state.urlScore ?? 0, verdict: state.verdict ?? null, reasons: state.reasons ?? [] };
      return undefined;
    }),
    isTop: true,
    pageUrl: "https://kucukdukkan.com/odeme",
  };
}

function shieldRoot(): ShadowRoot | null {
  return document.getElementById("vigil-shield")?.shadowRoot ?? null;
}

function focus(el: HTMLElement) {
  el.dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
}

beforeEach(() => {
  sent = [];
  document.body.innerHTML = "";
  vi.useFakeTimers();
});
afterEach(() => {
  handle?.dispose();
  document.getElementById("vigil-shield")?.remove();
  vi.useRealTimers();
});

test("observes late-added card field and shields on focus", async () => {
  handle = installShield(document, deps());
  await vi.advanceTimersByTimeAsync(10);
  const el = document.createElement("input");
  el.setAttribute("autocomplete", "cc-number");
  setTimeout(() => document.body.appendChild(el), 600);
  await vi.advanceTimersByTimeAsync(1200);
  const sig = sent.find((m) => m.type === "DOM_SIGNALS") as { signals: { has_card_field: boolean } } | undefined;
  expect(sig?.signals.has_card_field).toBe(true);
  focus(el);
  expect(shieldRoot()?.textContent).toContain("DUR!");
});

test("typed card value is cleared and never sent", async () => {
  handle = installShield(document, deps());
  await vi.advanceTimersByTimeAsync(10);
  const el = document.createElement("input");
  el.name = "notlar";
  document.body.appendChild(el);
  el.value = "4111 1111 1111 1111";
  el.dispatchEvent(new Event("input", { bubbles: true }));
  expect(el.value).toBe("");
  expect(shieldRoot()?.textContent).toContain("DUR!");
  await vi.advanceTimersByTimeAsync(1000);
  expect(JSON.stringify(sent)).not.toContain("4111");
});

test("plain password on unknown site stays silent", async () => {
  handle = installShield(document, deps());
  await vi.advanceTimersByTimeAsync(10);
  const el = document.createElement("input");
  el.type = "password";
  document.body.appendChild(el);
  focus(el);
  expect(shieldRoot()).toBeNull();
});

test("trusted frame does nothing", async () => {
  handle = installShield(document, deps({ trusted: true }));
  await vi.advanceTimersByTimeAsync(10);
  const el = document.createElement("input");
  el.setAttribute("autocomplete", "cc-number");
  document.body.appendChild(el);
  focus(el);
  expect(shieldRoot()).toBeNull();
});

test("proceed is gated by checkbox and 5 second countdown, then grants a pass", async () => {
  handle = installShield(document, deps());
  await vi.advanceTimersByTimeAsync(10);
  const el = document.createElement("input");
  el.setAttribute("autocomplete", "cc-number");
  document.body.appendChild(el);
  focus(el);
  const root = shieldRoot()!;
  const proceed = root.querySelector<HTMLButtonElement>("[data-action=proceed]")!;
  const ack = root.querySelector<HTMLInputElement>("[data-action=ack]")!;
  expect(proceed.disabled).toBe(true);
  ack.checked = true;
  ack.dispatchEvent(new Event("change"));
  expect(proceed.disabled).toBe(true);
  await vi.advanceTimersByTimeAsync(5000);
  expect(proceed.disabled).toBe(false);
  proceed.click();
  await vi.advanceTimersByTimeAsync(10);
  expect(sent.some((m) => m.type === "GRANT_PASS")).toBe(true);
  expect(shieldRoot()).toBeNull();
  focus(el);
  expect(shieldRoot()).toBeNull();
});

test("submit with sensitive field on untrusted site is blocked", async () => {
  handle = installShield(document, deps());
  await vi.advanceTimersByTimeAsync(10);
  document.body.innerHTML = `<form><input name="tckn" id="t"><button>Gönder</button></form>`;
  const form = document.querySelector("form")!;
  const ev = new Event("submit", { bubbles: true, cancelable: true });
  form.dispatchEvent(ev);
  expect(ev.defaultPrevented).toBe(true);
  expect(shieldRoot()?.textContent).toContain("DUR!");
});

test("TAB_STATE push turns on the warn banner and the submit lock", async () => {
  const onWarn = vi.fn();
  const h = installShield(document, { ...deps(), onWarn });
  handle = h;
  await vi.advanceTimersByTimeAsync(10);
  h.applyTabState({ trusted: false, passed: false, urlScore: 0.62, verdict: "WARN", reasons: ["BRAND_IMPERSONATION:edevlet"] });
  expect(onWarn).toHaveBeenCalledTimes(1);
  expect(onWarn.mock.calls[0][0][0]).toContain("e-Devlet");
  document.body.innerHTML = `<form><input type="password" name="p"></form>`;
  const ev = new Event("submit", { bubbles: true, cancelable: true });
  document.querySelector("form")!.dispatchEvent(ev);
  expect(ev.defaultPrevented).toBe(true);
});

test("card field inside shadow DOM is shielded on focus", async () => {
  handle = installShield(document, deps());
  await vi.advanceTimersByTimeAsync(10);
  const host = document.createElement("div");
  document.body.appendChild(host);
  const inner = host.attachShadow({ mode: "open" });
  inner.innerHTML = `<input autocomplete="cc-number">`;
  inner.querySelector("input")!.dispatchEvent(new FocusEvent("focusin", { bubbles: true, composed: true }));
  expect(shieldRoot()?.textContent).toContain("DUR!");
});

test("about:blank and srcdoc frames use their inherited origin", async () => {
  const { effectiveFrameUrl } = await import("../src/shield/shield");
  expect(effectiveFrameUrl("about:blank", "https://www.garantibbva.com.tr")).toBe("https://www.garantibbva.com.tr/");
  expect(effectiveFrameUrl("about:srcdoc", "https://kucuk.com")).toBe("https://kucuk.com/");
  expect(effectiveFrameUrl("about:blank", "null")).toBe("about:blank");
  expect(effectiveFrameUrl("https://a.com/x?y=1", "https://a.com")).toBe("https://a.com/x?y=1");
});

test("brand page with a harmless-looking form is sent for analysis", async () => {
  document.title = "İSPARK Otopark Cezası";
  handle = installShield(document, deps());
  await vi.advanceTimersByTimeAsync(10);
  const el = document.createElement("input");
  el.placeholder = "Plaka";
  document.body.appendChild(el);
  await vi.advanceTimersByTimeAsync(700);
  const sig = sent.find((m) => m.type === "DOM_SIGNALS") as { signals: { has_text_input: boolean; brand_hits: string[] } } | undefined;
  expect(sig?.signals.has_text_input).toBe(true);
  expect(sig?.signals.brand_hits).toContain("ispark");
});
