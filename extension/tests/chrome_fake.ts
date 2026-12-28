// Testler için bellek içi chrome.* sahtesi (yalnızca eklentinin kullandığı yüzey).
import { vi } from "vitest";

type Listener = (...args: any[]) => any;
function event() {
  const listeners: Listener[] = [];
  return { addListener: (l: Listener) => listeners.push(l), listeners };
}
function area() {
  let data: Record<string, unknown> = {};
  return {
    get: vi.fn(async (keys?: string | string[] | null) => {
      if (keys == null) return { ...data };
      const ks = Array.isArray(keys) ? keys : [keys];
      return Object.fromEntries(ks.filter((k) => k in data).map((k) => [k, data[k]]));
    }),
    set: vi.fn(async (items: Record<string, unknown>) => { data = { ...data, ...structuredClone(items) }; }),
    remove: vi.fn(async (keys: string | string[]) => { for (const k of Array.isArray(keys) ? keys : [keys]) delete data[k]; }),
    _dump: () => data,
  };
}

export function installChromeFake() {
  const fake = {
    runtime: { id: "x".repeat(32), getURL: (p: string) => `chrome-extension://${"a".repeat(32)}/${p}`, reload: vi.fn(),
      onMessage: event(), onStartup: event(), onInstalled: event(), sendMessage: vi.fn(async (_m: unknown) => null) },
    storage: { session: area(), local: area() },
    tabs: { update: vi.fn(async (_tabId: number, _props: { url: string }) => ({})), goBack: vi.fn(async () => {}), sendMessage: vi.fn(async (_tabId: number, _m: unknown) => undefined), query: vi.fn(async (_q: unknown) => [{ id: 1, url: "https://edevlet-odeme.com/" }]), captureVisibleTab: vi.fn(async () => ""), onRemoved: event() },
    action: { setBadgeText: vi.fn(async () => {}), setBadgeBackgroundColor: vi.fn(async () => {}), setTitle: vi.fn(async () => {}) },
    webNavigation: { onBeforeNavigate: event(), onCommitted: event() },
    alarms: { create: vi.fn(), onAlarm: event() },
  };
  (globalThis as any).chrome = fake;
  return fake;
}

/** Gerçek WASM çekirdeğini Node'da yükler (tarayıcıdaki init() yerine). */
export async function loadRealCore() {
  const { readFileSync } = await import("node:fs");
  const { resolve } = await import("node:path");
  const wasm = await import("../src/wasm/vigil_wasm.js");
  wasm.initSync({ module: readFileSync(resolve(import.meta.dirname, "../src/wasm/vigil_wasm_bg.wasm")) });
}
