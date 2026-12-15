// Content script girişi: her çerçevede form kalkanını kurar.
import { installShield } from "./shield/shield";
import { showWarnBanner } from "./ui/warn_banner";

if (typeof chrome !== "undefined" && chrome.runtime?.id) {
  installShield(document, {
    send: (msg) => chrome.runtime.sendMessage(msg),
    isTop: window.top === window,
    pageUrl: location.href,
    onWarn: (lines) => showWarnBanner(lines),
  });
}
