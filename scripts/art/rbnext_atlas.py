#!/usr/bin/env python3
"""Overlay ReflecBeatNext official gameplay textures onto the built-in skin atlas.

Run after `pack.py` (it reads the packed `assets/skin/atlas.png` + `atlas.json` and writes
both back in place). Only sprites that have a pixel-exact official counterpart in the
ReflecBeatNext APK (`skin-source/rbnext/official_skin/`) are replaced; the rest of the
hand-drawn atlas is left untouched.

    python scripts/art/rbnext_atlas.py
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
ATLAS_PNG = ROOT / "assets" / "skin" / "atlas.png"
ATLAS_JSON = ROOT / "assets" / "skin" / "atlas.json"
OFFICIAL = ROOT / "skin-source" / "rbnext" / "official_skin"

# atlas sprite name -> official file (same role in rbrender/src/renderer/skin.rs)
OVERRIDES = {
    "wide_big_local": "obj_bigbang_big_red.png",
    "wide_big_opponent": "obj_bigbang_big_blue.png",
    "wide_small_local": "obj_bigbang_small_red.png",
    "wide_small_opponent": "obj_bigbang_small_blue.png",
    "swich_on": "swich_on.png",
    "swich_off_00": "swich_off_00.png",
    "swich_long_body_on": "swich_long_body_on.png",
    "swich_long_body_off": "swich_long_body_off.png",
}


def main():
    import json

    manifest = json.loads(ATLAS_JSON.read_text(encoding="utf-8"))
    atlas = Image.open(ATLAS_PNG).convert("RGBA")
    for name, filename in OVERRIDES.items():
        sprite = manifest["sprites"][name]
        x, y, w, h = sprite["x"], sprite["y"], sprite["w"], sprite["h"]
        src = Image.open(OFFICIAL / filename).convert("RGBA")
        cell = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        if src.size != (w, h):
            # swich_long_body_* is 48x312 officially; keep the 92 px slot and centre it.
            if src.width > w or src.height > h:
                src = src.resize((w, h), Image.LANCZOS)
            cell.alpha_composite(src, ((w - src.width) // 2, (h - src.height) // 2))
        else:
            cell = src
        atlas.paste(cell, (x, y))
        print(f"{name:22} <- {filename} ({cell.width}x{cell.height}) @ {x},{y}")
    atlas.save(ATLAS_PNG, optimize=True)
    print("wrote", ATLAS_PNG)


if __name__ == "__main__":
    main()