// Yerel motor (127.0.0.1:8765) istemcisi. Hata veya zaman aşımında null döner; çağıran çevrimdışı çekirdeğe düşer.
import { isDaemonUp, setDaemonUp } from "./state";
import type { DomSignals, ExfilCheckRequest, Verdict } from "./types";

const BASE = "http://127.0.0.1:8765";

async function post(path: string, body: unknown, timeoutMs: number, markDownOnError = true): Promise<Verdict | null> {
  if ((await isDaemonUp()) === false) return null;
  const ac = new AbortController();
  const timer = setTimeout(() => ac.abort(), timeoutMs);
  try {
    const r = await fetch(BASE + path, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
      signal: ac.signal,
    });
    if (!r.ok) return null;
    const j = (await r.json()) as Verdict;
    return {
      verdict: j.verdict, score: j.score, reasons: j.reasons, host: j.host,
      registrable_domain: j.registrable_domain, matched_brand: j.matched_brand ?? null, source: "daemon",
    };
  } catch {
    // Kapalı veya yavaş: bir sonraki sağlık kontrolüne kadar her gezinmede beklememek için kapalı işaretle.
    // Not: TLS kontrolünde uzak site yavaş olabilir; bu yerel motorun kapalı olduğu anlamına gelmez.
    if (markDownOnError) await setDaemonUp(false);
    return null;
  } finally {
    clearTimeout(timer);
  }
}

export function checkUrl(url: string, source: "navigation" | "redirect" | "manual", timeoutMs = 300): Promise<Verdict | null> {
  return post("/v1/check/url", { url, source }, timeoutMs);
}

export function checkDom(url: string, signals: DomSignals, timeoutMs = 300): Promise<Verdict | null> {
  return post("/v1/check/dom", { url, signals }, timeoutMs);
}

export function checkExfil(req: ExfilCheckRequest, timeoutMs = 300): Promise<Verdict | null> {
  return post("/v1/check/exfil", req, timeoutMs);
}

/** Yerel servis üzerinden TLS sertifika meta verisi (notBefore/issuer). Zaman aşımı daemon'ı kapalı işaretlemez. */
export function checkTls(url: string, signals: DomSignals, timeoutMs = 1500): Promise<Verdict | null> {
  return post("/v1/check/tls", { url, signals }, timeoutMs, false);
}

/** Daemon'a ulaşılabiliyor mu? (Kapalı işaretini yok sayar; sağlık kontrolü bunu günceller.) */
export async function health(timeoutMs = 500): Promise<boolean> {
  const ac = new AbortController();
  const timer = setTimeout(() => ac.abort(), timeoutMs);
  try {
    const r = await fetch(`${BASE}/health`, { signal: ac.signal });
    return r.ok;
  } catch {
    return false;
  } finally {
    clearTimeout(timer);
  }
}
