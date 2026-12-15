// Sarı uyarı şeridi (Shadow DOM içinde; sayfanın CSS'i bozamaz).
const CSS = `
:host { all: initial; }
.bar { position: fixed; top: 0; left: 0; right: 0; z-index: 2147483646; background: #fef3c7; color: #78350f;
  border-bottom: 3px solid #f59e0b; font: 14px/1.4 system-ui, "Segoe UI", sans-serif; padding: 10px 44px 10px 16px; }
strong { display: block; margin-bottom: 2px; }
ul { margin: 4px 0 0; padding-left: 18px; }
.note { margin-top: 4px; font-weight: 600; }
button { position: absolute; top: 8px; right: 10px; border: 0; background: transparent; font-size: 20px; cursor: pointer; color: #78350f; }
`;

export function showWarnBanner(lines: string[]): void {
  document.getElementById("vigil-warn")?.remove();
  const hostEl = document.createElement("div");
  hostEl.id = "vigil-warn";
  const root = hostEl.attachShadow({ mode: "open" });
  root.innerHTML = `<style>${CSS}</style><div class="bar" role="alert">
    <strong>VigilLocal uyarısı: bu siteye dikkat edin.</strong><ul></ul>
    <div class="note">Bu sayfada hassas bilgi gönderimi kilitlendi.</div>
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
