import type { FieldKind } from "../lib/types";

export interface ShieldContext {
  trusted: boolean;
  passed: boolean;
  /** Sayfa bir marka gibi görünüyor (güvenilmeyen çerçevede marka eşleşmesi var). */
  brandMismatch: boolean;
  urlScore: number;
}

/** Ahmet'in onayladığı kural (spec §7.3): kart/CVV/SKT/TCKN/SMS her zaman; şifre yalnızca marka veya şüpheli adres varsa. */
export function shouldShield(kind: FieldKind, ctx: ShieldContext): boolean {
  if (ctx.trusted || ctx.passed) return false;
  if (kind === "PASSWORD") return ctx.brandMismatch || ctx.urlScore >= 0.31;
  return true;
}
