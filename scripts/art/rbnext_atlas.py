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

# gm_parts1.png is a 2x sheet (official 768x1024 field): every Ro button is 192 px and a
# ReflecBeat object fills one 96 px lane, so notes are cut into 96x96 slots (192/2). The
# 72x72 slots from the older skin stayed in the atlas untouched; the roles point at the
# official-size cuts below.
#
# Button layout (full-res boxes, row y=184..375):
#   (4,184)   gold ring + pink core       (200,184) gold ring + blue core
#   (396,184) black ring + pink core      (592,184) black ring + blue core
#   (789,185) green ring + pink triangle  (789,381) green ring + blue triangle
# Green objects are the TOP objects (2TOP/3TOP + top long); the pink/blue triangle buttons
# at y=1505 are slide objects.
PARTS1 = "gm_parts1.png"
NOTE_SIZE = (96, 96)
PINK_RO = (396, 184, 192, 192)
BLUE_RO = (592, 184, 192, 192)
GOLD_PINK_RO = (4, 184, 192, 192)
GOLD_BLUE_RO = (200, 184, 192, 192)
GREEN_PINK_RO = (789, 185, 190, 190)
GREEN_BLUE_RO = (789, 381, 190, 190)
PINK_TRI = (5, 1505, 191, 191)
BLUE_TRI = (593, 1505, 191, 191)
PART_CROPS = {}

# Stage backdrop (720x1024) appended below the packed sprites; rendered full-screen.
BACKDROP_SPRITE = "bg_classic"
BACKDROP_FILE = "gm_bg_classic_default.png"
BACKDROP_ROLE = "bg_playfield"
BACKDROP_Y = 4096

# Extra official sprites that keep their native size, appended below the backdrop.
# name -> (source file, (x, y, w, h), (dst_w, dst_h) or None for native)
PARTS2 = "gm_parts2.png"
EXTRA_SPRITES = {
    # Judge rings (gm_parts1): yellow / red / blue / white JUST, yellow GREAT, red GOOD.
    "judge_just_00": (PARTS1, (12, 844, 294, 321), None),
    "judge_just_01": (PARTS1, (324, 844, 294, 321), None),
    "judge_just_02": (PARTS1, (636, 844, 294, 321), None),
    "judge_just_03": (PARTS1, (12, 1177, 294, 321), None),
    "judge_great": (PARTS1, (323, 1177, 294, 319), None),
    "judge_good": (PARTS1, (635, 1178, 294, 316), None),
    "judge_miss": (PARTS2, (805, 156, 109, 37), (150, 51)),
    # Simultaneous-hit (douji) arrow rings, yellow / red / blue / white -> 154x154 (308/2).
    "eff_douji_arrow_yellow": (PARTS1, (1346, 1050, 308, 308), (154, 154)),
    "eff_douji_arrow_red": (PARTS1, (1686, 1050, 308, 308), (154, 154)),
    "eff_douji_arrow_blue": (PARTS1, (1346, 1390, 308, 308), (154, 154)),
    "eff_douji_arrow_white": (PARTS1, (1686, 1390, 308, 308), (154, 154)),
    # Official note buttons at 96x96 (2x sheet halved).
    "n_tap_local": (PARTS1, PINK_RO, NOTE_SIZE),
    "n_tap_opponent": (PARTS1, BLUE_RO, NOTE_SIZE),
    "n_gold_local": (PARTS1, GOLD_PINK_RO, NOTE_SIZE),
    "n_gold_opponent": (PARTS1, GOLD_BLUE_RO, NOTE_SIZE),
    "n_top_local": (PARTS1, GREEN_PINK_RO, NOTE_SIZE),
    "n_top_opponent": (PARTS1, GREEN_BLUE_RO, NOTE_SIZE),
    "n_slide_local": (PARTS1, PINK_TRI, NOTE_SIZE),
    "n_slide_opponent": (PARTS1, BLUE_TRI, NOTE_SIZE),
    "n_long_head_local": (PARTS1, PINK_RO, NOTE_SIZE),
    "n_long_head_opponent": (PARTS1, BLUE_RO, NOTE_SIZE),
    "n_long_head_top_local": (PARTS1, GREEN_PINK_RO, NOTE_SIZE),
    "n_long_head_top_opponent": (PARTS1, GREEN_BLUE_RO, NOTE_SIZE),
    # Official hit bursts: 1024x512 additive sheets (opaque black background, 12x6 grid of
    # 85.33 px cells). Each sheet holds three 24-frame clips: ring grow (0-23), star flash
    # (24-47) and wide flash (48-71). rbrender plays clip 0 for Hit and clip 1 for KEEP.
    "hit_burst_local": ("gm_red_classic.png", (0, 0, 1024, 512), None),
    "hit_burst_opponent": ("gm_blue_classic.png", (0, 0, 1024, 512), None),
    # Clear-state stage backdrop (720x1024) and its additive golden glow overlay.
    "bg_classic_clear": ("gm_bg_classic_clear.png", (0, 0, 720, 1024), None),
    "bg_clear_eff": ("gm_bg_clear_eff.png", (0, 0, 720, 1024), None),
}

