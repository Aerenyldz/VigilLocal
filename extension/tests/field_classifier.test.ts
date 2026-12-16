// @vitest-environment jsdom
import { beforeEach, describe, expect, test } from "vitest";
import { classifyField, classifyValue, collectSignals, findBrandHits } from "../src/shield/field_classifier";

function input(attrs: Record<string, string>): HTMLInputElement {
  const el = document.createElement("input");
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  document.body.appendChild(el);
  return el;
}

function labeled(text: string, attrs: Record<string, string> = {}): HTMLInputElement {
  const id = "f" + Math.random().toString(36).slice(2);
  const label = document.createElement("label");
  label.htmlFor = id;
  label.textContent = text;
  document.body.appendChild(label);
  return input({ id, ...attrs });
}

beforeEach(() => {
  document.head.innerHTML = "";
  document.body.innerHTML = "";
});

describe("classifyField", () => {
  test("classifies by autocomplete, type and Turkish labels", () => {
    expect(classifyField(input({ autocomplete: "cc-number" }))).toBe("CARD");
    expect(classifyField(input({ type: "password" }))).toBe("PASSWORD");
    expect(classifyField(labeled("T.C. Kimlik No"))).toBe("TCKN");
    expect(classifyField(labeled("Son Kullanma Tarihi"))).toBe("EXPIRY");
    expect(classifyField(input({ placeholder: "SMS doğrulama kodu" }))).toBe("SMS_CODE");
    expect(classifyField(input({ name: "cvv2" }))).toBe("CVV");
    expect(classifyField(labeled("Kart Numarası"))).toBe("CARD");
    expect(classifyField(input({ name: "kullanici_adi" }))).toBeNull();
  });

  test("CVV shown as a password field is still CVV", () => {
    expect(classifyField(labeled("Güvenlik Kodu (CVV)", { type: "password" }))).toBe("CVV");
    expect(classifyField(labeled("Kart Doğrulama Kodu", { type: "password" }))).toBe("CVV");
  });

  test("non-text controls and card-holder name are ignored", () => {
    expect(classifyField(input({ type: "checkbox", name: "sms_izni" }))).toBeNull();
    expect(classifyField(input({ type: "hidden", name: "cc-number" }))).toBeNull();
    expect(classifyField(labeled("Kart Sahibinin Adı Soyadı"))).toBeNull();
  });
});

describe("classifyValue", () => {
  test("detects card and TCKN patterns only", () => {
    expect(classifyValue("4111 1111 1111 1111")).toBe("CARD");
    expect(classifyValue("10000000146")).toBe("TCKN");
    expect(classifyValue("05551234567")).toBeNull();
    expect(classifyValue("merhaba")).toBeNull();
  });
});

describe("page signals", () => {
  test("finds brand names in title and headings", () => {
    document.title = "HGS Borç Ödeme - PTT";
    document.body.innerHTML = "<h1>e-Devlet Kapısı</h1><img alt='Ziraat Bankası logo'>";
    const hits = findBrandHits(document);
    expect(hits).toEqual(expect.arrayContaining(["edevlet", "ptt", "hgs", "ziraat"]));
    expect(hits).not.toContain("garanti");
  });

  test("collects sensitive field flags and external form action without values", () => {
    document.body.innerHTML = `<form action="https://baska-site.xyz/topla">
      <input autocomplete="cc-number" value="4111111111111111"><input name="cvv"><input type="password"></form>`;
    const s = collectSignals(document, "https://kucukdukkan.com/odeme");
    expect(s).toMatchObject({ has_card_field: true, has_cvv_field: true, has_password_field: true, form_action_external: true, is_https: true });
    expect(JSON.stringify(s)).not.toContain("4111");
  });
});

describe("brand hits ignore decorative social icons", () => {
  test("footer, nav and off-site links are not brand hits; a same-site logo is", () => {
    document.title = "Küçük Forum";
    document.body.innerHTML = `
      <header><a href="/"><img alt="Ziraat Bankası"></a></header>
      <nav><img alt="Google"></nav>
      <a href="https://instagram.com/forum"><img alt="Instagram"></a>
      <footer><img alt="Facebook"><h3>WhatsApp destek</h3></footer>`;
    expect(findBrandHits(document)).toEqual(["ziraat"]);
  });
});

describe("fake institution pages", () => {
  test("plate-number form under an İSPARK fine heading is reported with brand, input and scam phrase", async () => {
    const { collectSignals } = await import("../src/shield/field_classifier");
    document.title = "Otopark Cezası Sorgulama";
    document.body.innerHTML = `<h2>İSPARK'tan bir Otopark Cezası Bildirimi mi aldınız?</h2>
      <form><label for="p">Plaka numaranızı girin</label><input id="p" placeholder="Örn. 34 ABC 123"><button>Göster</button></form>`;
    const s = collectSignals(document, "https://zuck.cc/tr/");
    expect(s.has_text_input).toBe(true);
    expect(s.brand_hits).toContain("ispark");
    expect(s.scam_phrases).toContain("ceza");
    expect(s.has_card_field).toBe(false);
  });

  test("ordinary search box on a blog is an input but has no brand or scam phrase", async () => {
    const { collectSignals } = await import("../src/shield/field_classifier");
    document.title = "Yemek tarifleri";
    document.body.innerHTML = `<h1>Bugünün tarifi</h1><input type="search" name="q"><input type="hidden" name="t">`;
    const s = collectSignals(document, "https://tarif-ornek.com/");
    expect(s.has_text_input).toBe(true);
    expect(s.brand_hits).toEqual([]);
    expect(s.scam_phrases).toEqual([]);
  });
});
