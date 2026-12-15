// Eklenti durumu. Oturum verileri storage.session'da (tarayıcı kapanınca silinir); kalıcı olan yalnızca istisna domainleri.
import type { Verdict, VerdictKind } from "./types";

const PASS_TTL_MS = 30 * 60 * 1000;
const CACHE_TTL_MS = 10 * 60 * 1000;

export interface TabRecord {
  url: string;
  host: string;
  domain: string;
  verdict: VerdictKind;
  score: number;
  reasons: string[];
  source: Verdict["source"];
}

export interface BlockRecord {
  url: string;
  host: string;
  domain: string;
  reasons: string[];
  score: number;
  tabId: number;
}

const session = () => chrome.storage.session;
const local = () => chrome.storage.local;

async function getOne<T>(area: chrome.storage.StorageArea, key: string): Promise<T | undefined> {
  return ((await area.get(key)) as Record<string, T>)[key];
}

export async function isDaemonUp(): Promise<boolean | undefined> {
  return getOne<boolean>(session(), "daemonUp");
}
export async function setDaemonUp(up: boolean): Promise<void> {
  await session().set({ daemonUp: up });
}

export async function cacheGet(url: string): Promise<Verdict | null> {
  const e = await getOne<{ v: Verdict; exp: number }>(session(), `cache:${url}`);
  return e && e.exp > Date.now() ? e.v : null;
}
export async function cacheSet(url: string, v: Verdict): Promise<void> {
  await session().set({ [`cache:${url}`]: { v, exp: Date.now() + CACHE_TTL_MS } });
}

export async function grantPass(tabId: number, domain: string): Promise<void> {
  await session().set({ [`pass:${tabId}:${domain}`]: Date.now() + PASS_TTL_MS });
}
export async function hasPass(tabId: number, domain: string): Promise<boolean> {
  const exp = await getOne<number>(session(), `pass:${tabId}:${domain}`);
  return typeof exp === "number" && exp > Date.now();
}

export async function listExceptions(): Promise<string[]> {
  return (await getOne<string[]>(local(), "exceptions")) ?? [];
}
export async function isException(domain: string | null | undefined): Promise<boolean> {
  return !!domain && (await listExceptions()).includes(domain);
}
export async function addException(domain: string): Promise<void> {
  const list = await listExceptions();
  if (!list.includes(domain)) await local().set({ exceptions: [...list, domain] });
}
export async function removeException(domain: string): Promise<void> {
  await local().set({ exceptions: (await listExceptions()).filter((d) => d !== domain) });
}

export async function putBlockRecord(rec: BlockRecord): Promise<string> {
  const id = crypto.randomUUID();
  await session().set({ [`block:${id}`]: rec });
  return id;
}
export async function getBlockRecord(id: string): Promise<BlockRecord | null> {
  return (await getOne<BlockRecord>(session(), `block:${id}`)) ?? null;
}

export async function setTabState(tabId: number, rec: TabRecord): Promise<void> {
  await session().set({ [`tab:${tabId}`]: rec });
}
export async function getTabState(tabId: number): Promise<TabRecord | null> {
  return (await getOne<TabRecord>(session(), `tab:${tabId}`)) ?? null;
}

/** Kapanan sekmenin geçiş izinlerini ve durumunu siler. */
export async function clearTab(tabId: number): Promise<void> {
  const all = await session().get(null);
  const keys = Object.keys(all).filter((k) => k === `tab:${tabId}` || k.startsWith(`pass:${tabId}:`));
  if (keys.length) await session().remove(keys);
}
