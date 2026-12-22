#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Restore Git-LFS pointer files under assets/sfx from a release APK.

The GitHub source archive ships assets/sfx/** as 130-byte LFS pointers while the
release APK carries the real audio.  This helper extracts each pointer's
`oid sha256` entry from the APK, verifies the hash and overwrites the pointer.

Usage: python player/scripts/restore-sfx-from-apk.py <release.apk>
"""
from __future__ import annotations

import hashlib
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    apk = Path(sys.argv[1])
    sfx_root = ROOT / "assets/sfx"
    restored = skipped = 0
    with zipfile.ZipFile(apk) as z:
        names = set(z.namelist())
        for p in sorted(sfx_root.rglob("*")):
            if not p.is_file() or p.stat().st_size >= 512:
                continue
            text = p.read_text(encoding="utf-8", errors="replace")
            if not text.startswith("version https://git-lfs.github.com/spec/v1"):
                continue
            oid = size = None
            for line in text.splitlines():
                if line.startswith("oid sha256:"):
                    oid = line.split(":", 1)[1].strip()
                elif line.startswith("size "):
                    size = int(line.split()[1])
            rel = p.relative_to(ROOT).as_posix()
            if rel not in names:
                print(f"missing in APK: {rel}")
                continue
            data = z.read(rel)
            got = hashlib.sha256(data).hexdigest()
            if oid and got != oid:
                print(f"sha mismatch: {rel}")
                continue
            if size is not None and len(data) != size:
                print(f"size mismatch: {rel}")
                continue
            p.write_bytes(data)
            restored += 1
        skipped += 1
    print(f"restored {restored} LFS pointer files from {apk.name} ({skipped} archive)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())