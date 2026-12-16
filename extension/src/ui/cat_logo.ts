// VigilLocal "Tatlı Muhafız Kedi" logo amblemi (eklenti popup, uyarı şeridi ve engel sayfası için).
// Yalnızca sabit SVG üretir; kullanıcı/URL verisi asla buraya girmez.

export type CatMode = "safe" | "warn" | "threat" | "down";

const THEMES: Record<
  CatMode,
  {
    body: string;
    shade: string;
    hi: string;
    ear: string;
    inner: string;
    collar: string;
    tag: string;
    tagStroke: string;
    line: string;
    badge: string;
    badgeRing: string;
  }
> = {
  safe: {
    body: "#3B82F6",
    shade: "#2563EB",
    hi: "#60A5FA",
    ear: "#1D4ED8",
    inner: "#F9A8D4",
    collar: "#10B981",
    tag: "#34D399",
    tagStroke: "#064E3B",
    line: "#07130E",
    badge: "#0D1F17",
    badgeRing: "#34D399",
  },
  warn: {
    body: "#F59E0B",
    shade: "#D97706",
    hi: "#FBBF24",
    ear: "#B45309",
    inner: "#FDE68A",
    collar: "#D97706",
    tag: "#FDE047",
    tagStroke: "#78350F",
    line: "#451A03",
    badge: "#1F1606",
    badgeRing: "#F59E0B",
  },
  threat: {
    body: "#EF4444",
    shade: "#DC2626",
    hi: "#F87171",
    ear: "#991B1B",
    inner: "#FECACA",
    collar: "#B91C1C",
    tag: "#FBBF24",
    tagStroke: "#450A0A",
    line: "#450A0A",
    badge: "#21090C",
    badgeRing: "#EF4444",
  },
  down: {
    body: "#64748B",
    shade: "#475569",
    hi: "#94A3B8",
    ear: "#334155",
    inner: "#CBD5E1",
    collar: "#475569",
    tag: "#94A3B8",
    tagStroke: "#1E293B",
    line: "#0F172A",
    badge: "#161B1D",
    badgeRing: "#6B7280",
  },
};

