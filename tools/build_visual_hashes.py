#!/usr/bin/env python3
"""VigilLocal yerel görsel parmak izi (dual 128-bit dHash) üreticisi.

Bit-exact algorithm ("dhash-dual-128-v1") matching extension/src/bg/visual_hash.ts.
Usage:
  py -3.11 tools/build_visual_hashes.py --input <dir> --output brand-vault/visual_hashes.json
  py -3.11 tools/build_visual_hashes.py --verify <image> --output brand-vault/visual_hashes.json
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path
from typing import Optional

try:
    from PIL import Image
except ImportError:  # pragma: no cover
    print("Hata: Pillow kurulu değil (py -3.11 -m pip install Pillow).", file=sys.stderr)
    sys.exit(2)

ALGORITHM = "dhash-dual-128-v1"
STDDEV_MIN = 8.0
IMAGE_EXTS = {".png", ".jpg", ".jpeg", ".webp"}
ROOT = Path(__file__).resolve().parent.parent
BRANDS_PATH = ROOT / "brand-vault" / "brands.json"


def _luminance(r: int, g: int, b: int) -> float:
    return 0.299 * r + 0.587 * g + 0.114 * b


def _bits_to_hex(bits: list[int]) -> str:
    out = []
    for i in range(0, len(bits), 8):
        byte = 0
        for j in range(8):
            byte = (byte << 1) | (1 if bits[i + j] else 0)
        out.append(f"{byte:02x}")
    return "".join(out)


def compute_dual_dhash_from_rgb_grids(rgb_9x8: list[tuple[int, int, int]], rgb_8x9: list[tuple[int, int, int]]) -> Optional[str]:
    if len(rgb_9x8) != 72 or len(rgb_8x9) != 72:
        raise ValueError("Grid boyutları 9x8 (72) ve 8x9 (72) olmalıdır.")

    h_lum = [_luminance(r, g, b) for (r, g, b) in rgb_9x8]
    mean = sum(h_lum) / 72.0
    var = sum((x - mean) ** 2 for x in h_lum) / 72.0
    if math.sqrt(var) < STDDEV_MIN:
        return None

    h_bits = [1 if h_lum[y * 9 + x] > h_lum[y * 9 + x + 1] else 0 for y in range(8) for x in range(8)]
    v_lum = [_luminance(r, g, b) for (r, g, b) in rgb_8x9]
    v_bits = [1 if v_lum[y * 8 + x] > v_lum[(y + 1) * 8 + x] else 0 for y in range(8) for x in range(8)]
    return _bits_to_hex(h_bits) + _bits_to_hex(v_bits)


def _pixels(img: Image.Image) -> list[tuple[int, int, int]]:
    fn = getattr(img, "get_flattened_data", None)
    return list(fn() if fn is not None else img.getdata())


def compute_dual_dhash(image: Image.Image) -> Optional[str]:
    rgb = image.convert("RGB")
    g_h = _pixels(rgb.resize((9, 8), Image.Resampling.BILINEAR))
    g_v = _pixels(rgb.resize((8, 9), Image.Resampling.BILINEAR))
    return compute_dual_dhash_from_rgb_grids(g_h, g_v)


def hamming_distance_hex(a: str, b: str) -> int:
    ba = bytes.fromhex(a)
    bb = bytes.fromhex(b)
    if len(ba) != 16 or len(bb) != 16:
        raise ValueError("Hash 32 hex karakter (128 bit) olmalıdır.")
    return sum((x ^ y).bit_count() for x, y in zip(ba, bb))


def load_known_brand_ids(brands_path: Path = BRANDS_PATH) -> set[str]:
    data = json.loads(brands_path.read_text(encoding="utf-8"))
    return {b["id"] for b in data.get("brands", [])}


def build_entries(input_dir: Path, known_brands: set[str]) -> tuple[list[dict], list[str]]:
    entries: list[dict] = []
    warnings: list[str] = []
    if not input_dir.is_dir():
        raise FileNotFoundError(f"Girdi klasörü bulunamadı: {input_dir}")

    for path in sorted(input_dir.rglob("*")):
        if not path.is_file() or path.suffix.lower() not in IMAGE_EXTS:
            continue
        rel = path.relative_to(input_dir)
        if len(rel.parts) >= 2:
            brand_id = rel.parts[0].lower()
            label = rel.stem
        else:
            stem = path.stem.lower()
            brand_id = stem.split("_", 1)[0].split("-", 1)[0]
            label = path.stem

        if brand_id not in known_brands:
            warnings.append(f"Atlandı (bilinmeyen brand_id '{brand_id}'): {rel}")
            continue

        with Image.open(path) as img:
            digest = compute_dual_dhash(img)
        if digest is None:
            warnings.append(f"Atlandı (düşük kontrast / boş görsel): {rel}")
            continue

        entries.append({"brand_id": brand_id, "label": label, "hash": digest})
    return entries, warnings


def main(argv: Optional[list[str]] = None) -> int:
    parser = argparse.ArgumentParser(description="VigilLocal offline visual dHash generator")
    parser.add_argument("--input", type=Path, help="Referans ekran görüntüleri klasörü")
    parser.add_argument("--output", type=Path, default=ROOT / "brand-vault" / "visual_hashes.json", help="Çıktı JSON dosyası")
    parser.add_argument("--verify", type=Path, help="Tek görselin hash'ini ve mevcut imzalara mesafesini yazdır")
    args = parser.parse_args(argv)

    if args.verify:
        with Image.open(args.verify) as img:
            digest = compute_dual_dhash(img)
        if digest is None:
            print("Görsel düşük kontrastlı/boş; hash üretilemedi.")
            return 1
        print(f"algorithm: {ALGORITHM}")
        print(f"hash:      {digest}")
        if args.output.is_file():
            db = json.loads(args.output.read_text(encoding="utf-8"))
            ranked = sorted(
                ((hamming_distance_hex(digest, e["hash"]), e) for e in db.get("entries", [])),
                key=lambda x: x[0],
            )
            for dist, e in ranked[:5]:
                sim = (1.0 - dist / 128.0) * 100.0
                print(f"  dist={dist:3d}/128 ({sim:5.1f}%)  {e['brand_id']} [{e['label']}]")
        return 0

    if not args.input:
        parser.error("--input veya --verify belirtilmelidir.")

    known = load_known_brand_ids()
    entries, warnings = build_entries(args.input, known)
    for w in warnings:
        print(f"UYARI: {w}", file=sys.stderr)

    payload = {"version": "1", "algorithm": ALGORITHM, "entries": entries}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Tamamlandı: {len(entries)} imza yazıldı -> {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
