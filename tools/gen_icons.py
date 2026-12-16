"""VigilLocal 'Tatlı Muhafız Kedi' logo amblemi ve durum simgelerini üretir.

Bağımlılık yok (yalnızca Python standart kütüphanesi). Uzaklık alanı (SDF) ve 4x4 süper örnekleme ile
keskin, logo kıvamında vektör PNG/ICO üretir: masaüstü uygulaması + Chrome eklentisi simgeleri.
Kullanım (repo kökünden):  py -3.11 tools/gen_icons.py
"""

from __future__ import annotations

import math
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP_OUT = ROOT / "crates" / "vigil-app" / "icons"
EXT_OUT = ROOT / "extension" / "public" / "icons"

THEMES = {
    "safe": {
        "hi": (0x60, 0xA5, 0xFA),
        "body": (0x3B, 0x82, 0xF6),
        "shade": (0x25, 0x63, 0xEB),
        "ear": (0x1D, 0x4E, 0xD8),
        "inner": (0xF9, 0xA8, 0xD4),
        "collar": (0x10, 0xB9, 0x81),
        "tag": (0x34, 0xD3, 0x99),
        "tag_mark": (0x06, 0x4E, 0x3B),
        "ring": (0x34, 0xD3, 0x99),
        "bg": (0x07, 0x13, 0x0E),
        "line": (0x07, 0x13, 0x0E),
    },
    "threat": {
        "hi": (0xF8, 0x71, 0x71),
        "body": (0xEF, 0x44, 0x44),
        "shade": (0xDC, 0x26, 0x26),
        "ear": (0x99, 0x1B, 0x1B),
        "inner": (0xFE, 0xCA, 0xCA),
        "collar": (0xB9, 0x1C, 0x1C),
        "tag": (0xFB, 0xBF, 0x24),
        "tag_mark": (0x45, 0x0A, 0x0A),
        "ring": (0xEF, 0x44, 0x44),
        "bg": (0x14, 0x08, 0x09),
        "line": (0x45, 0x0A, 0x0A),
    },
    "off": {
        "hi": (0x94, 0xA3, 0xB8),
        "body": (0x64, 0x74, 0x8B),
        "shade": (0x47, 0x55, 0x69),
        "ear": (0x33, 0x41, 0x55),
        "inner": (0xCB, 0xD5, 0xE1),
        "collar": (0x47, 0x55, 0x69),
        "tag": (0x94, 0xA3, 0xB8),
        "tag_mark": (0x1E, 0x29, 0x3B),
        "ring": (0x6B, 0x72, 0x80),
        "bg": (0x0E, 0x11, 0x12),
        "line": (0x0F, 0x17, 0x2A),
    },
}
WHITE = (0xF8, 0xFA, 0xFC)


def clamp(v: float, lo: float = 0.0, hi: float = 1.0) -> float:
    return lo if v < lo else (hi if v > hi else v)