export function catLogoSvg(mode: CatMode, size: number, framed = false): string {
  const t = THEMES[mode] ?? THEMES.safe;
  const uid = `vle_${mode}_${size}_${framed ? "f" : "p"}`;

  const eyes =
    mode === "threat"
      ? `<circle cx="43" cy="61" r="10.5" fill="#FEF2F2"/>
         <circle cx="77" cy="61" r="10.5" fill="#FEF2F2"/>
         <circle cx="43.5" cy="62" r="5" fill="${t.line}"/>
         <circle cx="76.5" cy="62" r="5" fill="${t.line}"/>
         <circle cx="45.5" cy="59.5" r="1.9" fill="#FFFFFF"/>
         <circle cx="78.5" cy="59.5" r="1.9" fill="#FFFFFF"/>
         <path d="M29 47 L53 54 M91 47 L67 54" stroke="${t.line}" stroke-width="4.6" stroke-linecap="round"/>`
      : mode === "warn"
        ? `<circle cx="43" cy="61" r="10" fill="#FFFBEB"/>
           <circle cx="77" cy="61" r="10" fill="#FFFBEB"/>
           <circle cx="43.5" cy="61.5" r="5.5" fill="${t.line}"/>
           <circle cx="76.5" cy="61.5" r="5.5" fill="${t.line}"/>
           <circle cx="46" cy="58.5" r="2.1" fill="#FFFFFF"/>
           <circle cx="79" cy="58.5" r="2.1" fill="#FFFFFF"/>
           <path d="M31 50 Q43 46 53 51 M89 50 Q77 46 67 51" fill="none" stroke="${t.line}" stroke-width="3.4" stroke-linecap="round"/>`
        : mode === "down"
          ? `<path d="M34 61 Q43 67 52 61 M68 61 Q77 67 86 61" fill="none" stroke="${t.line}" stroke-width="4" stroke-linecap="round"/>`
          : `<circle cx="43" cy="60" r="10.5" fill="#F8FAFC"/>
             <circle cx="77" cy="60" r="10.5" fill="#F8FAFC"/>
             <circle cx="44" cy="60.5" r="6.6" fill="${t.line}"/>
             <circle cx="76" cy="60.5" r="6.6" fill="${t.line}"/>
             <circle cx="46.8" cy="57.2" r="2.5" fill="#FFFFFF"/>
             <circle cx="78.8" cy="57.2" r="2.5" fill="#FFFFFF"/>
             <circle cx="41.5" cy="63" r="1.2" fill="#FFFFFF" opacity="0.7"/>
             <circle cx="73.5" cy="63" r="1.2" fill="#FFFFFF" opacity="0.7"/>`;

  const mouth =
    mode === "threat"
      ? `<path d="M51 82 Q60 75 69 82" fill="none" stroke="${t.line}" stroke-width="3.2" stroke-linecap="round"/>`
      : mode === "warn"
        ? `<path d="M52 79 Q60 80 68 79" fill="none" stroke="${t.line}" stroke-width="3.2" stroke-linecap="round"/>`
        : `<path d="M60 74 Q54.5 81 49 77 M60 74 Q65.5 81 71 77" fill="none" stroke="${t.line}" stroke-width="3.2" stroke-linecap="round"/>`;

  const tagMark =
    mode === "threat" || mode === "warn"
      ? `<path d="M60 99.5 L60 106.5" stroke="${t.tagStroke}" stroke-width="2.6" stroke-linecap="round"/>
         <circle cx="60" cy="110.5" r="1.6" fill="${t.tagStroke}"/>`
      : mode === "down"
        ? `<path d="M55.5 105 H64.5" stroke="${t.tagStroke}" stroke-width="2.6" stroke-linecap="round"/>`
        : `<path d="M55.5 105 L58.8 108.5 L65 101.8" fill="none" stroke="${t.tagStroke}" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round"/>`;

  const frame = framed
    ? `<rect x="3" y="3" width="114" height="114" rx="28" fill="${t.badge}" stroke="${t.badgeRing}" stroke-width="2.6" stroke-opacity="0.55"/>`
    : "";

  return `<svg viewBox="0 0 120 120" width="${size}" height="${size}" aria-hidden="true">
    <defs>
      <linearGradient id="${uid}_grad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="${t.hi}"/>
        <stop offset="55%" stop-color="${t.body}"/>
        <stop offset="100%" stop-color="${t.shade}"/>
      </linearGradient>
    </defs>
    ${frame}
    <path d="M21 54 C19 36 22 20 27 14 C30 10 35 12 42 19 L54 31 Z" fill="${t.ear}"/>
    <path d="M99 54 C101 36 98 20 93 14 C90 10 85 12 78 19 L66 31 Z" fill="${t.ear}"/>
    <path d="M28 45 C28 34 30 24 33 20 L46 32 Z" fill="${t.inner}"/>
    <path d="M92 45 C92 34 90 24 87 20 L74 32 Z" fill="${t.inner}"/>
    <ellipse cx="60" cy="61" rx="43" ry="36" fill="url(#${uid}_grad)"/>
    <path d="M51 28 L55 38 M60 26 L60 40 M69 28 L65 38" stroke="${t.ear}" stroke-width="3.8" stroke-linecap="round"/>
    ${eyes}
    <path d="M55.5 69.5 Q60 68 64.5 69.5 L60 75 Z" fill="${t.inner}"/>
    ${mouth}
    <path d="M16 68 L30 70 M17 76 L30 75 M104 68 L90 70 M103 76 L90 75" stroke="#FFFFFF" stroke-width="2.2" stroke-linecap="round" opacity="0.45"/>
    <path d="M33 90 Q60 99 87 90" fill="none" stroke="${t.collar}" stroke-width="7.5" stroke-linecap="round"/>
    <path d="M60 93.5 L71.5 97.5 V105 C71.5 111.2 66.2 115 60 117.2 C53.8 115 48.5 111.2 48.5 105 V97.5 Z" fill="${t.tag}" stroke="${t.badge}" stroke-width="1.8" stroke-linejoin="round"/>
    ${tagMark}
  </svg>`;
}