ROLE_OVERRIDES = {
    "tap_local": "n_tap_local",
    "tap_opponent": "n_tap_opponent",
    "gold_local": "n_gold_local",
    "gold_opponent": "n_gold_opponent",
    # TOP objects (2TOP/3TOP) are the green buttons; the old pink/blue triangle buttons
    # belong to slide objects.
    "top_local": "n_top_local",
    "top_opponent": "n_top_opponent",
    "slide_local": "n_slide_local",
    "slide_opponent": "n_slide_opponent",
    "long_head_local": "n_long_head_local",
    "long_head_opponent": "n_long_head_opponent",
    "long_head_top_local": "n_long_head_top_local",
    "long_head_top_opponent": "n_long_head_top_opponent",
    "douji_ring": "eff_douji_arrow_yellow",
    "douji_ring_classic": "eff_douji_arrow_yellow",
    "douji_ring_diagonal_red": "eff_douji_arrow_red",
    "douji_ring_diagonal_blue": "eff_douji_arrow_blue",
    "hit_burst_local": "hit_burst_local",
    "hit_burst_opponent": "hit_burst_opponent",
    "bg_playfield_clear": "bg_classic_clear",
    "bg_clear_eff": "bg_clear_eff",
}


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

    # Re-cut any extra sprite whose recorded slot no longer matches its target size (the
    # old cells stay in place unused; the new ones are appended below the atlas).
    for name, (_, _, dst) in EXTRA_SPRITES.items():
        if dst is not None and name in manifest["sprites"]:
            cur = manifest["sprites"][name]
            if (cur["w"], cur["h"]) != dst:
                del manifest["sprites"][name]

    missing = [name for name in EXTRA_SPRITES if name not in manifest["sprites"]]
    if missing:
        width = manifest["atlas"]["width"]
        cursor_x, cursor_y, shelf_h = 0, manifest["atlas"]["height"], 0
        for name in missing:
            _, _, dst = EXTRA_SPRITES[name]
            src_w, src_h = dst or EXTRA_SPRITES[name][1][2:4]
            if cursor_x + src_w > width:
                cursor_x, cursor_y, shelf_h = 0, cursor_y + shelf_h, 0
            manifest["sprites"][name] = {"x": cursor_x, "y": cursor_y, "w": src_w, "h": src_h}
            cursor_x += src_w + 4
            shelf_h = max(shelf_h, src_h)
        canvas = Image.new("RGBA", (width, cursor_y + shelf_h), (0, 0, 0, 0))
        canvas.paste(atlas, (0, 0))
        atlas = canvas
        manifest["atlas"]["height"] = atlas.height

    sources = {}
    for name, (filename, (sx, sy, sw, sh), dst) in EXTRA_SPRITES.items():
        sprite = manifest["sprites"][name]
        if filename not in sources:
            sources[filename] = Image.open(OFFICIAL / filename).convert("RGBA")
        cell = sources[filename].crop((sx, sy, sx + sw, sy + sh))
        if (cell.width, cell.height) != (sprite["w"], sprite["h"]):
            cell = cell.resize((sprite["w"], sprite["h"]), Image.LANCZOS)
        atlas.alpha_composite(cell, (sprite["x"], sprite["y"]))
        print(f"{name:24} <- {filename}[{sx},{sy} {sw}x{sh}] -> {cell.width}x{cell.height} @ {sprite['x']},{sprite['y']}")

    for role, name in ROLE_OVERRIDES.items():
        manifest.setdefault("roles", {})[role] = name

    atlas.save(ATLAS_PNG, optimize=True)
    ATLAS_JSON.write_text(
        json.dumps(manifest, ensure_ascii=False, separators=(",", ":")), encoding="utf-8"
    )
    print("wrote", ATLAS_PNG, atlas.size)


if __name__ == "__main__":
    main()