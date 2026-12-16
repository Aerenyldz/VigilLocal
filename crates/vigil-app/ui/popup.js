// Köşedeki maskotlu uyarı: 8 saniye sonra kendiliğinden kapanır; üzerine gelince bekler.
import { catSvg } from "./cat.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const AUTO_HIDE_MS = 8000;
const TEXT = {
  url: ["Tehdit algılandı!", "Sahte sayfa engellendi"],
  dom: ["Sahte form algılandı!", "Bilgilerini girme"],
  clipboard: ["Kopyaladığın link sahte!", "Açma, kimseyle paylaşma"],
  clipper: ["Pano korsanı yakalandı!", "Yapıştırmadan önce kontrol et"],
  file: ["Tehlikeli dosya indirildi!", "Açma, sil"],
  dns: ["Sahte siteye bağlantı engellendi", "Bir program bağlanmak istedi"],
};
let timer;

function schedule() {
  clearTimeout(timer);
  timer = setTimeout(() => invoke("hide_popup"), AUTO_HIDE_MS);
}

function render(ev) {
  if (!ev) return;
  const [a, b] = TEXT[ev.kind] ?? TEXT.url;
  document.getElementById("line1").textContent = a;
  document.getElementById("line2").textContent = b;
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
