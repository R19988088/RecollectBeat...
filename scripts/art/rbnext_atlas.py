#!/usr/bin/env python3
"""Overlay ReflecBeatNext official gameplay textures onto the built-in skin atlas.

Run after `pack.py` (it reads the packed `assets/skin/atlas.png` + `atlas.json` and writes
both back in place). Replaces the sprites that have a pixel-exact official counterpart in the
ReflecBeatNext APK (`skin-source/rbnext/official_skin/`) and appends the official stage
backdrop as sprite `bg_classic` (role `bg_playfield`, drawn by `rbrender`'s background pass).

    python scripts/art/rbnext_atlas.py
"""
import json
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

# Object sprites cut from `gm_parts1.png` (official Ro buttons, 191/192 px) and resampled
# into the existing 72x72 note slots.
#   pink Ro    = (397,185)   blue Ro  = (593,185)   gold Ro = (4,184)
#   pink tri   = (5,1505)    blue tri = (593,1505)  (top / long-head variants)
PARTS1 = "gm_parts1.png"
PART_CROPS = {
    "tap_local": (397, 185, 191, 191),
    "tap_opponent": (593, 185, 191, 191),
    "top_local": (5, 1505, 191, 191),
    "top_opponent": (593, 1505, 191, 191),
    "gold_local": (4, 184, 192, 192),
    "gold_opponent": (4, 184, 192, 192),
    "long_head_local": (397, 185, 191, 191),
    "long_head_opponent": (593, 185, 191, 191),
    "long_head_top_local": (5, 1505, 191, 191),
    "long_head_top_opponent": (593, 1505, 191, 191),
}

# Stage backdrop (720x1024) appended below the packed sprites; rendered full-screen.
BACKDROP_SPRITE = "bg_classic"
BACKDROP_FILE = "gm_bg_classic_default.png"
BACKDROP_ROLE = "bg_playfield"
BACKDROP_Y = 4096


def main():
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

    parts1 = Image.open(OFFICIAL / PARTS1).convert("RGBA")
    for name, (sx, sy, sw, sh) in PART_CROPS.items():
        sprite = manifest["sprites"][name]
        x, y, w, h = sprite["x"], sprite["y"], sprite["w"], sprite["h"]
        cell = parts1.crop((sx, sy, sx + sw, sy + sh)).resize((w, h), Image.LANCZOS)
        atlas.paste(cell, (x, y))
        print(f"{name:22} <- {PARTS1}[{sx},{sy} {sw}x{sh}] -> {w}x{h} @ {x},{y}")

    backdrop = Image.open(OFFICIAL / BACKDROP_FILE).convert("RGBA")
    if BACKDROP_SPRITE not in manifest["sprites"]:
        canvas = Image.new("RGBA", (manifest["atlas"]["width"], BACKDROP_Y + backdrop.height))
        canvas.paste(atlas, (0, 0))
        atlas = canvas
        manifest["atlas"]["height"] = atlas.height
        manifest["sprites"][BACKDROP_SPRITE] = {
            "x": 0,
            "y": BACKDROP_Y,
            "w": backdrop.width,
            "h": backdrop.height,
        }
    entry = manifest["sprites"][BACKDROP_SPRITE]
    atlas.paste(backdrop, (entry["x"], entry["y"]))
    manifest.setdefault("roles", {})[BACKDROP_ROLE] = BACKDROP_SPRITE
    print(f"{BACKDROP_ROLE:22} <- {BACKDROP_FILE} ({entry['w']}x{entry['h']}) @ {entry['x']},{entry['y']}")

    atlas.save(ATLAS_PNG, optimize=True)
    ATLAS_JSON.write_text(
        json.dumps(manifest, ensure_ascii=False, separators=(",", ":")), encoding="utf-8"
    )
    print("wrote", ATLAS_PNG, atlas.size)


if __name__ == "__main__":
    main()