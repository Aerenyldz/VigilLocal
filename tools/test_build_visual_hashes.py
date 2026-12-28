import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_visual_hashes as bvh  # noqa: E402


def make_layout_a() -> Image.Image:
    img = Image.new("RGB", (320, 200), (240, 244, 248))
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, 320, 42], fill=(20, 50, 140))
    d.rectangle([80, 70, 240, 165], fill=(255, 255, 255), outline=(180, 190, 200), width=2)
    d.rectangle([100, 95, 220, 115], fill=(210, 215, 225))
    d.rectangle([100, 130, 220, 152], fill=(200, 35, 35))
    return img


def make_layout_b() -> Image.Image:
    img = Image.new("RGB", (320, 200), (25, 25, 35))
    d = ImageDraw.Draw(img)
    d.ellipse([20, 20, 180, 180], fill=(245, 195, 35))
    d.rectangle([200, 10, 310, 190], fill=(40, 170, 120))
    return img


class TestBuildVisualHashes(unittest.TestCase):
    def test_known_vector_matches_extension(self):
        # Deterministic 9x8 and 8x9 linear gradient: row left-to-right descending, col top-to-bottom ascending
        g_h = [(255 - x * 28, 255 - x * 28, 255 - x * 28) for y in range(8) for x in range(9)]
        g_v = [(y * 28, y * 28, y * 28) for y in range(9) for x in range(8)]
        # Every horizontal comparison L(x,y) > L(x+1,y) is 1 -> 0xffffffffffffffff
        # Every vertical comparison L(x,y) > L(x,y+1) is 0 -> 0x0000000000000000
        self.assertEqual(bvh.compute_dual_dhash_from_rgb_grids(g_h, g_v), "ffffffffffffffff0000000000000000")

    def test_blank_solid_image_returns_none(self):
        blank = Image.new("RGB", (200, 200), (255, 255, 255))
        self.assertIsNone(bvh.compute_dual_dhash(blank))

    def test_jpeg_compression_keeps_hamming_small_and_different_layout_far(self):
        a = make_layout_a()
        buf = io.BytesIO()
        a.save(buf, format="JPEG", quality=55)
        buf.seek(0)
        a_jpg = Image.open(buf)
        b = make_layout_b()

        ha = bvh.compute_dual_dhash(a)
        ha_jpg = bvh.compute_dual_dhash(a_jpg)
        hb = bvh.compute_dual_dhash(b)
        assert ha and ha_jpg and hb
        self.assertEqual(ha, bvh.compute_dual_dhash(a))
        self.assertLessEqual(bvh.hamming_distance_hex(ha, ha_jpg), 8)
        self.assertGreater(bvh.hamming_distance_hex(ha, hb), 30)

    def test_build_entries_filters_unknown_brand_and_blank(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_layout_a().save(root / "edevlet_login.png")
            make_layout_b().save(root / "unknownbrand.png")
            Image.new("RGB", (100, 100), (10, 10, 10)).save(root / "ptt_blank.png")
            entries, warnings = bvh.build_entries(root, {"edevlet", "ptt"})
            self.assertEqual(len(entries), 1)
            self.assertEqual(entries[0]["brand_id"], "edevlet")
            self.assertEqual(len(entries[0]["hash"]), 32)
            self.assertEqual(len(warnings), 2)


if __name__ == "__main__":
    unittest.main()
