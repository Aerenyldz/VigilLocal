// Yerel motor kapalıyken kullanılan çevrimdışı çekirdek (Rust → WebAssembly). Kurallar daemon ile birebir aynı.
import init, { check_dom, check_exfil, check_url, init_tranco, is_trusted_host } from "../wasm/vigil_wasm.js";
import tranco from "../generated/tranco10k.json";
import type { DomSignals, ExfilCheckRequest, Verdict } from "./types";

let ready: Promise<void> | null = null;

export function initCore(): Promise<void> {
  ready ??= init().then(() => {
    if ((tranco as string[]).length) init_tranco(tranco as string[]);
  });
  return ready;
}

export function checkUrlOffline(url: string): Verdict | null {
  const v = check_url(url) as Omit<Verdict, "source"> | null;
  return v ? { ...v, source: "offline" } : null;
}

export function checkDomOffline(url: string, signals: DomSignals): Verdict | null {
  const v = check_dom(url, signals) as Omit<Verdict, "source"> | null;
  return v ? { ...v, source: "offline" } : null;
}

export function checkExfilOffline(req: ExfilCheckRequest): Verdict | null {
  const v = check_exfil(req) as Omit<Verdict, "source"> | null;
  return v ? { ...v, source: "offline" } : null;
}

export function isTrustedHost(url: string): boolean {
  return is_trusted_host(url);
}
