// Service worker girişi: olayları controller'a bağlar.
import { clearTabMemory, handleCommitted, handleMessage, handleNavigation, refreshHealth } from "./bg/controller";
import { initCore } from "./lib/core";
import { clearTab } from "./lib/state";

const ready = initCore();

chrome.webNavigation.onBeforeNavigate.addListener((d) => {
  if (d.frameId === 0) void ready.then(() => handleNavigation(d.tabId, d.url, "navigation"));
});
chrome.webNavigation.onCommitted.addListener((d) => {
  if (d.frameId === 0) void ready.then(() => handleCommitted(d.tabId, d.url));
});
chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  ready.then(() => handleMessage(msg, sender)).then(sendResponse, () => sendResponse(null));
  return true;
});
chrome.tabs.onRemoved.addListener((tabId) => {
  clearTabMemory(tabId);
  void clearTab(tabId);
});

// MV3'ün izin verdiği en sık aralık: masaüstü uygulaması açılınca en geç 30 sn içinde yeniden bağlanır.
chrome.alarms.create("health", { periodInMinutes: 0.5 });
chrome.alarms.onAlarm.addListener((a) => {
  if (a.name === "health") void refreshHealth();
});
chrome.runtime.onStartup.addListener(() => void refreshHealth());
chrome.runtime.onInstalled.addListener(() => void refreshHealth());
void refreshHealth();
