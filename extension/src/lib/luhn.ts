/** Luhn sağlama algoritması. Değer yalnızca bu çağrı süresince bellekte kalır. */
export function isLuhnValid(digits: string): boolean {
  if (!/^\d+$/.test(digits)) return false;
  let sum = 0;
  let double = false;
  for (let i = digits.length - 1; i >= 0; i--) {
    let d = digits.charCodeAt(i) - 48;
    if (double) {
      d *= 2;
      if (d > 9) d -= 9;
    }
    sum += d;
    double = !double;
  }
  return sum % 10 === 0;
}

/** Boşluk/tire atıldıktan sonra 13–19 hane ve Luhn geçerli mi? */
export function looksLikeCard(value: string): boolean {
  const digits = value.replace(/[\s-]/g, "");
  return /^\d{13,19}$/.test(digits) && isLuhnValid(digits);
}
