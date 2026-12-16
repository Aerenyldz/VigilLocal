// Koyu kehribar uyarı şeridi (Shadow DOM içinde; sayfanın CSS'i bozamaz).
import { catLogoSvg } from "./cat_logo";

const CSS = `
:host { all: initial; }
.bar {
  position: fixed; top: 0; left: 0; right: 0; z-index: 2147483646;
  background: #1a1204; color: #fef3c7; border-bottom: 2px solid #f59e0b;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
  font: 13.5px/1.45 Inter, "Segoe UI", system-ui, sans-serif;
  padding: 10px 44px 10px 16px;
  display: flex; align-items: flex-start; gap: 12px;
}
.logo { flex-shrink: 0; display: grid; place-items: center; }
.body { flex: 1; min-width: 0; }
strong { display: block; margin-bottom: 2px; color: #fde68a; }
ul { margin: 4px 0 0; padding-left: 18px; }
.note { margin-top: 4px; font-weight: 600; color: #fbbf24; }
button { position: absolute; top: 8px; right: 10px; border: 0; background: transparent; font-size: 20px; cursor: pointer; color: #fde68a; }
`;

export function showWarnBanner(lines: string[]): void {
  document.getElementById("vigil-warn")?.remove();
  const hostEl = document.createElement("div");
  hostEl.id = "vigil-warn";
  const root = hostEl.attachShadow({ mode: "open" });
  root.innerHTML = `<style>${CSS}</style><div class="bar" role="alert">
    <div class="logo">${catLogoSvg("warn", 34, true)}</div>
    <div class="body">
      <strong>VigilLocal uyarısı: bu siteye dikkat edin.</strong><ul></ul>
      <div class="note">Bu sayfada hassas bilgi gönderimi kilitlendi.</div>
    </div>
    <button data-action="close" aria-label="Kapat">×</button></div>`;
  const ul = root.querySelector("ul")!;
  for (const line of lines) {
    const li = document.createElement("li");
    li.textContent = line;
    ul.appendChild(li);
  }
  root.querySelector("[data-action=close]")!.addEventListener("click", () => hostEl.remove());
  (document.body ?? document.documentElement).appendChild(hostEl);
}
