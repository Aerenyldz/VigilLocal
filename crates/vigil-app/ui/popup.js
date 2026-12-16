// Köşedeki maskotlu uyarı: 8 saniye sonra kendiliğinden kapanır; üzerine gelince bekler.
import { catSvg } from "./cat.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const AUTO_HIDE_MS = 8000;
let timer;

function schedule() {
  clearTimeout(timer);
  timer = setTimeout(() => invoke("hide_popup"), AUTO_HIDE_MS);
}

function render(ev) {
  if (!ev) return;
  const copied = ev.kind === "clipboard";
  document.getElementById("line1").textContent = copied ? "Kopyaladığın link sahte!" : "Tehdit algılandı!";
  document.getElementById("line2").textContent = copied ? "Açma, kimseyle paylaşma" : "Erişim engellendi";
  document.getElementById("host").textContent = ev.host;
  const face = document.getElementById("face");
  face.innerHTML = catSvg("threat", 78);
  face.style.animation = "none";
  void face.offsetWidth; // animasyonu her uyarıda yeniden oynat
  face.style.animation = "";
  schedule();
}

document.getElementById("show").addEventListener("click", () => invoke("open_main"));
document.getElementById("close").addEventListener("click", () => invoke("hide_popup"));
document.body.addEventListener("mouseenter", () => clearTimeout(timer));
document.body.addEventListener("mouseleave", schedule);

listen("vigil://popup", (e) => render(e.payload));
invoke("get_popup").then(render);
