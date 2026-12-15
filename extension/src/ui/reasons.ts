import { BRANDS, REASON_TEXTS } from "../lib/vault_data";

/** Gerekçe kodlarını sade Türkçe cümlelere çevirir (en fazla 3, ALLOWLISTED hariç, tekrarsız). */
export function renderReasons(reasons: string[], host: string): string[] {
  const out: string[] = [];
  for (const r of reasons) {
    const [code, detail = ""] = r.split(/:(.*)/s);
    if (code === "ALLOWLISTED") continue;
    const tpl = REASON_TEXTS[code];
    if (!tpl) continue;
    const brand = BRANDS.find((b) => b.id === detail)?.name ?? detail;
    const line = tpl.replaceAll("{host}", host).replaceAll("{brand}", brand).replaceAll("{detail}", detail);
    if (!out.includes(line)) out.push(line);
    if (out.length >= 3) break;
  }
  return out;
}
