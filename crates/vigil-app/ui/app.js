// Ana pencere: motor durumunu dinler ve ekranı güvende / tehdit / kapalı hâline göre çizer.
// Domain ve gerekçeler sahte sitelerden gelebilir: yalnızca textContent ile yazılır, asla innerHTML ile değil.
import { catSvg } from "./cat.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const MODE = { safe: "safe", threat: "threat", engine_down: "down" };

let lastMode = null;

function timeOf(ms) {
  return new Date(ms).toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit" });
}

function setList(ul, lines) {
  ul.replaceChildren(...lines.map((l) => Object.assign(document.createElement("li"), { textContent: l })));
  ul.hidden = lines.length === 0;
}

function render(s) {
  const mode = MODE[s.mode] ?? "down";
  document.body.dataset.mode = mode;
  if (mode !== lastMode) {
    $("mascot").innerHTML = catSvg(mode, 108);
    $("brand-mark").innerHTML = catSvg(mode, 34);
    lastMode = mode;
  }

  const banner = $("engine-error");
  banner.hidden = !s.engine_error;
  banner.textContent = s.engine_error ?? "";

  $("checked").textContent = String(s.checked_24h);
  $("blocked").textContent = String(s.blocked_7d);
  $("tile-engine").textContent = s.engine_up ? "Açık · bu bilgisayarda çalışıyor" : "Çalışmıyor";
  $("tile-browser").textContent = s.checked_24h > 0 ? "Bağlı · son 24 saatte link kontrol etti" : "Eklentiden henüz istek gelmedi";

  const threatActions = $("threat-actions");
  if (mode === "threat" && s.active) {
    $("pill").textContent = "Tehdit engellendi";
    $("eyebrow").textContent = `Az önce · ${timeOf(s.active.at_ms)}`;
    $("headline").textContent = "Tehdit engellendi!";
    const brand = s.active.brand ? `${s.active.brand} gibi görünen ` : "";
    $("message").textContent =
      s.active.kind === "clipboard"
        ? `Kopyaladığın link ${brand}sahte bir siteye gidiyor: ${s.active.host}. Açma ve kimseyle paylaşma.`
        : `${brand}sahte bir sayfa açılmadan durduruldu: ${s.active.host}. Bilgilerin güvende.`;
    setList($("reasons"), s.active.lines);
    threatActions.hidden = false;
  } else if (mode === "down") {
    $("pill").textContent = "Motor kapalı";
    $("eyebrow").textContent = "Dikkat";
    $("headline").textContent = "Koruma şu an kısıtlı";
    $("message").textContent = "Yerel motor çalışmıyor. Tarayıcı eklentisi temel kurallarla korumaya devam ediyor.";
    setList($("reasons"), []);
    threatActions.hidden = true;
  } else {
    $("pill").textContent = "Koruma açık";
    $("eyebrow").textContent = "Durum";
    $("headline").textContent = "Güvendesin";
    $("message").textContent = "Vigi arka planda nöbette. Tıkladığın linkler açılmadan önce bu bilgisayarda kontrol ediliyor.";
    setList($("reasons"), []);
    threatActions.hidden = true;
  }

  const list = $("event-list");
  if (!s.recent.length) {
    const p = Object.assign(document.createElement("p"), { className: "empty", textContent: "Henüz tehdit yok. Vigi nöbette." });
    list.replaceChildren(p);
  } else {
    list.replaceChildren(
      ...s.recent.map((e) => {
        const row = Object.assign(document.createElement("div"), { className: "event" });
        const time = Object.assign(document.createElement("span"), { className: "event-time", textContent: timeOf(e.at_ms) });
        const source = { url: "Tarayıcı", dom: "Sayfa içeriği", clipboard: "Kopyalanan link" }[e.kind] ?? "";
        const mid = document.createElement("div");
        mid.style.minWidth = "0";
        mid.append(
          Object.assign(document.createElement("div"), { className: "event-host", textContent: e.host }),
          Object.assign(document.createElement("div"), { className: "event-line", textContent: [source, e.lines[0]].filter(Boolean).join(" · ") }),
        );
        const block = e.verdict === "BLOCK";
        const tag = Object.assign(document.createElement("span"), { className: `tag ${block ? "block" : "warn"}`, textContent: block ? "Engellendi" : "Uyarı" });
        row.append(time, mid, tag);
        return row;
      }),
    );
  }
}

$("ack").addEventListener("click", () => invoke("acknowledge"));

const autostart = $("autostart");
invoke("get_autostart").then((on) => { autostart.checked = !!on; });
autostart.addEventListener("change", async () => {
  $("autostart-error").textContent = "";
  try {
    autostart.checked = await invoke("set_autostart", { enabled: autostart.checked });
  } catch (err) {
    autostart.checked = !autostart.checked;
    $("autostart-error").textContent = String(err);
  }
});

const clipboard = $("clipboard");
invoke("get_clipboard_guard").then((on) => { clipboard.checked = !!on; });
clipboard.addEventListener("change", async () => {
  try {
    clipboard.checked = await invoke("set_clipboard_guard", { enabled: clipboard.checked });
  } catch (err) {
    clipboard.checked = !clipboard.checked;
    $("autostart-error").textContent = String(err);
  }
});

listen("vigil://status", (e) => render(e.payload));
invoke("get_status").then(render);
