#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Import the official ReflecBeat 6 (悠久のリフレシア) UI skin collected in
skin-source/official/ into the built-in skin slots of RecollectBeat.

The open-source project drew its own UI textures with the same base names and
the same *geometry contract* as the arcade original: every official 1x texture
has a 1px padding border and the repo texture is (w-2)*2 x (h-2)*2
(match_card_rank_* uses 1.0 instead of 2.0).  This script applies that rule in
reverse, so the official art drops into the existing layout unchanged.

Outputs:
  player/app/src/main/assets/ui/<name>.png   (Android built-in skin, 2x)
  viewer/www/ui/<name>.png                   (Web built-in skin, same pixels;
                                              atlas.svg/atlas.json stay)
  assets/ui-select/MANIFEST.json             (refreshed checksums)

Kept from the open-source project: atlas.png (playfield sprite atlas, semantic
roles) and difficulty_light.png (56-frame sparkle strip).

Usage:  python player/scripts/import-official-skin.py [--check]
        --check verifies the current outputs match a fresh conversion.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "skin-source/official"
OUT_PLAYER = ROOT / "player/app/src/main/assets/ui"
OUT_WEB = ROOT / "viewer/www/ui"
MANIFEST = ROOT / "assets/ui-select/MANIFEST.json"
OLD_MANIFEST_BAK = ROOT / "assets/ui-select/MANIFEST.open-source.json"

# 1x official layout constants (the 2x plate is (104-2)*2 x (22-2)*2 = 204x40).
FONT_ZH = r"C:\Windows\Fonts\msyhbd.ttc"
FONT_EN = r"C:\Windows\Fonts\georgiab.ttf"
TEXT_STYLE = {
    "00": {"font": {"zh-CN": (FONT_ZH, 24), "en": (FONT_EN, 21)}, "outline": (104, 2, 86, 255)},
    "01": {"font": {"zh-CN": (FONT_ZH, 24), "en": (FONT_EN, 21)}, "outline": (16, 98, 27, 255)},
}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def trim_scale(img: Image.Image, scale: int) -> Image.Image:
    w, h = img.size
    inner = img.crop((1, 1, w - 1, h - 1))
    if scale == 1:
        return inner
    return inner.resize((inner.width * scale, inner.height * scale), Image.LANCZOS)


