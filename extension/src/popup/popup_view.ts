// Popup: motor durumu, açık sekmenin kararı ve istisna listesi.
import { getTabState, isDaemonUp, listExceptions, removeException } from "../lib/state";
import { renderReasons } from "../ui/reasons";

const LABEL = { ALLOW: "Sorun bulunmadı", WARN: "Dikkat: şüpheli site", BLOCK: "Tehlikeli site engellendi" } as const;

function el<K extends keyof HTMLElementTagNameMap>(doc: Document, tag: K, text?: string): HTMLElementTagNameMap[K] {
  const e = doc.createElement(tag);
  if (text !== undefined) e.textContent = text;
  return e;
}

export async function renderPopup(doc: Document): Promise<void> {
  const app = doc.getElementById("app") ?? doc.body;
  app.replaceChildren();
  const up = await isDaemonUp();
  app.appendChild(el(doc, "p", up === false ? "Yerel Motor Kapalı — temel koruma açık" : "Yerel motor çalışıyor"));

  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  const ts = tab?.id !== undefined ? await getTabState(tab.id) : null;
  if (ts) {
    app.appendChild(el(doc, "h2", `${ts.host}: ${LABEL[ts.verdict]}`));
    const ul = el(doc, "ul");
    for (const line of renderReasons(ts.reasons, ts.host)) ul.appendChild(el(doc, "li", line));
    app.appendChild(ul);
  }

  app.appendChild(el(doc, "h3", "Güvendiğin siteler"));
  const list = el(doc, "ul");
  const exceptions = await listExceptions();
  if (!exceptions.length) list.appendChild(el(doc, "li", "Henüz yok."));
  for (const d of exceptions) {
    const li = el(doc, "li", `${d} `);
    const btn = el(doc, "button", "Kaldır");
    btn.dataset.remove = d;
    btn.addEventListener("click", async () => {
      await removeException(d);
      await renderPopup(doc);
    });
    li.appendChild(btn);
    list.appendChild(li);
  }
  app.appendChild(list);
}
