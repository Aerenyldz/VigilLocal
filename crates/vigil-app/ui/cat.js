// "Tatlı Muhafız Kedi" (Gemini Konsept 02): güvende mavi, tehditte kırmızı ve endişeli, motor kapalıyken gri ve uykulu.
// Yalnızca sabit SVG üretir; kullanıcı/URL verisi asla buraya girmez.
const CAT_THEMES = {
  safe: { body: "#3B82F6", ear: "#2563EB", inner: "#F9A8D4", collar: "#34D399", tag: "#10B981", line: "#0B1A14" },
  threat: { body: "#EF4444", ear: "#B91C1C", inner: "#FECACA", collar: "#B91C1C", tag: "#FDE047", line: "#450A0A" },
  down: { body: "#6B7280", ear: "#4B5563", inner: "#D1D5DB", collar: "#9CA3AF", tag: "#D1D5DB", line: "#1F2937" },
};

export function catSvg(mode, size) {
  const t = CAT_THEMES[mode] || CAT_THEMES.safe;
  const eyes =
    mode === "threat"
      ? `<path d="M31 45 L52 52 M89 45 L68 52" stroke="${t.line}" stroke-width="5" stroke-linecap="round"/>
         <circle cx="44" cy="62" r="10" fill="#FEF2F2"/><circle cx="76" cy="62" r="10" fill="#FEF2F2"/>
         <circle cx="44" cy="63" r="4" fill="${t.line}"/><circle cx="76" cy="63" r="4" fill="${t.line}"/>`
      : mode === "down"
        ? `<path d="M35 62 Q44 67 53 62 M67 62 Q76 67 85 62" fill="none" stroke="${t.line}" stroke-width="4" stroke-linecap="round"/>`
        : `<circle cx="44" cy="60" r="10" fill="#F8FAFC"/><circle cx="76" cy="60" r="10" fill="#F8FAFC"/>
           <circle cx="45" cy="61" r="7" fill="${t.line}"/><circle cx="77" cy="61" r="7" fill="${t.line}"/>
           <circle cx="48" cy="57" r="2.6" fill="#FFFFFF"/><circle cx="80" cy="57" r="2.6" fill="#FFFFFF"/>`;
  const mouth =
    mode === "threat"
      ? `<path d="M52 85 Q60 79 68 85" fill="none" stroke="${t.line}" stroke-width="3" stroke-linecap="round"/>`
      : `<path d="M60 76 Q55 82 50 78 M60 76 Q65 82 70 78" fill="none" stroke="${t.line}" stroke-width="3" stroke-linecap="round"/>`;
  const tagMark =
    mode === "threat"
      ? `<path d="M60 101 L60 108" stroke="${t.line}" stroke-width="2.6" stroke-linecap="round"/><circle cx="60" cy="112" r="1.6" fill="${t.line}"/>`
      : `<path d="M56 106 L59 109 L64 103" fill="none" stroke="#F8FAFC" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>`;
  return `<svg viewBox="0 0 120 120" width="${size}" height="${size}" aria-hidden="true">
    <path d="M20 54 L24 13 Q26 8 31 11 L55 30 Z" fill="${t.ear}"/>
    <path d="M100 54 L96 13 Q94 8 89 11 L65 30 Z" fill="${t.ear}"/>
    <path d="M29 45 L31 22 L45 33 Z" fill="${t.inner}"/>
    <path d="M91 45 L89 22 L75 33 Z" fill="${t.inner}"/>
    <ellipse cx="60" cy="63" rx="45" ry="38" fill="${t.body}"/>
    <path d="M52 29 L54 39 M60 27 L60 39 M68 29 L66 39" stroke="${t.ear}" stroke-width="4" stroke-linecap="round"/>
    ${eyes}
    <path d="M56 71 L64 71 L60 76 Z" fill="${t.inner}"/>
    ${mouth}
    <path d="M14 70 L34 73 M14 79 L34 78 M106 70 L86 73 M106 79 L86 78" stroke="${t.inner}" stroke-width="2" stroke-linecap="round" opacity="0.8"/>
    <rect x="34" y="92" width="52" height="9" rx="4.5" fill="${t.collar}"/>
    <path d="M60 97 L70 100.5 L70 107 C70 112.5 65.5 115.5 60 117.5 C54.5 115.5 50 112.5 50 107 L50 100.5 Z" fill="${t.tag}"/>
    ${tagMark}
  </svg>`;
}
