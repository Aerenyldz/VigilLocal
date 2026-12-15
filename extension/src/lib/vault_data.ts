// brand-vault verilerinin eklenti içindeki (DOM tarafı) kullanımı. Kural motoru WASM'dadır; burası yalnızca
// sayfa metninde marka adı arama ve Türkçe gerekçe metinleri içindir.
import brandsFile from "../../../brand-vault/brands.json";
import homoglyphsFile from "../../../brand-vault/homoglyphs.json";
import reasonTexts from "../../../brand-vault/reason_texts_tr.json";

export interface BrandKeyword { text: string; mode: "exact_token" | "substring"; fuzzy: boolean }
export interface Brand { id: string; name: string; official_domains: string[]; keywords: BrandKeyword[] }

export const BRANDS = brandsFile.brands as Brand[];
export const REASON_TEXTS = reasonTexts.texts as Record<string, string>;
const FOLD = homoglyphsFile.turkish_fold as Record<string, string>;

/** Türkçe ASCII katlama + küçük harf (Rust `fold` ile aynı tablo). */
export function fold(s: string): string {
  let out = "";
  for (const ch of s) out += FOLD[ch] ?? ch;
  return out.toLowerCase();
}
