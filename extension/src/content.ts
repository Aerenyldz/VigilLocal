// Content script girişi: her çerçevede (about:blank/srcdoc dahil) form kalkanını kurar.
import { effectiveFrameUrl, installShield, type TabState } from "./shield/shield";
import { showWarnBanner } from "./ui/warn_banner";

if (typeof chrome !== "undefined" && chrome.runtime?.id) {
  const isTop = window.top === window;
  const shield = installShield(document, {
    send: (msg) => chrome.runtime.sendMessage(msg),
    isTop,
    pageUrl: effectiveFrameUrl(location.href, self.origin),
    onWarn: (lines) => showWarnBanner(lines),
  });
  chrome.runtime.onMessage.addListener((msg: { type?: string; state?: TabState }) => {
    if (isTop && msg?.type === "TAB_STATE" && msg.state) shield.applyTabState(msg.state);
  });
}
