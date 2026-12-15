"""Tranco popüler domain listesini TEK SEFERLİK indirir ve ilk 100.000 domaini yerel dosyaya yazar.

Bu araç yalnızca kullanıcı açıkça çalıştırdığında ağa çıkar (tranco-list.eu'dan indirme).
VigilLocal çalışma anında asla ağa çıkmaz; bu liste yalnızca "bilinen popüler site" kısayoludur.

Kullanım (repo kökünden):  py -3.11 tools/fetch_tranco.py
"""

from __future__ import annotations

import io
import sys
import urllib.request
import zipfile
from pathlib import Path

TRANCO_URL = "https://tranco-list.eu/top-1m.csv.zip"
OUT = Path(__file__).resolve().parent.parent / "brand-vault" / "tranco" / "tranco_top100k.txt"


def extract_top(csv_text: str, n: int = 100_000) -> list[str]:
    """`rank,domain` satırlarından ilk n benzersiz domaini (küçük harf) döner; bozuk satırları atlar."""
    seen: set[str] = set()
    out: list[str] = []
    for line in csv_text.splitlines():
        parts = line.strip().split(",", 1)
        if len(parts) != 2:
            continue
        domain = parts[1].strip().lower()
        if not domain or domain in seen:
            continue
        seen.add(domain)
        out.append(domain)
        if len(out) >= n:
            break
    return out


def main() -> int:
    print(f"İndiriliyor: {TRANCO_URL}")
    with urllib.request.urlopen(TRANCO_URL, timeout=60) as resp:  # noqa: S310 (sabit, bilinen adres)
        data = resp.read()
    with zipfile.ZipFile(io.BytesIO(data)) as zf:
        name = next(n for n in zf.namelist() if n.endswith(".csv"))
        text = zf.read(name).decode("utf-8", errors="replace")
    domains = extract_top(text)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(domains) + "\n", encoding="utf-8")
    print(f"{len(domains)} domain yazıldı: {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
