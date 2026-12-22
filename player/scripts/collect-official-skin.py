#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Collect the official ReflecBeat 6 (悠久のリフレシア) UI texture set into
skin-source/official/.

Inputs (outside this repository):
  --yu-assets   RB_悠久/assets (already-extracted official 6th-gen textures,
                e.g. E:\\000 app\\RB_悠久\\assets)
  --matching-tex  tex/ dir of matching.ifs (match_card_rank_*)
  --select-close-tex  tex/ dir of characard_select.ifs (select_close_bt.png)

Output (inside this repository):
  skin-source/official/ui/<name>.png      official 1x textures, same base names
                                          as player/app/src/main/assets/ui
  skin-source/official/extras/*.png       auxiliary sources (backgrounds, button
                                          plates, title art, NEW RECORD word)
  skin-source/official/index.json         target <-> source mapping

The conversion to RecollectBeat's 2x (+1px trimmed border) contract is done by
player/scripts/import-official-skin.py.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import sys
from collections import defaultdict
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
TARGET_UI = ROOT / "player/app/src/main/assets/ui"
OUT = ROOT / "skin-source/official"

# Folder priority when the same file exists in several archives.
DIR_PRIORITY = [
    "game/gmvs",
    "game/gmvs_ja",
    "music",
    "result",
    "game/characard",
    "game/grade_icon",
    "game/stamp_icon",
    "game/p_wear",
    "opening",
    "title",
    "gmdemo",
    "gameover",
    "card",
    "cmn",
    "bg",
]

# Targets that are handled by dedicated rules (not copied 1:1 by name).
BUTTONS = {
    "main_change_bt_00.png": "extras/main_change_bt_00_clean.png",
    "main_change_bt_00_en.png": "extras/main_change_bt_00_clean.png",
    "main_change_bt_00_ja.png": "extras/main_change_bt_00_jp.png",
    "main_change_bt_01.png": "extras/main_change_bt_01_clean.png",
    "main_change_bt_01_en.png": "extras/main_change_bt_01_clean.png",
    "main_change_bt_01_ja.png": "extras/main_change_bt_01_jp.png",
}

# name in repo ui/ -> path relative to RB_悠久/assets
EXTRAS = {
    "bg_select.png": ("bg/bg_00.png", "extras/bg_select.png"),
    "record_word.png": ("result/sc_newrecord_00.png", "extras/record_word.png"),
    "result_title_clear.png": ("result/clear_font_all.png", "extras/result_title_clear.png"),
    "result_title_failed.png": ("result/failed_font_all.png", "extras/result_title_failed.png"),
}

# Official sources that only exist in other archives' tex dumps.
MATCHING_FILES = [f"match_card_rank_{i:02d}.png" for i in range(7)] + ["match_card_rank_base.png"]

# Kept from the open-source project (not official textures).
KEEP_OPEN_SOURCE = {"atlas.png", "difficulty_light.png"}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build_yu_index(yu: Path) -> dict[str, list[str]]:
    idx: dict[str, list[str]] = defaultdict(list)
    for p in yu.rglob("*.png"):
        idx[p.name].append(p.relative_to(yu).as_posix())
    return idx


def pick_candidate(rels: list[str]) -> str:
    def rank(rel: str) -> tuple[int, str]:
        best = len(DIR_PRIORITY)
        for i, d in enumerate(DIR_PRIORITY):
            if rel.startswith(d + "/"):
                best = i
                break
        return (best, rel)

    return sorted(rels, key=rank)[0]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--yu-assets", default=r"E:\000 app\RB_悠久\assets")
    ap.add_argument(
        "--matching-tex",
        default=r"E:\000 app\RB_悠久\_extract_test\_more\matching\matching_ifs\tex",
    )
    ap.add_argument(
        "--select-close-tex",
        default=r"E:\000 app\RB_悠久\_extract_test\_preplay\characard_select\characard_select_ifs\tex",
    )
    args = ap.parse_args()

    yu = Path(args.yu_assets)
    matching = Path(args.matching_tex)
    select_close = Path(args.select_close_tex)
    if not yu.is_dir():
        print(f"missing --yu-assets {yu}", file=sys.stderr)
        return 2

    idx = build_yu_index(yu)
    (OUT / "ui").mkdir(parents=True, exist_ok=True)
    (OUT / "extras").mkdir(parents=True, exist_ok=True)

    targets = sorted(p.name for p in TARGET_UI.glob("*.png"))
    entries: list[dict] = []
    stats = defaultdict(int)

    for name in targets:
        if name in KEEP_OPEN_SOURCE:
            entries.append({"target": name, "mode": "keep-open-source"})
            stats["keep"] += 1
            continue

        # 1) dedicated extras (bg / result titles / NEW RECORD)
        if name in EXTRAS:
            src_rel, dst_rel = EXTRAS[name]
            src = yu / src_rel
            if not src.is_file():
                print(f"missing extra source for {name}: {src}", file=sys.stderr)
                return 3
            shutil.copyfile(src, OUT / dst_rel)
            mode = "pad-232x96-trim-scale" if name == "result_title_failed.png" else "trim-scale"
            entries.append(
                {
                    "target": name,
                    "mode": mode,
                    "source": dst_rel,
                    "source_origin": f"RB_悠久/assets/{src_rel}",
                    "source_sha256": sha256(src),
                    "source_size": list(Image.open(src).size),
                }
            )
            stats["extra"] += 1
            continue

        # 2) the six language variants of main_change_bt_*
        if name in BUTTONS:
            continue  # handled below, once the button plates are copied

        # 3) official-only textures extracted from other IFS archives
        if name in MATCHING_FILES or name == "select_close_bt.png":
            src = (select_close if name == "select_close_bt.png" else matching) / name
            if not src.is_file():
                print(f"missing official source for {name}: {src}", file=sys.stderr)
                return 4
            shutil.copyfile(src, OUT / "ui" / name)
            entries.append(
                {
                    "target": name,
                    "mode": "trim-scale-1x" if name.startswith("match_card_rank_") else "trim-scale",
                    "source": f"ui/{name}",
                    "source_origin": src.as_posix(),
                    "source_sha256": sha256(src),
                    "source_size": list(Image.open(src).size),
                }
            )
            stats["archive"] += 1
            continue

        # 4) direct same-name official texture
        cands = idx.get(name)
        if not cands:
            print(f"NO SOURCE for {name}", file=sys.stderr)
            return 5
        # keep only candidates that satisfy the geometry contract of the slot
        want_w, want_h = Image.open(TARGET_UI / name).size

        def fits(rel: str) -> bool:
            w, h = Image.open(yu / rel).size
            return (w - 2) * 2 == want_w and (h - 2) * 2 == want_h

        compatible = [c for c in cands if fits(c)]
        if not compatible:
            print(f"no size-compatible source for {name} (want {want_w}x{want_h}): {cands}", file=sys.stderr)
            return 5
        rel = pick_candidate(compatible)
        src = yu / rel
        shutil.copyfile(src, OUT / "ui" / name)
        entry = {
            "target": name,
            "mode": "trim-scale",
            "source": f"ui/{name}",
            "source_origin": f"RB_悠久/assets/{rel}",
            "source_sha256": sha256(src),
            "source_size": list(Image.open(src).size),
        }
        alts = [c for c in cands if c != rel]
        if alts:
            same = all(sha256(yu / a) == entry["source_sha256"] for a in alts)
            entry["duplicates_identical"] = same
            if not same:
                entry["alternates"] = sorted(alts)
                stats["dup-diff"] += 1
        entries.append(entry)
        stats["direct"] += 1

    # 5) main_change_bt_* plates + language variants
    plates = {
        "00": ("music/main_change_bt_00_clean.png", "extras/main_change_bt_00_clean.png"),
        "01": ("music/main_change_bt_01_clean.png", "extras/main_change_bt_01_clean.png"),
        "00_jp": ("music/main_change_bt_00.png", "extras/main_change_bt_00_jp.png"),
        "01_jp": ("music/main_change_bt_01.png", "extras/main_change_bt_01_jp.png"),
    }
    for key, (src_rel, dst_rel) in plates.items():
        src = yu / src_rel
        if not src.is_file():
            print(f"missing button plate {src}", file=sys.stderr)
            return 6
        shutil.copyfile(src, OUT / dst_rel)

    text_variants = {
        "main_change_bt_00.png": ("extras/main_change_bt_00_clean.png", "切至技巧系数", "zh-CN", "main_change_bt_00"),
        "main_change_bt_00_en.png": ("extras/main_change_bt_00_clean.png", "Switch to Skill Rate", "en", "main_change_bt_00"),
        "main_change_bt_00_ja.png": ("extras/main_change_bt_00_jp.png", None, "ja", "main_change_bt_00"),
        "main_change_bt_01.png": ("extras/main_change_bt_01_clean.png", "切至等级", "zh-CN", "main_change_bt_01"),
        "main_change_bt_01_en.png": ("extras/main_change_bt_01_clean.png", "Switch to Level", "en", "main_change_bt_01"),
        "main_change_bt_01_ja.png": ("extras/main_change_bt_01_jp.png", None, "ja", "main_change_bt_01"),
    }
    for name, (src_rel, text, lang, plate) in text_variants.items():
        src = OUT / src_rel
        entry = {
            "target": name,
            "mode": "trim-scale" if text is None else "clean+text",
            "source": src_rel,
            "lang": lang,
            "plate": plate,
            "source_origin": f"RB_悠久/assets/music/{Path(src_rel).name.replace('_clean', '').replace('_jp', '')}",
            "source_sha256": sha256(src),
            "source_size": list(Image.open(src).size),
        }
        if text is not None:
            entry["text"] = text
        entries.append(entry)
        stats["button"] += 1

    entries.sort(key=lambda e: e["target"])
    manifest = {
        "schema": 1,
        "description": "RecollectBeat 官方 6 代（悠久のリフレシア）界面皮肤源。1x 原图，由 player/scripts/import-official-skin.py 转换为 2x 契约。",
        "source": "ReflecBeat 6 (Reflesia) offline contents (graphics_rb6/*.ifs) via RB_悠久/assets",
        "entries": entries,
    }
    (OUT / "index.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    print("collected:")
    for k, v in sorted(stats.items()):
        print(f"  {k:10s} {v}")
    print(f"  total entries {len(entries)}")
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    raise SystemExit(main())