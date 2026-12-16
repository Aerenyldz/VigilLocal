// Kırmızı tam ekran kalkan (Shadow DOM: sayfanın CSS'i bozamaz).
import { catLogoSvg } from "./cat_logo";

export interface ShieldOverlayOptions {
  host: string;
  lines: string[];
  onLeave(): void;
  onProceed(alwaysTrust: boolean): void;
}

const COUNTDOWN_S = 5;

const CSS = `
:host { all: initial; }
.wrap {
  position: fixed; inset: 0; z-index: 2147483647;
  background: radial-gradient(circle at 50% 25%, #450a0a 0%, #140809 70%);
  color: #fef2f2; display: flex; align-items: center; justify-content: center; padding: 20px;
  font: 15px/1.5 Inter, "Segoe UI", system-ui, sans-serif;
}
.card {
  max-width: 560px; width: 100%; padding: 28px 30px; border-radius: 20px;
  background: #21090c; border: 1.5px solid rgba(239, 68, 68, 0.55);
  box-shadow: 0 24px 60px rgba(0, 0, 0, 0.65);
}
.head { display: flex; align-items: center; gap: 16px; margin-bottom: 14px; }
.logo { flex-shrink: 0; display: grid; place-items: center; }
.eyebrow { font-size: 11px; font-weight: 700; letter-spacing: 1.4px; text-transform: uppercase; color: #fca5a5; }
h1 { font-size: 36px; margin: 0; line-height: 1.05; letter-spacing: .5px; color: #fff; }
.host { font-weight: 700; word-break: break-all; color: #fca5a5; }
ul { padding-left: 20px; margin: 10px 0 0; color: #fecaca; }
li + li { margin-top: 4px; }
.actions { display: flex; flex-direction: column; gap: 11px; margin-top: 22px; }
button { font: inherit; padding: 12px 16px; border-radius: 10px; border: 0; cursor: pointer; }
.leave { background: #fff; color: #7f1d1d; font-weight: 700; }
.leave:hover { background: #fee2e2; }
.proceed { background: transparent; color: #fecaca; border: 1px solid rgba(254, 202, 202, 0.45); }
.proceed:disabled { opacity: .5; cursor: not-allowed; }
label { display: flex; gap: 8px; align-items: flex-start; font-size: 14px; color: #fecaca; }
`;

export function showShieldOverlay(opts: ShieldOverlayOptions): { close(): void } {
  document.getElementById("vigil-shield")?.remove();
  const hostEl = document.createElement("div");
  hostEl.id = "vigil-shield";
  const root = hostEl.attachShadow({ mode: "open" });
  root.innerHTML = `<style>${CSS}</style>
  <div class="wrap" role="alertdialog" aria-modal="true" aria-labelledby="t">
    <div class="card">
      <div class="head">
        <div class="logo">${catLogoSvg("threat", 64, true)}</div>
        <div>
          <div class="eyebrow">VigilLocal · Koruma Kalkanı</div>
          <h1 id="t">DUR!</h1>
        </div>
      </div>
      <p>Bu sayfaya (<span class="host"></span>) kişisel veya ödeme bilgisi girmeden önce okuyun:</p>
      <ul class="lines"></ul>
      <div class="actions">
        <button class="leave" data-action="leave">Bu sayfadan çık</button>
        <label><input type="checkbox" data-action="ack"> Riskleri okudum ve anladım.</label>
        <label><input type="checkbox" data-action="always"> Bu siteye her zaman güven</label>
        <button class="proceed" data-action="proceed" disabled></button>
      </div>
    </div>
  </div>`;
  root.querySelector(".host")!.textContent = opts.host;
  const ul = root.querySelector(".lines")!;
  for (const line of opts.lines) {
    const li = document.createElement("li");
    li.textContent = line;
    ul.appendChild(li);
  }
  const proceed = root.querySelector<HTMLButtonElement>("[data-action=proceed]")!;
  const ack = root.querySelector<HTMLInputElement>("[data-action=ack]")!;
  const always = root.querySelector<HTMLInputElement>("[data-action=always]")!;
  let remaining = COUNTDOWN_S;
  const refresh = () => {
    proceed.textContent = remaining > 0 ? `Riski anlıyorum, yine de devam et (${remaining})` : "Riski anlıyorum, yine de devam et";
    proceed.disabled = remaining > 0 || !ack.checked;
  };
  const timer = setInterval(() => {
    remaining = Math.max(0, remaining - 1);
    refresh();
    if (remaining === 0) clearInterval(timer);
  }, 1000);
  refresh();
  ack.addEventListener("change", refresh);

  const close = () => {
    clearInterval(timer);
    hostEl.remove();
  };
  root.querySelector("[data-action=leave]")!.addEventListener("click", () => {
    close();
    opts.onLeave();
  });
  proceed.addEventListener("click", () => {
    if (proceed.disabled) return;
    close();
    opts.onProceed(always.checked);
  });
  (document.body ?? document.documentElement).appendChild(hostEl);
  return { close };
}
