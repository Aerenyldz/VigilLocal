// Popup: koyu yeşil bekçi kedi temasıyla motor durumu, açık sekme kararı ve istisna listesi.
import { getTabState, isDaemonUp, listExceptions, removeException } from "../lib/state";
import { catLogoSvg, type CatMode } from "../ui/cat_logo";
import { renderReasons } from "../ui/reasons";

const LABEL = { ALLOW: "Sorun bulunmadı", WARN: "Dikkat: şüpheli site", BLOCK: "Tehlikeli site engellendi" } as const;

function el<K extends keyof HTMLElementTagNameMap>(
  doc: Document,
  tag: K,
  cls?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const e = doc.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function catModeFor(verdict: "ALLOW" | "WARN" | "BLOCK" | null, daemonUp: boolean | null | undefined): CatMode {
  if (verdict === "BLOCK") return "threat";
  if (verdict === "WARN") return "warn";
  if (daemonUp === false) return "down";
  return "safe";
}

export async function renderPopup(doc: Document): Promise<void> {
  const app = doc.getElementById("app") ?? doc.body;
  app.replaceChildren();

  const up = await isDaemonUp();
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  const ts = tab?.id !== undefined ? await getTabState(tab.id) : null;
  const mode = catModeFor(ts?.verdict ?? null, up);
  doc.body.dataset.mode = mode;

  // Üst başlık: logo amblemi + marka + yerel motor durumu
  const header = el(doc, "header", "header");
  const brand = el(doc, "div", "brand");
  const mark = el(doc, "div", "brand-mark");
  mark.innerHTML = catLogoSvg(mode, 34, true); // yalnızca sabit SVG
  const brandText = el(doc, "div");
  const brandName = el(doc, "div", "brand-name");
  brandName.append(doc.createTextNode("Vigil"), el(doc, "span", undefined, "Local"));
  brandText.append(brandName, el(doc, "div", "brand-sub", "Tarayıcı Kalkanı"));
  brand.append(mark, brandText);

  const pill = el(doc, "span", "pill");
  pill.append(
    el(doc, "span", `dot${up === false ? " off" : ""}`),
    el(doc, "span", undefined, up === false ? "Yerel Motor Kapalı — temel koruma açık" : "Yerel motor çalışıyor"),
  );
  header.append(brand, pill);
  app.appendChild(header);

  // Açık sekme kartı
  const heroCard = el(doc, "section", "card");
  const hero = el(doc, "div", "hero");
  const mascot = el(doc, "div", "mascot");
  mascot.innerHTML = catLogoSvg(mode, 50, false); // yalnızca sabit SVG
  const heroBody = el(doc, "div", "hero-body");
  if (ts) {
    heroBody.append(
      el(doc, "div", "host", ts.host),
      el(doc, "h2", undefined, `${ts.host}: ${LABEL[ts.verdict]}`),
      el(doc, "span", "verdict-tag", ts.source === "daemon" ? "Yerel motor" : "Çevrimdışı çekirdek"),
    );
  } else {
    heroBody.append(
      el(doc, "div", "host", tab?.url ? "Bu sekme" : "Tarayıcı sayfası"),
      el(doc, "h2", undefined, up === false ? "Temel koruma devrede" : "Vigi nöbette"),
      el(doc, "span", "verdict-tag", "Sayfa bekleniyor"),
    );
  }
  hero.append(mascot, heroBody);
  heroCard.appendChild(hero);

  if (ts) {
    const lines = renderReasons(ts.reasons, ts.host);
    if (lines.length) {
      const ul = el(doc, "ul", "reasons");
      for (const line of lines) ul.appendChild(el(doc, "li", undefined, line));
      heroCard.appendChild(ul);
    }
  }
  app.appendChild(heroCard);

  // Güvendiğin siteler
  const trustCard = el(doc, "section", "card");
  const exceptions = await listExceptions();
  const sHead = el(doc, "div", "section-head");
  sHead.append(el(doc, "h3", undefined, "Güvendiğin siteler"), el(doc, "span", "count", String(exceptions.length)));
  trustCard.appendChild(sHead);

  const list = el(doc, "ul", "trusted-list");
  if (!exceptions.length) {
    list.appendChild(el(doc, "li", "trusted-empty", "Henüz yok."));
  } else {
    for (const d of exceptions) {
      const li = el(doc, "li");
      li.appendChild(el(doc, "span", "domain", `${d} `));
      const btn = el(doc, "button", "rm", "Kaldır");
      btn.dataset.remove = d;
      btn.addEventListener("click", async () => {
        await removeException(d);
        await renderPopup(doc);
      });
      li.appendChild(btn);
      list.appendChild(li);
    }
  }
  trustCard.appendChild(list);
  app.appendChild(trustCard);

  app.appendChild(el(doc, "div", "foot", "Tüm analiz cihaz içinde yapılır · veri dışarı çıkmaz"));
}
