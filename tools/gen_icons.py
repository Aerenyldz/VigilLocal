"""VigilLocal 'Tatlı Muhafız Kedi' (Gemini Konsept 02) simgelerini üretir: uygulama ikonu ve tepsi durumları.

Bağımlılık yok (yalnızca standart kütüphane). Basit vektör şekiller 4x4 örneklemeyle yumuşatılır.
Kullanım (repo kökünden):  py -3.11 tools/gen_icons.py
"""

from __future__ import annotations

import struct
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "crates" / "vigil-app" / "icons"

THEMES = {
    "safe": {"body": (0x3B, 0x82, 0xF6), "ear": (0x25, 0x63, 0xEB), "inner": (0xF9, 0xA8, 0xD4), "collar": (0x34, 0xD3, 0x99)},
    "threat": {"body": (0xEF, 0x44, 0x44), "ear": (0xB9, 0x1C, 0x1C), "inner": (0xFE, 0xCA, 0xCA), "collar": (0xFB, 0xBF, 0x24)},
    "off": {"body": (0x6B, 0x72, 0x80), "ear": (0x4B, 0x55, 0x63), "inner": (0xD1, 0xD5, 0xDB), "collar": (0x9C, 0xA3, 0xAF)},
}
WHITE = (0xF8, 0xFA, 0xFC)
DARK = (0x0B, 0x1A, 0x14)


def in_tri(x, y, a, b, c):
    def s(p, q, r):
        return (p[0] - r[0]) * (q[1] - r[1]) - (q[0] - r[0]) * (p[1] - r[1])
    d1, d2, d3 = s((x, y), a, b), s((x, y), b, c), s((x, y), c, a)
    neg = d1 < 0 or d2 < 0 or d3 < 0
    pos = d1 > 0 or d2 > 0 or d3 > 0
    return not (neg and pos)


def in_ellipse(x, y, cx, cy, rx, ry):
    return ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1.0


def cat_color(x, y, t, detail):
    """(x, y) 0..1 aralığında; katmanlar üstten alta kontrol edilir. None = saydam."""
    th = THEMES[t]
    if detail:
        for ex in (0.36, 0.64):
            if in_ellipse(x, y, ex + 0.025, 0.505, 0.022, 0.022):
                return WHITE
            pupil_r = 0.045 if t != "threat" else 0.03
            if in_ellipse(x, y, ex, 0.53, pupil_r, pupil_r * 1.1):
                return DARK
        if in_tri(x, y, (0.465, 0.62), (0.535, 0.62), (0.5, 0.66)):
            return th["inner"]
        if in_ellipse(x, y, 0.5, 0.86, 0.075, 0.075):
            return th["collar"] if t == "safe" else (0xFD, 0xE0, 0x47)
    for ex in (0.36, 0.64):
        if in_ellipse(x, y, ex, 0.53, 0.095 if detail else 0.12, 0.1 if detail else 0.12):
            return WHITE if detail else DARK
    if 0.79 <= y <= 0.84 and in_ellipse(x, y, 0.5, 0.58, 0.40, 0.36 + 0.06):
        return th["collar"]
    if in_ellipse(x, y, 0.5, 0.58, 0.40, 0.34):
        return th["body"]
    inner = [((0.2, 0.40), (0.24, 0.17), (0.38, 0.30)), ((0.8, 0.40), (0.76, 0.17), (0.62, 0.30))]
    outer = [((0.12, 0.48), (0.2, 0.06), (0.46, 0.30)), ((0.88, 0.48), (0.8, 0.06), (0.54, 0.30))]
    if detail and any(in_tri(x, y, *tri) for tri in inner):
        return th["inner"]
    if any(in_tri(x, y, *tri) for tri in outer):
        return th["ear"]
    return None


def render(size, theme, background=None, ss=4):
    detail = size >= 32
    pad = 0.08 if background else 0.0
    rows = []
    for py in range(size):
        row = bytearray()
        for px in range(size):
            acc = [0, 0, 0, 0]
            for sy in range(ss):
                for sx in range(ss):
                    x = (px + (sx + 0.5) / ss) / size
                    y = (py + (sy + 0.5) / ss) / size
                    col, a = None, 0
                    if background:
                        r = 0.22
                        qx, qy = min(x, 1 - x), min(y, 1 - y)
                        inside = not (qx < r and qy < r) or (qx - r) ** 2 + (qy - r) ** 2 <= r * r
                        if inside:
                            col, a = background, 255
                    cx = (x - pad) / (1 - 2 * pad)
                    cy = (y - pad) / (1 - 2 * pad)
                    if 0 <= cx <= 1 and 0 <= cy <= 1:
                        c = cat_color(cx, cy, theme, detail)
                        if c:
                            col, a = c, 255
                    if col:
                        acc[0] += col[0]; acc[1] += col[1]; acc[2] += col[2]; acc[3] += a
            n = ss * ss
            alpha = acc[3] // n
            cover = max(1, acc[3] // 255)
            row += bytes((acc[0] // cover, acc[1] // cover, acc[2] // cover, alpha))
        rows.append(bytes(row))
    return rows


def png_bytes(rows, size):
    raw = b"".join(b"\x00" + r for r in rows)
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def ico_bytes(pngs):
    header = struct.pack("<HHH", 0, 1, len(pngs))
    offset = 6 + 16 * len(pngs)
    entries, data = b"", b""
    for size, png in pngs:
        dim = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset + len(data))
        data += png
    return header + entries + data


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    bg = (0x0D, 0x1F, 0x17)
    app = [(s, png_bytes(render(s, "safe", background=bg), s)) for s in (256, 64, 48, 32, 16)]
    (OUT / "icon.ico").write_bytes(ico_bytes(app))
    (OUT / "icon.png").write_bytes(app[0][1])
    for theme in THEMES:
        (OUT / f"tray-{theme}.png").write_bytes(png_bytes(render(32, theme), 32))
        (OUT / f"mascot-{theme}.png").write_bytes(png_bytes(render(128, theme), 128))
    print("simgeler yazıldı:", OUT)


if __name__ == "__main__":
    main()
