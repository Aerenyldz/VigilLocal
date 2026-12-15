// Tranco listesi indirildiyse ilk 10.000 domaini eklentiye gömer; yoksa boş liste yazar.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const src = resolve(here, "../../brand-vault/tranco/tranco_top100k.txt");
const out = resolve(here, "../src/generated/tranco10k.json");
const domains = existsSync(src)
  ? readFileSync(src, "utf8").split(/\r?\n/).map((l) => l.trim().toLowerCase()).filter(Boolean).slice(0, 10000)
  : [];
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, JSON.stringify(domains));
console.log(`tranco10k.json: ${domains.length} domain`);
