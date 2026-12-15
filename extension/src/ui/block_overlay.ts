// Kırmızı tam ekran kalkan (Shadow DOM: sayfanın CSS'i bozamaz).

export interface ShieldOverlayOptions {
  host: string;
  lines: string[];
  onLeave(): void;
  onProceed(alwaysTrust: boolean): void;
}

const COUNTDOWN_S = 5;

const CSS = `
:host { all: initial; }
.wrap { position: fixed; inset: 0; z-index: 2147483647; background: #7f1d1d; color: #fff; display: flex;
  align-items: center; justify-content: center; font: 16px/1.5 system-ui, "Segoe UI", sans-serif; }
.card { max-width: 560px; padding: 32px; }
h1 { font-size: 44px; margin: 0 0 8px; letter-spacing: 1px; }
.host { font-weight: 700; word-break: break-all; }
ul { padding-left: 20px; }
.actions { display: flex; flex-direction: column; gap: 12px; margin-top: 24px; }
button { font: inherit; padding: 12px 16px; border-radius: 8px; border: 0; cursor: pointer; }
.leave { background: #fff; color: #7f1d1d; font-weight: 700; }
.proceed { background: transparent; color: #fecaca; border: 1px solid #fecaca; }
.proceed:disabled { opacity: .5; cursor: not-allowed; }
label { display: flex; gap: 8px; align-items: flex-start; font-size: 14px; }
`;

export function showShieldOverlay(opts: ShieldOverlayOptions): { close(): void } {
  document.getElementById("vigil-shield")?.remove();
  const hostEl = document.createElement("div");
  hostEl.id = "vigil-shield";
  const root = hostEl.attachShadow({ mode: "open" });
  root.innerHTML = `<style>${CSS}</style>
  <div class="wrap" role="alertdialog" aria-modal="true" aria-labelledby="t">
    <div class="card">
      <h1 id="t">DUR!</h1>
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
