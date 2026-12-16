// Ana pencere: motorun durumunu dinler; güvende / tehdit / kapalı hâline göre çizer.
// Alan adları, dosya adları ve gerekçeler sahte kaynaklardan gelebilir: yalnızca textContent ile yazılır.
import { catSvg } from "./cat.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const MODE = { safe: "safe", threat: "threat", engine_down: "down" };
const KIND = {
  url: { label: "Tarayıcı", icon: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 9h18"/>' },
  dom: { label: "Sayfa formu", icon: '<rect x="4" y="5" width="16" height="14" rx="2"/><path d="M8 10h8M8 14h5"/>' },
  clipboard: { label: "Kopyalanan link", icon: '<rect x="6" y="4" width="12" height="17" rx="2"/><path d="M9 4V3h6v1"/>' },
  clipper: { label: "Pano korsanı", icon: '<path d="M4 7h12l-3-3M20 17H8l3 3"/>' },
  file: { label: "İndirilen dosya", icon: '<path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4"/>' },
  dns: { label: "Kalkan tüneli", icon: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/>' },
};

let lastMode = null;
let status = null;
let filter = "all";
const open = new Set();

const el = (tag, props = {}, ...kids) => {
  const n = Object.assign(document.createElement(tag), props);
  n.append(...kids.filter((k) => k !== null && k !== undefined));
  return n;
};
const icon = (paths, size = 18) => {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  for (const [k, v] of Object.entries({ viewBox: "0 0 24 24", width: size, height: size, fill: "none", stroke: "currentColor", "stroke-width": 2, "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" })) svg.setAttribute(k, v);
  svg.innerHTML = paths; // yalnızca sabit simge yolları
  return svg;
};
const timeOf = (ms) => new Date(ms).toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit" });
function ago(ms) {
  if (!ms) return "—";
  const m = Math.round((Date.now() - ms) / 60000);
  if (m < 1) return "az önce";
  if (m < 60) return `${m} dk önce`;
  const h = Math.round(m / 60);
  return h < 24 ? `${h} sa önce` : `${Math.round(h / 24)} gün önce`;
}
const dot = (cls) => el("span", { className: `dot ${cls}` });

// ---------- sayfa geçişi ----------
function go(page) {
  for (const b of document.querySelectorAll("nav button")) {
    if (b.dataset.page === page) b.setAttribute("aria-current", "page");
    else b.removeAttribute("aria-current");
  }
  for (const v of document.querySelectorAll("[data-view]")) v.hidden = v.dataset.view !== page;
  document.querySelector("main").scrollTop = 0;
}
document.querySelectorAll("nav button").forEach((b) => b.addEventListener("click", () => go(b.dataset.page)));
document.querySelectorAll("[data-goto]").forEach((b) => b.addEventListener("click", () => go(b.dataset.goto)));

// ---------- olay satırı ----------
function eventRow(e) {
  const key = `${e.at_ms}|${e.host}`;
  const meta = KIND[e.kind] ?? KIND.url;
  const block = e.verdict === "BLOCK";
  const summary = el(
    "summary",
    {},
    el("span", { style: "color:var(--accent)" }, icon(meta.icon)),
    el("span", { className: "event-time", textContent: timeOf(e.at_ms) }),
    el("div", { style: "min-width:0" }, el("div", { className: "event-host", textContent: e.host }), el("div", { className: "event-src", textContent: [meta.label, e.lines[0]].filter(Boolean).join(" · ") })),
    el("span", { className: `tag ${block ? "block" : "warn"}`, textContent: block ? "Engellendi" : "Uyarı" }),
  );
  const list = el("ul", {}, ...e.lines.map((l) => el("li", { textContent: l })));
  const actions = el("div", { className: "row" });
  if (e.domain) {
    const trusted = status?.shields.trusted_domains.includes(e.domain);
    const btn = el("button", { textContent: trusted ? "Güvenilir listede" : `${e.domain} sitesine güveniyorum`, disabled: trusted });
    btn.addEventListener("click", async (ev) => {
      ev.preventDefault();
      btn.disabled = true;
      try { await invoke("add_trusted", { domain: e.domain }); } catch (err) { btn.disabled = false; alert(String(err)); }
    });
    actions.append(btn);
  }
  const details = el("details", { className: "event", open: open.has(key) }, summary, el("div", { className: "detail" }, list, el("div", { className: "note", textContent: `${meta.label} · ${new Date(e.at_ms).toLocaleString("tr-TR")}` }), actions));
  details.addEventListener("toggle", () => (details.open ? open.add(key) : open.delete(key)));
  return details;
}

function fillEvents(container, events, emptyText) {
  container.replaceChildren(...(events.length ? events.map(eventRow) : [el("p", { className: "empty", textContent: emptyText })]));
}

// ---------- kalkan kartı ----------
function shieldCard(name, iconPaths, state, stateCls) {
  const b = el("button", { className: "card shield" }, icon(iconPaths, 22), el("span", { className: "shield-name", textContent: name }), el("span", { className: "shield-state" }, dot(stateCls), state));
  b.addEventListener("click", () => go("shields"));
  return b;
}

function tunnelText(t) {
  if (t.error) return ["Başlatılamadı", "bad"];
  if (!t.enabled) return ["Kapalı", "off"];
  if (t.active) return ["Açık · devrede", ""];
  return ["Açık · Windows bağlanıyor (≤1 dk)", "warn"];
}

// ---------- ana çizim ----------
function render(s) {
  status = s;
  const mode = MODE[s.mode] ?? "down";
  document.body.dataset.mode = mode;
  if (mode !== lastMode) {
    $("mascot").innerHTML = catSvg(mode, 104);
    $("brand-mark").innerHTML = catSvg(mode, 34);
    lastMode = mode;
  }
  const sh = s.shields;

  $("engine-error").hidden = !s.engine_error;
  $("engine-error").textContent = s.engine_error ?? "";

  const acts = $("threat-actions");
  if (mode === "threat" && s.active) {
    const a = s.active;
    const meta = KIND[a.kind] ?? KIND.url;
    $("pill").textContent = "Tehdit engellendi";
    $("eyebrow").textContent = `Az önce · ${timeOf(a.at_ms)} · ${meta.label}`;
    $("headline").textContent = { clipper: "Pano korsanı yakalandı!", file: "Tehlikeli dosya!", clipboard: "Kopyaladığın link sahte!" }[a.kind] ?? "Tehdit engellendi!";
    const brand = a.brand ? `${a.brand} gibi görünen ` : "";
    $("message").textContent = {
      clipboard: `Kopyaladığın link ${brand}sahte bir siteye gidiyor: ${a.host}. Açma ve kimseyle paylaşma.`,
      clipper: `Kopyaladığın ödeme numarası bir anda değiştirildi (${a.host}). Yapıştırmadan önce kontrol et ve virüs taraması yap.`,
      file: `İndirilenler klasörüne gelen "${a.host}" dosyası tehlikeli görünüyor. Açma, sil.`,
      dns: `Bir program ${brand}sahte bir siteye bağlanmak istedi: ${a.host}. Bağlantı kurdurulmadı.`,
    }[a.kind] ?? `${brand}sahte bir sayfa açılmadan durduruldu: ${a.host}. Bilgilerin güvende.`;
    $("reasons").replaceChildren(...a.lines.map((l) => el("li", { textContent: l })));
    $("reasons").hidden = !a.lines.length;
    acts.hidden = false;
  } else {
    $("reasons").hidden = true;
    acts.hidden = true;
    if (mode === "down") {
      $("pill").textContent = "Motor kapalı";
      $("eyebrow").textContent = "Dikkat";
      $("headline").textContent = "Koruma şu an kısıtlı";
      $("message").textContent = "Yerel motor çalışmıyor. Tarayıcı eklentisi temel kurallarla korumaya devam ediyor.";
    } else {
      $("pill").textContent = "Koruma açık";
      $("eyebrow").textContent = "Durum";
      $("headline").textContent = "Güvendesin";
      const on = [sh.browser_connected, sh.tunnel.active, sh.clipboard, sh.files].filter(Boolean).length + (sh.browser_connected ? 1 : 0);
      $("message").textContent = `Vigi arka planda nöbette. ${on} / 5 koruma katmanı açık.`;
    }
  }

  $("st-checked").textContent = String(s.checked_24h);
  $("st-blocked").textContent = String(s.blocked_7d);
  $("st-tunnel").textContent = String(sh.tunnel.queries);
  $("st-last").textContent = ago(s.recent.find((e) => e.verdict === "BLOCK")?.at_ms);

  const [tText, tCls] = tunnelText(sh.tunnel);
  const browser = sh.browser_connected ? ["Bağlı", ""] : ["Eklenti bağlı değil", "warn"];
  $("shield-grid").replaceChildren(
    shieldCard("Tarayıcı", KIND.url.icon, ...browser),
    shieldCard("Form kalkanı", KIND.dom.icon, ...browser),
    shieldCard("Kalkan tüneli", KIND.dns.icon, tText, tCls),
    shieldCard("Pano", KIND.clipboard.icon, sh.clipboard ? "Açık" : "Kapalı", sh.clipboard ? "" : "off"),
    shieldCard("Dosya", KIND.file.icon, sh.files ? "Açık" : "Kapalı", sh.files ? "" : "off"),
  );

  fillEvents($("recent-list"), s.recent.slice(0, 5), "Henüz tehdit yok. Vigi nöbette.");
  const shown = filter === "all" ? s.recent : s.recent.filter((e) => e.verdict === filter);
  fillEvents($("event-list"), shown, filter === "all" ? "Henüz olay yok." : "Bu filtreye uyan olay yok.");
  const blocked = s.recent.filter((e) => e.verdict === "BLOCK").length;
  $("nav-count").hidden = !blocked;
  $("nav-count").textContent = String(blocked);

  // Kalkanlar sayfası
  $("browser-state").replaceChildren(dot(browser[1]), sh.browser_connected ? `Bağlı · son kontrol ${ago(sh.browser_last_ms)}` : "Chrome eklentisi henüz bağlanmadı");
  $("browser-help").hidden = sh.browser_connected;
  $("tunnel-state").replaceChildren(dot(tCls), tText);
  $("tunnel-btn").textContent = sh.tunnel.enabled ? "Kapat" : "Aç";
  $("tunnel-kv").replaceChildren(
    el("div", {}, el("b", { textContent: String(sh.tunnel.queries) }), el("span", { textContent: "gelen soru" })),
    el("div", {}, el("b", { textContent: String(sh.tunnel.blocked) }), el("span", { textContent: "engellenen bağlantı" })),
    el("div", {}, el("b", { textContent: "127.0.0.2" }), el("span", { textContent: "tünel adresi" })),
  );
  if (sh.tunnel.error) $("tunnel-error").textContent = sh.tunnel.error;
  $("clip-state").replaceChildren(dot(sh.clipboard ? "" : "off"), sh.clipboard ? "Açık · link ve IBAN/kripto değişimi izleniyor" : "Kapalı");
  $("file-state").replaceChildren(dot(sh.files ? "" : "off"), sh.files ? `Açık · ${sh.files_dir ?? "İndirilenler"}` : "Kapalı");
  $("clipboard").checked = sh.clipboard;
  $("files").checked = sh.files;

  // Güvenilir siteler
  $("trusted-list").replaceChildren(
    ...(sh.trusted_domains.length
      ? sh.trusted_domains.map((d) => {
          const rm = el("button", { className: "danger", textContent: "Kaldır" });
          rm.addEventListener("click", () => invoke("remove_trusted", { domain: d }));
          return el("li", {}, el("span", { textContent: d }), rm);
        })
      : [el("li", { className: "note", textContent: "Henüz güvenilir site eklemedin." })]),
  );

  // Kenar çubuğu ve hakkında
  $("foot-engine").replaceChildren(dot(s.engine_up ? "" : "bad"), s.engine_up ? "Yerel motor çalışıyor" : "Yerel motor kapalı");
  $("foot-tunnel").replaceChildren(dot(tCls), `Kalkan tüneli: ${tText.split(" ·")[0].toLowerCase()}`);
  $("foot-version").textContent = `Sürüm ${s.app_version} · kural ${s.rules_version}`;
  $("about-kv").replaceChildren(
    el("div", {}, el("b", { textContent: s.app_version }), el("span", { textContent: "uygulama sürümü" })),
    el("div", {}, el("b", { textContent: s.rules_version }), el("span", { textContent: "kural sürümü" })),
    el("div", {}, el("b", { textContent: s.engine_up ? "127.0.0.1:8765" : "kapalı" }), el("span", { textContent: "yerel motor" })),
  );
}

// ---------- etkileşimler ----------
$("ack").addEventListener("click", () => invoke("acknowledge"));

document.querySelectorAll("[data-filter]").forEach((b) =>
  b.addEventListener("click", () => {
    filter = b.dataset.filter;
    document.querySelectorAll("[data-filter]").forEach((x) => x.setAttribute("aria-pressed", String(x === b)));
    if (status) render(status);
  }),
);

function toggle(id, command, errorId) {
  const input = $(id);
  input.addEventListener("change", async () => {
    $(errorId).textContent = "";
    try {
      input.checked = await invoke(command, { enabled: input.checked });
    } catch (err) {
      input.checked = !input.checked;
      $(errorId).textContent = String(err);
    }
  });
}
toggle("clipboard", "set_clipboard_guard", "tunnel-error");
toggle("files", "set_file_guard", "tunnel-error");
toggle("autostart", "set_autostart", "settings-error");
invoke("get_autostart").then((on) => { $("autostart").checked = !!on; });

$("tunnel-btn").addEventListener("click", async () => {
  const btn = $("tunnel-btn");
  const enable = !status?.shields.tunnel.enabled;
  btn.disabled = true;
  btn.textContent = "Yönetici izni bekleniyor…";
  $("tunnel-error").textContent = "";
  try {
    await invoke("set_tunnel", { enabled: enable });
  } catch (err) {
    $("tunnel-error").textContent = String(err);
  } finally {
    btn.disabled = false;
    if (status) render(status);
  }
});

$("trust-form").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  $("trust-error").textContent = "";
  try {
    await invoke("add_trusted", { domain: $("trust-input").value });
    $("trust-input").value = "";
  } catch (err) {
    $("trust-error").textContent = String(err);
  }
});

listen("vigil://status", (e) => render(e.payload));
invoke("get_status").then(render);