def pad_center(img: Image.Image, w: int, h: int) -> Image.Image:
    canvas = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    canvas.paste(img, ((w - img.width) // 2, (h - img.height) // 2), img)
    return canvas


def fit_font(path: str, size: int, text: str, max_w: int) -> ImageFont.FreeTypeFont:
    while size > 8:
        font = ImageFont.truetype(path, size)
        box = font.getbbox(text)
        if box[2] - box[0] <= max_w:
            return font
        size -= 1
    return ImageFont.truetype(path, 8)


def draw_button_text(plate: Image.Image, text: str, lang: str, plate_id: str) -> Image.Image:
    style = TEXT_STYLE[plate_id.rsplit("_", 1)[-1]]
    font_path, size = style["font"]["zh-CN" if lang == "zh-CN" else "en"]
    img = plate.copy()
    draw = ImageDraw.Draw(img)
    max_w = img.width - 22
    font = fit_font(font_path, size, text, max_w)
    draw.text(
        (img.width // 2, img.height // 2 - 1),
        text,
        font=font,
        fill=(255, 255, 255, 255),
        anchor="mm",
        stroke_width=3,
        stroke_fill=style["outline"],
    )
    return img


def convert_entry(entry: dict, target_size: tuple[int, int]) -> Image.Image:
    mode = entry["mode"]
    src = Image.open(SRC / entry["source"]).convert("RGBA")
    if mode == "trim-scale":
        out = trim_scale(src, 2)
    elif mode == "trim-scale-1x":
        out = trim_scale(src, 1)
    elif mode == "pad-232x96-trim-scale":
        out = trim_scale(pad_center(src, 232, 96), 2)
    elif mode == "clean+text":
        plate = trim_scale(src, 2)
        out = draw_button_text(plate, entry["text"], entry["lang"], entry["plate"])
    else:
        raise ValueError(f"unknown mode {mode!r} for {entry['target']}")
    if out.size != target_size:
        raise SystemExit(
            f"size contract broken for {entry['target']}: got {out.size}, expected {target_size}"
        )
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="only verify outputs, do not write")
    args = ap.parse_args()

    index = json.loads((SRC / "index.json").read_text(encoding="utf-8"))
    entries = {e["target"]: e for e in index["entries"]}
    cur_manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    old_by_output = {f["output"]: f for f in cur_manifest["files"]}

    targets = sorted(p.name for p in OUT_PLAYER.glob("*.png"))
    missing = [t for t in targets if t not in entries]
    extra = [t for t in entries if t not in targets]
    if missing or extra:
        raise SystemExit(f"index/targets mismatch: missing={missing} extra={extra}")

    # Expected size contract comes from the previous (open-source) 2x textures,
    # recorded in the open-source manifest (backed up on first import).
    if OLD_MANIFEST_BAK.exists():
        base_manifest = json.loads(OLD_MANIFEST_BAK.read_text(encoding="utf-8"))
    elif cur_manifest.get("version") == 2:
        raise SystemExit("manifest v2 without MANIFEST.open-source.json backup; cannot derive size contract")
    else:
        base_manifest = cur_manifest
    old_sizes = {
        Path(f["output"]).name: (f["raster_width"], f["raster_height"]) for f in base_manifest["files"]
    }

    manifest_files = []
    written = 0
    unchanged = 0
    for name in targets:
        entry = entries[name]
        out_path = OUT_PLAYER / name
        if entry["mode"] == "keep-open-source":
            key = f"player/app/src/main/assets/ui/{name}"
            if key in old_by_output:
                rec = dict(old_by_output[key])
            else:
                b = out_path.read_bytes()
                size = Image.open(out_path).size
                rec = {
                    "output": key,
                    "raster_width": size[0],
                    "raster_height": size[1],
                    "sha256": sha256_bytes(b),
                    "bytes": len(b),
                }
            rec["kept_open_source"] = True
            manifest_files.append(rec)
            continue

        # target size: from old manifest (pre-import) or from the current file (post-import)
        target_size = old_sizes.get(name) or Image.open(out_path).size
        out = convert_entry(entry, target_size)
        data = None
        from io import BytesIO

        buf = BytesIO()
        out.save(buf, format="PNG", optimize=True)
        data = buf.getvalue()
        cur = out_path.read_bytes()
        if cur == data:
            unchanged += 1
        elif args.check:
            raise SystemExit(f"DRIFT: {name} differs from a fresh conversion")
        else:
            out_path.write_bytes(data)
            written += 1

        web_path = OUT_WEB / name
        if name != "atlas.png":
            if not args.check:
                web_path.write_bytes(data)
            elif not web_path.exists() or web_path.read_bytes() != data:
                raise SystemExit(f"DRIFT(web): {name}")

        rec = {
            "source_png": "skin-source/official/" + entry["source"],
            "source_origin": entry.get("source_origin"),
            "conversion": entry["mode"],
            "output": f"player/app/src/main/assets/ui/{name}",
            "raster_width": out.width,
            "raster_height": out.height,
            "sha256": sha256_bytes(data),
            "bytes": len(data),
        }
        if entry["mode"] == "clean+text":
            rec["text"] = entry["text"]
            rec["lang"] = entry["lang"]
        manifest_files.append(rec)

    if args.check:
        print(f"check ok: {len(targets)} targets, {unchanged} identical")
        return 0

    if not OLD_MANIFEST_BAK.exists():
        shutil.copyfile(MANIFEST, OLD_MANIFEST_BAK)
        cur_manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))

    manifest = {
        "version": 2,
        "purpose": "RecollectBeat built-in UI skin: official ReflecBeat 6 (Reflesia) textures converted from skin-source/official (1x -> 2x geometry contract) by player/scripts/import-official-skin.py. Open-source self-drawn original of the same slots is preserved as assets/ui-select/MANIFEST.open-source.json.",
        "source_dir": "skin-source/official",
        "output_dir": "player/app/src/main/assets/ui",
        "scale": 2.0,
        "scale_overrides": {"match_card_rank_*": 1.0},
        "kept_open_source": ["atlas.png", "difficulty_light.png"],
        "files": sorted(manifest_files, key=lambda f: f["output"]),
    }
    MANIFEST.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    # Web viewer: drop the self-drawn SVG chrome (keep the playfield atlas pair).
    removed = 0
    for svg in sorted(OUT_WEB.glob("*.svg")):
        if svg.name == "atlas.svg":
            continue
        svg.unlink()
        removed += 1

    print(f"imported: {written} written, {unchanged} unchanged, {removed} old svg removed")
    print(f"manifest: {MANIFEST} ({len(manifest_files)} files)")
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    raise SystemExit(main())