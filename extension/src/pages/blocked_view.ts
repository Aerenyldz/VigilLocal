// Engel sayfası: kayıt storage.session'dan okunur (URL sorgu dizesinde taşınmaz).
import { getBlockRecord } from "../lib/state";
import { showShieldOverlay } from "../ui/block_overlay";
import { renderReasons } from "../ui/reasons";

export interface BlockedPageDeps {
  navigate(url: string): void;
}

export async function renderBlockedPage(doc: Document, id: string, deps: BlockedPageDeps): Promise<void> {
  const rec = await getBlockRecord(id);
  if (!rec) {
    doc.body.innerHTML = `<main style="font:16px system-ui;padding:32px;background:#7f1d1d;color:#fff;min-height:100vh;margin:0">
      <h1 style="font-size:44px;margin:0 0 8px">DUR!</h1>
      <p>Bu sayfa VigilLocal tarafından tehlikeli bulunduğu için engellendi.</p>
      <button data-action="leave" style="font:inherit;padding:12px 16px;border-radius:8px;border:0">Bu sayfadan çık</button></main>`;
    doc.querySelector("[data-action=leave]")!.addEventListener("click", () => {
      void chrome.tabs.getCurrent().then((t) => {
        if (t?.id !== undefined) void chrome.tabs.update(t.id, { url: "chrome://newtab/" });
      });
    });
    return;
  }
  const lines = renderReasons(rec.reasons, rec.host);
  showShieldOverlay({
    host: rec.host,
    lines: lines.length ? lines : ["Bu site tehlikeli olarak işaretlendi."],
    onLeave: () => void chrome.tabs.update(rec.tabId, { url: "chrome://newtab/" }),
    onProceed: async (alwaysTrust) => {
      await chrome.runtime.sendMessage({ type: "GRANT_PASS", tabId: rec.tabId, domain: rec.domain, alwaysTrust });
      deps.navigate(rec.url);
    },
  });
}