def mix_rgb(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    t = clamp(t)
    return (int(a[0] + (b[0] - a[0]) * t), int(a[1] + (b[1] - a[1]) * t), int(a[2] + (b[2] - a[2]) * t))


def sd_round_rect(x: float, y: float, cx: float, cy: float, hw: float, hh: float, r: float) -> float:
    dx = abs(x - cx) - (hw - r)
    dy = abs(y - cy) - (hh - r)
    return math.hypot(max(dx, 0.0), max(dy, 0.0)) + min(max(dx, dy), 0.0) - r


def sd_ellipse(x: float, y: float, cx: float, cy: float, rx: float, ry: float) -> float:
    nx, ny = (x - cx) / rx, (y - cy) / ry
    d = math.hypot(nx, ny)
    return (d - 1.0) * min(rx, ry)


def sd_segment(x: float, y: float, ax: float, ay: float, bx: float, by: float) -> float:
    vx, vy = bx - ax, by - ay
    wx, wy = x - ax, y - ay
    denom = vx * vx + vy * vy
    t = clamp((wx * vx + wy * vy) / denom) if denom > 1e-12 else 0.0
    return math.hypot(wx - vx * t, wy - vy * t)


def in_tri(x: float, y: float, a, b, c) -> bool:
    def s(p, q, r):
        return (p[0] - r[0]) * (q[1] - r[1]) - (q[0] - r[0]) * (p[1] - r[1])

    d1, d2, d3 = s((x, y), a, b), s((x, y), b, c), s((x, y), c, a)
    return not ((d1 < 0 or d2 < 0 or d3 < 0) and (d1 > 0 or d2 > 0 or d3 > 0))


def in_shield_tag(x: float, y: float) -> bool:
    if not (0.405 <= x <= 0.595 and 0.78 <= y <= 0.975):
        return False
    if y <= 0.875:
        top = 0.78 + 0.03 * abs(x - 0.5) / 0.095
        return y >= top
    t = (y - 0.875) / 0.10
    half_w = 0.095 * (1.0 - t * t)
    return abs(x - 0.5) <= half_w


def cat_color(x: float, y: float, t: str, detail: bool):
    """(x, y) 0..1 aralığında logo katmanları. None = saydam."""
    th = THEMES[t]

    # Kalkan kolye ucu (en üstte)
    if detail and in_shield_tag(x, y):
        if t == "threat":
            if sd_segment(x, y, 0.5, 0.835, 0.5, 0.89) <= 0.012 or sd_ellipse(x, y, 0.5, 0.922, 0.014, 0.014) <= 0:
                return th["tag_mark"]
        elif t == "off":
            if sd_segment(x, y, 0.46, 0.875, 0.54, 0.875) <= 0.012:
                return th["tag_mark"]
        else:
            if sd_segment(x, y, 0.462, 0.878, 0.492, 0.908) <= 0.012 or sd_segment(x, y, 0.492, 0.908, 0.542, 0.848) <= 0.012:
                return th["tag_mark"]
        return th["tag"]

    # Yaka bandı
    if 0.735 <= y <= 0.805 and sd_ellipse(x, y, 0.5, 0.51, 0.37, 0.34) <= 0 and abs(x - 0.5) <= 0.24:
        return th["collar"]

    # Gözler ve ifade
    if detail:
        if t == "off":
            for ex in (0.36, 0.64):
                if abs(x - ex) <= 0.08 and sd_ellipse(x, y, ex, 0.48, 0.085, 0.06) <= 0.012 and sd_ellipse(x, y, ex, 0.46, 0.085, 0.06) > -0.012 and y >= 0.495:
                    return th["line"]
        else:
            for ex, sign in ((0.36, 1), (0.64, -1)):
                if t == "threat":
                    bx0, by0 = (0.24, 0.39) if sign > 0 else (0.76, 0.39)
                    bx1, by1 = (0.44, 0.45) if sign > 0 else (0.56, 0.45)
                    if sd_segment(x, y, bx0, by0, bx1, by1) <= 0.02:
                        return th["line"]
                if sd_ellipse(x, y, ex + 0.023, 0.478, 0.021, 0.021) <= 0:
                    return WHITE
                pupil_r = 0.052 if t != "threat" else 0.038
                if sd_ellipse(x, y, ex + sign * 0.005, 0.505, pupil_r, pupil_r * 1.05) <= 0:
                    return th["line"]
                if sd_ellipse(x, y, ex, 0.50, 0.088, 0.09) <= 0:
                    return WHITE
        # Burun
        if in_tri(x, y, (0.462, 0.578), (0.538, 0.578), (0.5, 0.625)):
            return th["inner"]
        # Ağız
        if t == "threat":
            if 0.43 <= x <= 0.57 and abs(y - (0.68 - 0.03 * (1.0 - ((x - 0.5) / 0.07) ** 2))) <= 0.011:
                return th["line"]
        else:
            for mx in (0.465, 0.535):
                if abs(y - (0.662 - 0.016 * ((x - mx) / 0.035) ** 2)) <= 0.010 and abs(x - mx) <= 0.038:
                    return th["line"]
        # Alın amblemi (3 çizgi)
        for ax0, ax1 in ((0.425, 0.455), (0.5, 0.5), (0.575, 0.545)):
            if sd_segment(x, y, ax0, 0.24, ax1, 0.325) <= 0.015:
                return th["ear"]
    else:
        for ex in (0.36, 0.64):
            if sd_ellipse(x, y, ex, 0.50, 0.105, 0.105) <= 0:
                return th["line"]

    # Kafa (üstten alta hafif ton geçişli logo dolgusu)
    if sd_ellipse(x, y, 0.5, 0.51, 0.36, 0.30) <= 0:
        grad_t = clamp((y - 0.21) / 0.60)
        return mix_rgb(th["hi"], th["shade"], grad_t * 0.85)

    # Kulak içi ve dış kulaklar
    inner = [((0.23, 0.38), (0.27, 0.175), (0.39, 0.28)), ((0.77, 0.38), (0.73, 0.175), (0.61, 0.28))]
    outer = [((0.17, 0.45), (0.225, 0.115), (0.45, 0.27)), ((0.83, 0.45), (0.775, 0.115), (0.55, 0.27))]
    if detail and any(in_tri(x, y, *tri) for tri in inner):
        return th["inner"]
    if any(in_tri(x, y, *tri) for tri in outer):
        return th["ear"]
    return None


def render(size: int, theme: str, framed: bool = False, ss: int = 4) -> list[bytes]:
    detail = size >= 32
    pad = 0.095 if framed else 0.02
    th = THEMES[theme]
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
                    if framed:
                        d_outer = sd_round_rect(x, y, 0.5, 0.5, 0.47, 0.47, 0.22)
                        if d_outer <= 0:
                            col, a = th["bg"], 255
                            if d_outer >= -0.026:
                                col = mix_rgb(th["bg"], th["ring"], 0.6)
                    cx = (x - pad) / (1.0 - 2.0 * pad)
                    cy = (y - pad) / (1.0 - 2.0 * pad)
                    if 0.0 <= cx <= 1.0 and 0.0 <= cy <= 1.0:
                        c = cat_color(cx, cy, theme, detail)
                        if c:
                            col, a = c, 255
                    if col:
                        acc[0] += col[0]
                        acc[1] += col[1]
                        acc[2] += col[2]
                        acc[3] += a
            n = ss * ss
            alpha = acc[3] // n
            cover = max(1, acc[3] // 255)
            row += bytes((acc[0] // cover, acc[1] // cover, acc[2] // cover, alpha))
        rows.append(bytes(row))
    return rows


def png_bytes(rows: list[bytes], size: int) -> bytes:
    raw = b"".join(b"\x00" + r for r in rows)

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def ico_bytes(pngs: list[tuple[int, bytes]]) -> bytes:
    header = struct.pack("<HHH", 0, 1, len(pngs))
    offset = 6 + 16 * len(pngs)
    entries, data = b"", b""
    for size, png in pngs:
        dim = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset + len(data))
        data += png
    return header + entries + data


def main() -> None:
    APP_OUT.mkdir(parents=True, exist_ok=True)
    EXT_OUT.mkdir(parents=True, exist_ok=True)

    app = [(s, png_bytes(render(s, "safe", framed=True), s)) for s in (256, 64, 48, 32, 16)]
    (APP_OUT / "icon.ico").write_bytes(ico_bytes(app))
    (APP_OUT / "icon.png").write_bytes(app[0][1])

    for theme in THEMES:
        (APP_OUT / f"tray-{theme}.png").write_bytes(png_bytes(render(32, theme, framed=False), 32))
        (APP_OUT / f"mascot-{theme}.png").write_bytes(png_bytes(render(128, theme, framed=False), 128))

    for s in (16, 32, 48, 128):
        (EXT_OUT / f"icon-{s}.png").write_bytes(png_bytes(render(s, "safe", framed=True), s))

    print("simgeler yazıldı:", APP_OUT, "ve", EXT_OUT)


if __name__ == "__main__":
    main()
