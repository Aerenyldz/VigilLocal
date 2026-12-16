// @vitest-environment jsdom
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installChromeFake } from "./chrome_fake";
import * as state from "../src/lib/state";
import { renderBlockedPage } from "../src/pages/blocked_view";
import { showWarnBanner } from "../src/ui/warn_banner";
import { renderPopup } from "../src/popup/popup_view";

let fake: ReturnType<typeof installChromeFake>;
beforeEach(() => { fake = installChromeFake(); document.body.innerHTML = ""; });
afterEach(() => { vi.useRealTimers(); });

const shield = () => document.getElementById("vigil-shield")?.shadowRoot ?? null;

test("blocked page renders Turkish reasons and gated proceed", async () => {
  const id = await state.putBlockRecord({ url: "https://hgs-borc-sorgu.xyz/odeme", host: "hgs-borc-sorgu.xyz", domain: "hgs-borc-sorgu.xyz", reasons: ["BRAND_IMPERSONATION:hgs", "SUSPICIOUS_TLD:.xyz"], score: 0.69, tabId: 4 });
  vi.useFakeTimers();
  const navigate = vi.fn();
  await renderBlockedPage(document, id, { navigate });
  const root = shield()!;
  expect(root.textContent).toContain("DUR!");
  expect(root.textContent).toContain("hgs-borc-sorgu.xyz");
  expect(root.textContent).toContain("Bu site (hgs-borc-sorgu.xyz) resmi HGS adresi değildir.");
  const proceed = root.querySelector<HTMLButtonElement>("[data-action=proceed]")!;
  const ack = root.querySelector<HTMLInputElement>("[data-action=ack]")!;
  expect(proceed.disabled).toBe(true);
  ack.checked = true;
  ack.dispatchEvent(new Event("change"));
  await vi.advanceTimersByTimeAsync(5000);
  expect(proceed.disabled).toBe(false);
  proceed.click();
  await vi.advanceTimersByTimeAsync(10);
  expect(fake.runtime.sendMessage).toHaveBeenCalledWith({ type: "GRANT_PASS", tabId: 4, domain: "hgs-borc-sorgu.xyz", alwaysTrust: false });
  expect(navigate).toHaveBeenCalledWith("https://hgs-borc-sorgu.xyz/odeme");
});

test("leave goes to a new tab page", async () => {
  const id = await state.putBlockRecord({ url: "https://x.xyz/", host: "x.xyz", domain: "x.xyz", reasons: [], score: 0.7, tabId: 4 });
  await renderBlockedPage(document, id, { navigate: vi.fn() });
  shield()!.querySelector<HTMLButtonElement>("[data-action=leave]")!.click();
  expect(fake.tabs.update).toHaveBeenCalledWith(4, { url: "chrome://newtab/" });
});

test("missing record shows only leave button", async () => {
  await renderBlockedPage(document, "yok", { navigate: vi.fn() });
  expect(document.body.textContent).toContain("DUR!");
  expect(document.querySelector("[data-action=proceed]")).toBeNull();
  expect(shield()).toBeNull();
  expect(document.querySelector("[data-action=leave]")).not.toBeNull();
});

test("warn banner is isolated in shadow DOM and closable", () => {
  showWarnBanner(["Bu site (edevlet-odeme.com) resmi e-Devlet adresi değildir."]);
  const hostEl = document.getElementById("vigil-warn")!;
  expect(document.querySelectorAll("#vigil-warn").length).toBe(1);
  expect(hostEl.shadowRoot!.textContent).toContain("resmi e-Devlet adresi değildir");
  expect(hostEl.shadowRoot!.textContent).toContain("hassas bilgi gönderimi kilitlendi");
  hostEl.shadowRoot!.querySelector<HTMLButtonElement>("[data-action=close]")!.click();
  expect(document.getElementById("vigil-warn")).toBeNull();
});

test("popup shows engine status, tab verdict and removable exceptions", async () => {
  await state.setDaemonUp(false);
  await state.setTabState(1, { url: "https://edevlet-odeme.com/", host: "edevlet-odeme.com", domain: "edevlet-odeme.com", verdict: "WARN", score: 0.62, reasons: ["BRAND_IMPERSONATION:edevlet"], source: "offline" });
  await state.addException("kucukdukkan.com");
  await renderPopup(document);
  const text = document.body.textContent ?? "";
  expect(text).toContain("Yerel Motor Kapalı");
  expect(text).toContain("resmi e-Devlet adresi değildir");
  expect(text).toContain("kucukdukkan.com");
  document.querySelector<HTMLButtonElement>("[data-remove='kucukdukkan.com']")!.click();
  await new Promise((r) => setTimeout(r, 0));
  expect(await state.listExceptions()).toEqual([]);
  expect(document.body.textContent).not.toContain("kucukdukkan.com");
  expect(document.body.dataset.mode).toBe("warn");
  expect(document.querySelectorAll("svg").length).toBeGreaterThanOrEqual(2);
});
