#!/usr/bin/env python3
"""Generate all 83 playfield skin sprite SVGs under assets/skin/sprites/.

Implements the MD3E x Reflesia Nocturne playfield style defined in DESIGN.md
and scripts/art/tokens.py. Every sprite keeps its exact required pixel
dimensions and grid layout from assets/skin/pack.py and crates/rbrender.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts/art"))

import tokens as T  # noqa: E402

SPRITES_DIR = REPO / "assets/skin/sprites"


def write_sprite(name: str, content: str) -> None:
    (SPRITES_DIR / f"{name}.svg").write_text(content, encoding="utf-8", newline="\n")


# ---------------------------------------------------------------------------
# Shared SVG helper builders for playfield notes & chrome
# ---------------------------------------------------------------------------

def silver_bezel_grad(gid: str) -> str:
    return (
        f'<linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1">'
        f'<stop offset="0" stop-color="#FFFFFF"/>'
        f'<stop offset="0.14" stop-color="#DCE4EE"/>'
        f'<stop offset="0.34" stop-color="#8A93A3"/>'
        f'<stop offset="0.50" stop-color="#363B48"/>'
        f'<stop offset="0.68" stop-color="#B9C4D4"/>'
        f'<stop offset="0.88" stop-color="#F2F6FC"/>'
        f'<stop offset="1" stop-color="#6B7382"/>'
        f'</linearGradient>'
    )


def gold_bezel_grad(gid: str) -> str:
    return (
        f'<linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1">'
        f'<stop offset="0" stop-color="{T.GOLD_98}"/>'
        f'<stop offset="0.18" stop-color="{T.GOLD_80}"/>'
        f'<stop offset="0.46" stop-color="{T.GOLD_60}"/>'
        f'<stop offset="0.52" stop-color="{T.GOLD_40}"/>'
        f'<stop offset="0.82" stop-color="{T.GOLD_80}"/>'
        f'<stop offset="1" stop-color="{T.GOLD_40}"/>'
        f'</linearGradient>'
    )


def enamel_grad(gid: str, pal: dict[str, str], horizontal: bool = False) -> str:
    coords = 'x1="0" y1="0" x2="1" y2="0"' if horizontal else 'x1="0" y1="0" x2="0" y2="1"'
    return (
        f'<linearGradient id="{gid}" {coords}>'
        f'<stop offset="0" stop-color="{pal["spec"]}"/>'
        f'<stop offset="0.18" stop-color="{pal["light"]}"/>'
        f'<stop offset="0.48" stop-color="{pal["core"]}"/>'
        f'<stop offset="0.72" stop-color="{pal["rim"]}"/>'
        f'<stop offset="1" stop-color="{pal["light"]}"/>'
        f'</linearGradient>'
    )


def sphere_gem_grad(gid: str, pal: dict[str, str]) -> str:
    return (
        f'<radialGradient id="{gid}" cx="0.36" cy="0.30" r="0.68">'
        f'<stop offset="0" stop-color="#FFFFFF"/>'
        f'<stop offset="0.16" stop-color="{pal["spec"]}"/>'
        f'<stop offset="0.42" stop-color="{pal["light"]}"/>'
        f'<stop offset="0.72" stop-color="{pal["core"]}"/>'
        f'<stop offset="0.93" stop-color="{pal["rim"]}"/>'
        f'<stop offset="1" stop-color="{pal["deep"]}"/>'
        f'</radialGradient>'
    )


# ---------------------------------------------------------------------------
# 1. Core Note Heads (72x72)
# ---------------------------------------------------------------------------

def gen_tap(name: str, pal: dict[str, str], gold_ring: bool = False) -> None:
    if gold_ring:
        outer_grad = gold_bezel_grad("outer_metal")
        ring_enamel = enamel_grad("ring_enamel", T.PAL_GOLD)
        stroke_c = T.GOLD_20
        accent_c = T.PAL_GOLD["spec"]
    else:
        outer_grad = silver_bezel_grad("outer_metal")
        ring_enamel = enamel_grad("ring_enamel", pal)
        stroke_c = pal["deep"]
        accent_c = pal["spec"]

    defs = "\n".join([
        outer_grad,
        ring_enamel,
        sphere_gem_grad("core_gem", pal),
        '<linearGradient id="top_gloss" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.90"/>'
        '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0.0"/>'
        '</linearGradient>',
    ])
    body = f"""  <circle cx="36" cy="36" r="34.5" fill="url(#outer_metal)" stroke="{stroke_c}" stroke-width="1.2"/>
  <circle cx="36" cy="36" r="30.8" fill="url(#ring_enamel)"/>
  <circle cx="36" cy="36" r="26.0" fill="url(#outer_metal)"/>
  <circle cx="36" cy="36" r="23.5" fill="url(#core_gem)"/>
  <circle cx="36" cy="36" r="20.8" fill="none" stroke="{accent_c}" stroke-width="0.9" opacity="0.55"/>
  {T.original_r_emblem(36, 36.5, scale=1.02, fill=pal["spec"], stroke="#FFFFFF", opacity=0.92)}
  <ellipse cx="36" cy="22.5" rx="14.5" ry="6.8" fill="url(#top_gloss)"/>
  <ellipse cx="26.5" cy="23" rx="3.4" ry="2.0" transform="rotate(-28 26.5 23)" fill="#FFFFFF" opacity="0.95"/>
  <path d="M 22 49 A 18 18 0 0 0 50 49" fill="none" stroke="{pal["spec"]}" stroke-width="1.6" stroke-linecap="round" opacity="0.58"/>"""
    write_sprite(name, T.svg_doc(72, 72, body, defs))


def gen_top_note(name: str, pal: dict[str, str]) -> None:
    defs = "\n".join([
        silver_bezel_grad("outer_metal"),
        enamel_grad("top_ring", T.PAL_TOP),
        sphere_gem_grad("tri_gem", pal),
        '<linearGradient id="tri_sheen" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.86"/>'
        '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0.0"/>'
        '</linearGradient>',
    ])
    body = f"""  <circle cx="36" cy="36" r="34.5" fill="url(#outer_metal)" stroke="{T.PAL_TOP['deep']}" stroke-width="1.2"/>
  <circle cx="36" cy="36" r="30.8" fill="url(#top_ring)"/>
  <circle cx="36" cy="36" r="25.8" fill="url(#outer_metal)"/>
  <circle cx="36" cy="36" r="23.2" fill="#0A2611"/>
  <circle cx="36" cy="36" r="21.2" fill="none" stroke="{T.PAL_TOP['light']}" stroke-width="1.1" opacity="0.55"/>
  <path d="M 18.5 24.5 L 53.5 24.5 L 36 55.5 Z" fill="url(#outer_metal)" stroke="{T.PAL_TOP['deep']}" stroke-width="1" stroke-linejoin="round"/>
  <path d="M 22 26.5 L 50 26.5 L 36 51.5 Z" fill="url(#tri_gem)" stroke="#FFFFFF" stroke-width="0.9" stroke-linejoin="round"/>
  <path d="M 24 27.5 L 48 27.5 L 36 37 Z" fill="url(#tri_sheen)"/>
  {T.four_point_star(36, 33, 5.2, 1.3, "#FFFFFF", 0.9)}"""
    write_sprite(name, T.svg_doc(72, 72, body, defs))


def gen_long_head(name: str, pal: dict[str, str], top: bool = False) -> None:
    ring_pal = T.PAL_TOP if top else pal
    defs = "\n".join([
        silver_bezel_grad("outer_metal"),
        enamel_grad("cradle", ring_pal),
        sphere_gem_grad("core", pal),
        '<linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.88"/>'
        '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0.0"/>'
        '</linearGradient>',
    ])
    # Open cradle U-arc (matches long_head orientation: lower arc cradling ball/triangle)
    cradle = (
        f'<path d="M 1 36 A 35 35 0 0 0 71 36 L 63 36 A 27 27 0 0 1 9 36 Z" '
        f'fill="url(#outer_metal)" stroke="{ring_pal["deep"]}" stroke-width="1"/>'
        f'<path d="M 4.5 36 A 31.5 31.5 0 0 0 67.5 36 L 64.2 36 A 28.2 28.2 0 0 1 7.8 36 Z" '
        f'fill="url(#cradle)"/>'
    )
    if top:
        center = (
            f'<path d="M 15 22.5 L 57 22.5 L 36 58 Z" fill="url(#outer_metal)" stroke="{pal["deep"]}" stroke-width="1" stroke-linejoin="round"/>'
            f'<path d="M 19.5 25 L 52.5 25 L 36 53.5 Z" fill="url(#core)" stroke="#FFFFFF" stroke-width="0.9" stroke-linejoin="round"/>'
            f'<path d="M 22 26.5 L 50 26.5 L 36 36 Z" fill="url(#gloss)"/>'
            + T.four_point_star(36, 33, 5.0, 1.2, "#FFFFFF", 0.92)
        )
    else:
        center = (
            f'<circle cx="36" cy="36" r="24" fill="url(#outer_metal)" stroke="{pal["deep"]}" stroke-width="1"/>'
            f'<circle cx="36" cy="36" r="21.5" fill="url(#core)"/>'
            f'<path d="M 28 38 L 37 25 L 35.5 34 L 44 34 L 34.5 47 L 36 38 Z" fill="#FFFFFF" opacity="0.94"/>'
            f'<ellipse cx="36" cy="24" rx="13" ry="5.5" fill="url(#gloss)"/>'
        )
    write_sprite(name, T.svg_doc(72, 72, cradle + "\n" + center, defs))


def gen_long_tail(name: str, pal: dict[str, str], is_bg: bool = False) -> None:
    if is_bg:
        defs = enamel_grad("fill", pal, horizontal=True)
        body = (
            f'<path d="M 4 36 A 32 32 0 0 1 68 36 Z" fill="url(#fill)" opacity="0.88"/>'
            f'<path d="M 12 36 A 24 24 0 0 1 60 36 Z" fill="{pal["spec"]}" opacity="0.22"/>'
        )
        write_sprite(name, T.svg_doc(72, 72, body, defs))
        return

    defs = "\n".join([
        silver_bezel_grad("outer_metal"),
        enamel_grad("enamel", pal),
    ])
    body = (
        f'<path d="M 0 36 A 36 36 0 0 1 72 36 L 64 36 A 28 28 0 0 0 8 36 Z" '
        f'fill="url(#outer_metal)" stroke="{pal["deep"]}" stroke-width="1"/>'
        f'<path d="M 3.6 36 A 32.4 32.4 0 0 1 68.4 36 L 65.2 36 A 29.2 29.2 0 0 0 6.8 36 Z" '
        f'fill="url(#enamel)"/>'
    )
    write_sprite(name, T.svg_doc(72, 72, body, defs))


def gen_long_body(name: str, pal: dict[str, str], striped: bool = False) -> None:
    # 92x312 additive ribbon. Keep horizontal center bright and smooth edges fading to 0.
    defs = (
        f'<linearGradient id="beam" x1="0" y1="0" x2="1" y2="0">'
        f'<stop offset="0" stop-color="{pal["core"]}" stop-opacity="0"/>'
        f'<stop offset="0.13" stop-color="{pal["rim"]}" stop-opacity="0.45"/>'
        f'<stop offset="0.22" stop-color="{pal["light"]}" stop-opacity="0.92"/>'
        f'<stop offset="0.33" stop-color="{pal["core"]}" stop-opacity="0.72"/>'
        f'<stop offset="0.50" stop-color="{pal["spec"]}" stop-opacity="0.90"/>'
        f'<stop offset="0.67" stop-color="{pal["core"]}" stop-opacity="0.72"/>'
        f'<stop offset="0.78" stop-color="{pal["light"]}" stop-opacity="0.92"/>'
        f'<stop offset="0.87" stop-color="{pal["rim"]}" stop-opacity="0.45"/>'
        f'<stop offset="1" stop-color="{pal["core"]}" stop-opacity="0"/>'
        f'</linearGradient>'
        f'<linearGradient id="rail" x1="0" y1="0" x2="1" y2="0">'
        f'<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.0"/>'
        f'<stop offset="0.5" stop-color="#FFFFFF" stop-opacity="0.85"/>'
        f'<stop offset="1" stop-color="#FFFFFF" stop-opacity="0.0"/>'
        f'</linearGradient>'
    )
    parts = [
        '<rect x="0" y="0" width="92" height="312" fill="url(#beam)"/>',
        '<rect x="19" y="0" width="4" height="312" fill="url(#rail)" opacity="0.75"/>',
        '<rect x="69" y="0" width="4" height="312" fill="url(#rail)" opacity="0.75"/>',
        '<rect x="44" y="0" width="4" height="312" fill="#FFFFFF" opacity="0.55"/>',
    ]
    if striped:
        # Distinct fluted energy ridges for switch bodies
        for rx in (29, 36, 52, 59):
            parts.append(f'<rect x="{rx}" y="0" width="2.5" height="312" fill="{pal["spec"]}" opacity="0.35"/>')
    write_sprite(name, T.svg_doc(92, 312, "\n  ".join(parts), defs))


# ---------------------------------------------------------------------------
# 2. Switch Sprites
# ---------------------------------------------------------------------------

def gen_switch_sprites() -> None:
    # swich_on (72x72)
    defs_on = "\n".join([
        gold_bezel_grad("outer_metal"),
        enamel_grad("ring_enamel", T.PAL_GOLD),
        sphere_gem_grad("core_gem", T.PAL_GOLD),
        '<linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.88"/>'
        '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>'
        '</linearGradient>',
    ])
    body_on = f"""  <circle cx="36" cy="36" r="34.5" fill="url(#outer_metal)" stroke="{T.GOLD_20}" stroke-width="1.2"/>
  <circle cx="36" cy="36" r="30.5" fill="url(#ring_enamel)"/>
  <circle cx="36" cy="36" r="25.5" fill="url(#outer_metal)"/>
  <circle cx="36" cy="36" r="23.2" fill="url(#core_gem)"/>
  <ellipse cx="36" cy="23" rx="14" ry="6" fill="url(#gloss)"/>
  <text x="36" y="42.5" text-anchor="middle" font-family='{T.SERIF_STACK}' font-weight="bold" font-size="19"
    fill="#FFFFFF" stroke="{T.GOLD_20}" stroke-width="3.4" paint-order="stroke" letter-spacing="0.5">ON</text>"""
    write_sprite("swich_on", T.svg_doc(72, 72, body_on, defs_on))

    # swich_off_00 (72x72)
    defs_off = "\n".join([
        silver_bezel_grad("outer_metal"),
        enamel_grad("ring_enamel", T.PAL_AMETHYST),
        sphere_gem_grad("core_gem", T.PAL_AMETHYST),
        '<linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.82"/>'
        '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>'
        '</linearGradient>',
    ])
    body_off = f"""  <circle cx="36" cy="36" r="34.5" fill="url(#outer_metal)" stroke="{T.AMETHYST_20}" stroke-width="1.2"/>
  <circle cx="36" cy="36" r="30.5" fill="url(#ring_enamel)"/>
  <circle cx="36" cy="36" r="25.5" fill="url(#outer_metal)"/>
  <circle cx="36" cy="36" r="23.2" fill="url(#core_gem)"/>
  <ellipse cx="36" cy="23" rx="14" ry="6" fill="url(#gloss)"/>
  <text x="36" y="42" text-anchor="middle" font-family='{T.SERIF_STACK}' font-weight="bold" font-size="16"
    fill="#FFFFFF" stroke="{T.AMETHYST_20}" stroke-width="3.2" paint-order="stroke" letter-spacing="0.3">OFF</text>"""
    write_sprite("swich_off_00", T.svg_doc(72, 72, body_off, defs_off))

    # swich_off_01 (72x72) - Gold lock-cage cross overlay
    defs_cage = gold_bezel_grad("bevel")
    body_cage = f"""  <circle cx="36" cy="36" r="34" fill="none" stroke="url(#bevel)" stroke-width="3.2"/>
  <path d="M 11.5 11.5 L 60.5 60.5 M 60.5 11.5 L 11.5 60.5" stroke="{T.GOLD_20}" stroke-width="4.2" stroke-linecap="round" opacity="0.6"/>
  <path d="M 11.5 11.5 L 60.5 60.5 M 60.5 11.5 L 11.5 60.5" stroke="url(#bevel)" stroke-width="2.6" stroke-linecap="round"/>
  <circle cx="36" cy="36" r="5" fill="{T.GOLD_80}" stroke="{T.GOLD_20}" stroke-width="1.2"/>"""
    write_sprite("swich_off_01", T.svg_doc(72, 72, body_cage, defs_cage))

    # swich_eff_on (64x64)
    defs_eff_on = (
        f'<radialGradient id="halo" cx="0.5" cy="0.5" r="0.5">'
        f'<stop offset="0.65" stop-color="{T.PAL_GOLD["light"]}" stop-opacity="0"/>'
        f'<stop offset="0.86" stop-color="{T.PAL_GOLD["spec"]}" stop-opacity="0.95"/>'
        f'<stop offset="1" stop-color="{T.PAL_GOLD["core"]}" stop-opacity="0"/>'
        f'</radialGradient>'
    )
    body_eff_on = (
        '<circle cx="32" cy="32" r="31" fill="url(#halo)"/>'
        f'<circle cx="32" cy="32" r="27.5" fill="none" stroke="{T.PAL_GOLD["light"]}" stroke-width="3.5"/>'
    )
    write_sprite("swich_eff_on", T.svg_doc(64, 64, body_eff_on, defs_eff_on))

    # swich_eff (64x64) - rotating glint arcs (additive)
    defs_glint = (
        '<linearGradient id="shine" x1="0" y1="0" x2="1" y2="0">'
        '<stop offset="0" stop-color="#000000" stop-opacity="0"/>'
        '<stop offset="0.24" stop-color="#D4BC88" stop-opacity="0.65"/>'
        '<stop offset="0.50" stop-color="#FFFFFF" stop-opacity="1"/>'
        '<stop offset="0.76" stop-color="#D4BC88" stop-opacity="0.65"/>'
        '<stop offset="1" stop-color="#000000" stop-opacity="0"/>'
        '</linearGradient>'
    )
    body_glint = (
        '<path d="M 7 15 A 30 30 0 0 1 57 15 L 53 18.5 A 25 25 0 0 0 11 18.5 Z" fill="url(#shine)"/>'
        '<path d="M 7 49 A 30 30 0 0 0 57 49 L 53 45.5 A 25 25 0 0 1 11 45.5 Z" fill="url(#shine)"/>'
    )
    write_sprite("swich_eff", T.svg_doc(64, 64, body_glint, defs_glint))

    gen_long_body("swich_long_body_on", T.PAL_GOLD, striped=True)
    gen_long_body("swich_long_body_off", T.PAL_AMETHYST, striped=True)
    gen_long_tail("long_tail_switch", T.PAL_GOLD, is_bg=False)
    gen_long_tail("long_tail_bg_switch", T.PAL_GOLD, is_bg=True)


# ---------------------------------------------------------------------------
# 3. Wide / BigBang Bars (360x72, 240x72) & Collection Frames
# ---------------------------------------------------------------------------

def gen_wide(name: str, width: int, pal: dict[str, str]) -> None:
    h = 72
    cx, cy = width / 2, h / 2
    defs = "\n".join([
        silver_bezel_grad("outer_metal"),
        gold_bezel_grad("gold_trim"),
        enamel_grad("bar_fill", pal),
        sphere_gem_grad("end_gem", pal),
        '<linearGradient id="glass_top" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.65"/>'
        '<stop offset="0.45" stop-color="#FFFFFF" stop-opacity="0.15"/>'
        '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>'
        '</linearGradient>',
    ])
    # Outer bezel pill + inner tinted pill + double end finials with gem rivets
    end_x_l = 30
    end_x_r = width - 30
    font_size = 24 if width >= 300 else 16
    text_y = 43 if width >= 300 else 41.5
    letter_spacing = "0.8" if width >= 300 else "0.2"
    body = f"""  <rect x="2" y="4" width="{width - 4}" height="64" rx="32" fill="url(#outer_metal)" stroke="{pal['deep']}" stroke-width="1.4"/>
  <rect x="7" y="9" width="{width - 14}" height="54" rx="27" fill="url(#bar_fill)" stroke="url(#gold_trim)" stroke-width="1.8"/>
  <rect x="12" y="12" width="{width - 24}" height="24" rx="12" fill="url(#glass_top)"/>
  <!-- End filigree clasps -->
  <circle cx="{end_x_l}" cy="{cy}" r="18" fill="none" stroke="url(#gold_trim)" stroke-width="1.8"/>
  <circle cx="{end_x_r}" cy="{cy}" r="18" fill="none" stroke="url(#gold_trim)" stroke-width="1.8"/>
  <circle cx="{end_x_l}" cy="{cy}" r="11.5" fill="url(#outer_metal)"/>
  <circle cx="{end_x_l}" cy="{cy}" r="9.0" fill="url(#end_gem)"/>
  <circle cx="{end_x_r}" cy="{cy}" r="11.5" fill="url(#outer_metal)"/>
  <circle cx="{end_x_r}" cy="{cy}" r="9.0" fill="url(#end_gem)"/>
  {T.four_point_star(end_x_l - 2.5, cy - 2.5, 3.2, 0.9, "#FFFFFF", 0.92)}
  {T.four_point_star(end_x_r - 2.5, cy - 2.5, 3.2, 0.9, "#FFFFFF", 0.92)}
  <text x="{cx}" y="{text_y}" text-anchor="middle" font-family='{T.SERIF_STACK}' font-style="italic" font-weight="bold"
    font-size="{font_size}" letter-spacing="{letter_spacing}"
    fill="#FFFFFF" stroke="{pal['deep']}" stroke-width="3.2" paint-order="stroke">Recollect Beat</text>"""
    write_sprite(name, T.svg_doc(width, h, body, defs))


def gen_collection_sprites() -> None:
    # collection_ring (88x88)
    defs = "\n".join([
        gold_bezel_grad("gold_ring"),
        '<radialGradient id="ring_glow" cx="0.5" cy="0.5" r="0.5">'
        '<stop offset="0.65" stop-color="#FF78BA" stop-opacity="0"/>'
        '<stop offset="0.86" stop-color="#FFE066" stop-opacity="0.85"/>'
        '<stop offset="1" stop-color="#F22B8E" stop-opacity="0"/>'
        '</radialGradient>',
    ])
    stars = "\n  ".join([
        T.four_point_star(44 + 38 * math.cos(math.radians(a)), 44 + 38 * math.sin(math.radians(a)),
                          5.0 if i % 2 == 0 else 3.2, 1.2, T.GOLD_98, 0.95)
        for i, a in enumerate(range(0, 360, 45))
    ])
    body = f"""  <circle cx="44" cy="44" r="43" fill="url(#ring_glow)"/>
  <circle cx="44" cy="44" r="38" fill="none" stroke="url(#gold_ring)" stroke-width="3.2" stroke-dasharray="14 7"/>
  <circle cx="44" cy="44" r="34" fill="none" stroke="{T.PAL_LOCAL['light']}" stroke-width="1.4" opacity="0.8"/>
  {stars}"""
    write_sprite("collection_ring", T.svg_doc(88, 88, body, defs))

    for kind, w in [("big", 280), ("small", 196)]:
        for idx in range(3):
            name = f"collection_wide_{kind}_{idx}"
            h = 70
            phase = idx / 3.0
            sx1 = w * (0.18 + 0.30 * phase)
            sx2 = w * (0.82 - 0.30 * phase)
            defs = (
                f'<radialGradient id="gl_gold"><stop offset="0" stop-color="{T.GOLD_98}"/>'
                f'<stop offset="0.4" stop-color="{T.PAL_GOLD["light"]}" stop-opacity="0.8"/>'
                f'<stop offset="1" stop-color="{T.PAL_GOLD["core"]}" stop-opacity="0"/></radialGradient>'
                f'<radialGradient id="gl_rose"><stop offset="0" stop-color="#FFFFFF"/>'
                f'<stop offset="0.4" stop-color="{T.PAL_LOCAL["light"]}" stop-opacity="0.8"/>'
                f'<stop offset="1" stop-color="{T.PAL_LOCAL["core"]}" stop-opacity="0"/></radialGradient>'
            )
            dash_offset = idx * 14
            body = f"""  <rect x="3" y="3" width="{w - 6}" height="64" rx="32" fill="none" stroke="{T.PAL_LOCAL['rim']}" stroke-width="1.8" opacity="0.7"/>
  <rect x="4" y="4" width="{w - 8}" height="62" rx="31" fill="none" stroke="{T.PAL_GOLD['light']}" stroke-width="2.6" stroke-dasharray="16 12" stroke-dashoffset="{dash_offset}"/>
  <rect x="4" y="4" width="{w - 8}" height="62" rx="31" fill="none" stroke="#FFFFFF" stroke-width="1.4" stroke-dasharray="6 36" stroke-dashoffset="{dash_offset}"/>
  <ellipse cx="{sx1:.1f}" cy="6" rx="36" ry="12" fill="url(#gl_gold)"/>
  <ellipse cx="{sx2:.1f}" cy="64" rx="36" ry="12" fill="url(#gl_rose)"/>
  {T.four_point_star(sx1, 6, 5.5, 1.4, T.GOLD_98, 0.95)}
  {T.four_point_star(sx2, 64, 5.0, 1.3, "#FFFFFF", 0.9)}"""
            write_sprite(name, T.svg_doc(w, h, body, defs))


# ---------------------------------------------------------------------------
# 4. Chain, Douji Rings, Judge Lines, Top Rings & Assist
# ---------------------------------------------------------------------------

def gen_chain(name: str, pal: dict[str, str]) -> None:
    defs = (
        f'<linearGradient id="shaft" x1="0" y1="0" x2="1" y2="0">'
        f'<stop offset="0" stop-color="{pal["rim"]}" stop-opacity="0"/>'
        f'<stop offset="0.3" stop-color="{pal["core"]}"/>'
        f'<stop offset="0.5" stop-color="#FFFFFF"/>'
        f'<stop offset="0.7" stop-color="{pal["core"]}"/>'
        f'<stop offset="1" stop-color="{pal["rim"]}" stop-opacity="0"/>'
        f'</linearGradient>'
    )
    body = (
        '<rect x="5" y="4" width="14" height="38" rx="7" fill="url(#shaft)"/>'
        f'<circle cx="12" cy="7" r="3.2" fill="{pal["spec"]}"/>'
        f'<circle cx="12" cy="39" r="3.2" fill="{pal["spec"]}"/>'
    )
    write_sprite(name, T.svg_doc(24, 46, body, defs))


def gen_douji_sprites() -> None:
    # eff_douji_normal (102x102)
    defs_n = "\n".join([
        gold_bezel_grad("gold_band"),
        '<radialGradient id="halo" cx="0.5" cy="0.5" r="0.5">'
        '<stop offset="0.72" stop-color="#FFE066" stop-opacity="0"/>'
        '<stop offset="0.86" stop-color="#FFF8CF" stop-opacity="0.9"/>'
        '<stop offset="1" stop-color="#F2AE1C" stop-opacity="0"/>'
        '</radialGradient>',
    ])
    body_n = f"""  <circle cx="51" cy="51" r="49" fill="url(#halo)"/>
  <circle cx="51" cy="51" r="43.5" fill="none" stroke="{T.GOLD_20}" stroke-width="11" opacity="0.5"/>
  <circle cx="51" cy="51" r="43.5" fill="none" stroke="url(#gold_band)" stroke-width="8.5"/>
  <circle cx="51" cy="51" r="43.5" fill="none" stroke="#FFFFFF" stroke-width="1.8" opacity="0.85"/>"""
    write_sprite("eff_douji_normal", T.svg_doc(102, 102, body_n, defs_n))

    # eff_douji_classic (136x136) - PIL smooth additive golden corona
    w = h = 136
    yy, xx = np.mgrid[0:h, 0:w]
    dx = xx - 67.5
    dy = yy - 67.5
    r = np.hypot(dx, dy)
    ang = np.arctan2(dy, dx)
    # Multi-frequency smooth golden rays outside radius 38
    rays = (
        0.55
        + 0.25 * np.cos(16 * ang)
        + 0.14 * np.cos(32 * ang + 0.7)
        + 0.08 * np.cos(48 * ang - 0.3)
    )
    ring = np.exp(-((r - 39.5) / 2.4) ** 2)
    dr_out = np.maximum(0.0, r - 37.5)
    outward = np.where(r >= 37.5, np.exp(-((dr_out / (21.0 * rays)) ** 1.45)), np.exp(-((37.5 - r) / 2.6) ** 2))
    intensity = np.clip(ring * 1.0 + outward * 0.92, 0.0, 1.0)
    rgb = np.zeros((h, w, 4), dtype=np.uint8)
    rgb[..., 0] = np.clip(intensity * 255, 0, 255).astype(np.uint8)
    rgb[..., 1] = np.clip((intensity ** 1.12) * 232, 0, 255).astype(np.uint8)
    rgb[..., 2] = np.clip((intensity ** 1.8) * 145, 0, 255).astype(np.uint8)
    rgb[..., 3] = np.clip(intensity * 255, 0, 255).astype(np.uint8)
    write_sprite("eff_douji_classic", T.embed_pil_as_svg(Image.fromarray(rgb, "RGBA"), w, h,
                 "procedurally synthesized golden corona (gen_skin_sprites.py)"))

    # douji_ring_diagonal_{red,blue} (102x102)
    for side, pal in [("red", T.PAL_LOCAL), ("blue", T.PAL_OPPONENT)]:
        defs_d = "\n".join([
            silver_bezel_grad("rim"),
            enamel_grad("top_arc", T.PAL_TOP),
            enamel_grad("side_arc", pal),
        ])
        body_d = f"""  <circle cx="51" cy="51" r="44" fill="none" stroke="url(#rim)" stroke-width="10"/>
  <path d="M 14 27 A 44 44 0 0 1 88 27" fill="none" stroke="url(#top_arc)" stroke-width="6.5" stroke-linecap="round"/>
  <path d="M 88 27 A 44 44 0 1 1 14 27" fill="none" stroke="url(#side_arc)" stroke-width="6.5" stroke-linecap="round"/>
  <circle cx="51" cy="51" r="44" fill="none" stroke="#FFFFFF" stroke-width="1.3" opacity="0.72"/>"""
        write_sprite(f"douji_ring_diagonal_{side}", T.svg_doc(102, 102, body_d, defs_d))


def gen_lines_and_rings() -> None:
    for side, pal in [("red", T.PAL_LOCAL), ("blue", T.PAL_OPPONENT)]:
        # Main judgement line (798x12)
        defs_l = (
            f'<linearGradient id="ln" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="{pal["core"]}" stop-opacity="0"/>'
            f'<stop offset="0.22" stop-color="{pal["light"]}" stop-opacity="0.9"/>'
            f'<stop offset="0.45" stop-color="#FFFFFF"/>'
            f'<stop offset="0.55" stop-color="#FFFFFF"/>'
            f'<stop offset="0.78" stop-color="{pal["light"]}" stop-opacity="0.9"/>'
            f'<stop offset="1" stop-color="{pal["core"]}" stop-opacity="0"/>'
            f'</linearGradient>'
        )
        write_sprite(f"line_{side}", T.svg_doc(798, 12, '<rect width="798" height="12" fill="url(#ln)"/>', defs_l))

        # Judge line additive bg band (798x72)
        defs_bg = (
            f'<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="{pal["core"]}" stop-opacity="0.62"/>'
            f'<stop offset="0.16" stop-color="{pal["rim"]}" stop-opacity="0.12"/>'
            f'<stop offset="0.42" stop-color="{pal["core"]}" stop-opacity="0.40"/>'
            f'<stop offset="0.50" stop-color="{pal["light"]}" stop-opacity="0.55"/>'
            f'<stop offset="0.58" stop-color="{pal["core"]}" stop-opacity="0.40"/>'
            f'<stop offset="0.84" stop-color="{pal["rim"]}" stop-opacity="0.12"/>'
            f'<stop offset="1" stop-color="{pal["core"]}" stop-opacity="0.62"/>'
            f'</linearGradient>'
        )
        write_sprite(f"line_{side}_bg", T.svg_doc(798, 72, '<rect width="798" height="72" fill="url(#bg)"/>', defs_bg))

        # Top ring horizontal stripe (74x12)
        defs_t = (
            f'<linearGradient id="tln" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="{pal["core"]}" stop-opacity="0"/>'
            f'<stop offset="0.25" stop-color="{pal["light"]}"/>'
            f'<stop offset="0.5" stop-color="#FFFFFF"/>'
            f'<stop offset="0.75" stop-color="{pal["light"]}"/>'
            f'<stop offset="1" stop-color="{pal["core"]}" stop-opacity="0"/>'
            f'</linearGradient>'
        )
        write_sprite(f"line_top_{side}", T.svg_doc(74, 12, '<rect x="5" y="1" width="64" height="10" rx="5" fill="url(#tln)"/>', defs_t))

        # Top ring directional marks (74x74)
        for who, pts in [("you", "M 20 25 H 54 L 37 56 Z"), ("rival", "M 20 49 H 54 L 37 18 Z")]:
            body_m = (
                f'<circle cx="37" cy="37" r="30.5" fill="none" stroke="{T.PAL_TOP["core"]}" stroke-width="7.5" opacity="0.42"/>'
                f'<path d="{pts}" fill="{pal["core"]}" fill-opacity="0.18" stroke="{pal["light"]}" stroke-width="2.8" stroke-linejoin="round"/>'
                f'<path d="{pts}" fill="none" stroke="#FFFFFF" stroke-width="1.0" stroke-linejoin="round" opacity="0.7"/>'
            )
            write_sprite(f"line_top_{side}_mark_{who}", T.svg_doc(74, 74, body_m))

    # line_top_parts (74x74) - crisp outer rim
    body_parts = (
        '<circle cx="37" cy="37" r="35.2" fill="none" stroke="#FFFFFF" stroke-width="2.0" opacity="0.92"/>'
        f'<circle cx="37" cy="37" r="33.0" fill="none" stroke="{T.PAL_TOP["light"]}" stroke-width="0.9" opacity="0.55"/>'
    )
    write_sprite("line_top_parts", T.svg_doc(74, 74, body_parts))

    # line_top_eff (74x74) - rotating conic-like emerald/gold sweep highlight
    w = h = 74
    yy, xx = np.mgrid[0:h, 0:w]
    dx = xx - 36.5
    dy = yy - 36.5
    r = np.hypot(dx, dy)
    ang = np.arctan2(dy, dx)
    ring_w = np.exp(-((r - 33.0) / 2.6) ** 2)
    sweep = (0.5 + 0.5 * np.cos(ang)) ** 2.2 + 0.45 * (0.5 + 0.5 * np.cos(ang + np.pi)) ** 3.0
    val = np.clip(ring_w * sweep * 1.15, 0.0, 1.0)
    rgba = np.zeros((h, w, 4), dtype=np.uint8)
    rgba[..., 0] = np.clip(val * 220, 0, 255).astype(np.uint8)
    rgba[..., 1] = np.clip(val * 255, 0, 255).astype(np.uint8)
    rgba[..., 2] = np.clip(val * 210, 0, 255).astype(np.uint8)
    rgba[..., 3] = np.clip(val * 245, 0, 255).astype(np.uint8)
    write_sprite("line_top_eff", T.embed_pil_as_svg(Image.fromarray(rgba, "RGBA"), w, h,
                 "procedurally synthesized rotating top-ring glow (gen_skin_sprites.py)"))

    # sub_line (798x8)
    defs_sub = (
        '<linearGradient id="sub" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0"/>'
        f'<stop offset="0.5" stop-color="{T.GOLD_98}" stop-opacity="0.72"/>'
        '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>'
        '</linearGradient>'
    )
    write_sprite("sub_line", T.svg_doc(798, 8, '<rect width="798" height="8" fill="url(#sub)"/>', defs_sub))

    # sub_ring_up_blue & sub_ring_down_red (48x48)
    for name, pal, pts in [
        ("sub_ring_up_blue", T.PAL_OPPONENT, "M 24 9 L 36 29 L 12 29 Z"),
        ("sub_ring_down_red", T.PAL_LOCAL, "M 24 39 L 12 19 L 36 19 Z"),
    ]:
        defs_sr = (
            f'<linearGradient id="neon" x1="0" y1="0" x2="1" y2="0">'
            f'<stop offset="0" stop-color="{pal["core"]}" stop-opacity="0"/>'
            f'<stop offset="0.2" stop-color="{pal["light"]}" stop-opacity="0.65"/>'
            f'<stop offset="0.5" stop-color="#FFFFFF"/>'
            f'<stop offset="0.8" stop-color="{pal["light"]}" stop-opacity="0.65"/>'
            f'<stop offset="1" stop-color="{pal["core"]}" stop-opacity="0"/>'
            f'</linearGradient>'
        )
        body_sr = (
            f'<circle cx="24" cy="24" r="21" fill="{T.NOCTURNE_DEEP}" fill-opacity="0.72" stroke="#EEF5F0" stroke-width="1.6"/>'
            f'<circle cx="24" cy="24" r="18.8" fill="none" stroke="{T.PAL_TOP["core"]}" stroke-opacity="0.45" stroke-width="1.1"/>'
            f'<path d="{pts}" fill="{pal["deep"]}" stroke="{pal["light"]}" stroke-width="1.2" stroke-linejoin="round" opacity="0.88"/>'
            '<rect x="3" y="21.6" width="42" height="4.8" fill="url(#neon)"/>'
            '<rect x="3" y="23.2" width="42" height="1.6" fill="#FFFFFF" opacity="0.9"/>'
        )
        write_sprite(name, T.svg_doc(48, 48, body_sr, defs_sr))

    # top_assist_bg (74x200)
    defs_abg = (
        f'<linearGradient id="abg_x" x1="0" y1="0" x2="1" y2="0">'
        f'<stop offset="0" stop-color="{T.PAL_TOP["core"]}" stop-opacity="0"/>'
        f'<stop offset="0.22" stop-color="{T.PAL_TOP["core"]}" stop-opacity="0.58"/>'
        f'<stop offset="0.50" stop-color="{T.PAL_TOP["light"]}" stop-opacity="0.85"/>'
        f'<stop offset="0.78" stop-color="{T.PAL_TOP["core"]}" stop-opacity="0.58"/>'
        f'<stop offset="1" stop-color="{T.PAL_TOP["core"]}" stop-opacity="0"/>'
        f'</linearGradient>'
        '<linearGradient id="abg_y" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0"/>'
        '<stop offset="0.22" stop-color="#FFFFFF" stop-opacity="0.95"/>'
        '<stop offset="0.78" stop-color="#FFFFFF" stop-opacity="0.95"/>'
        '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>'
        '</linearGradient>'
        '<mask id="abg_m"><rect width="74" height="200" fill="url(#abg_y)"/></mask>'
    )
    write_sprite("top_assist_bg", T.svg_doc(74, 200, '<rect width="74" height="200" fill="url(#abg_x)" mask="url(#abg_m)"/>', defs_abg))

    # top_assist_line (68x62) - clean MD3E rounded upward arrow
    defs_al = enamel_grad("arrow_g", T.PAL_TOP)
    body_al = (
        f'<path d="M 8 32 L 34 8 L 60 32" fill="none" stroke="{T.PAL_TOP["deep"]}" stroke-width="11" stroke-linecap="round" stroke-linejoin="round" opacity="0.45"/>'
        '<path d="M 34 12 L 34 55" fill="none" stroke="url(#arrow_g)" stroke-width="8" stroke-linecap="round"/>'
        '<path d="M 8 32 L 34 8 L 60 32" fill="none" stroke="url(#arrow_g)" stroke-width="8.5" stroke-linecap="round" stroke-linejoin="round"/>'
    )
    write_sprite("top_assist_line", T.svg_doc(68, 62, body_al, defs_al))


# ---------------------------------------------------------------------------
# 5. Procedural VFX Particle Sheets (NumPy + Pillow, strictly matching grid)
# ---------------------------------------------------------------------------

def add_sparkle(canvas: np.ndarray, cx: float, cy: float, radius: float,
                color: tuple[float, float, float], alpha: float = 1.0, aspect: float = 0.24) -> None:
    """Blend a crisp 4-point MD3E sparkle + soft core halo into an RGBA float canvas."""
    h, w, _ = canvas.shape
    pad = int(math.ceil(radius * 1.4)) + 2
    x0, x1 = max(0, int(cx) - pad), min(w, int(cx) + pad + 1)
    y0, y1 = max(0, int(cy) - pad), min(h, int(cy) + pad + 1)
    if x0 >= x1 or y0 >= y1:
        return
    yy, xx = np.mgrid[y0:y1, x0:x1]
    dx = np.abs(xx - cx)
    dy = np.abs(yy - cy)
    r = np.hypot(dx, dy)
    # 4-point diamond-star distance field
    star = np.exp(-((dx / (radius * aspect + 0.4)) ** 1.3 + (dy / (radius + 0.4)) ** 1.3)) + \
           np.exp(-((dy / (radius * aspect + 0.4)) ** 1.3 + (dx / (radius + 0.4)) ** 1.3))
    halo = 0.55 * np.exp(-((r / (radius * 0.42 + 0.5)) ** 2))
    val = np.clip((star * 0.85 + halo) * alpha, 0.0, 1.0)
    patch = canvas[y0:y1, x0:x1]
    patch[..., 0] = np.clip(patch[..., 0] + val * color[0], 0.0, 1.0)
    patch[..., 1] = np.clip(patch[..., 1] + val * color[1], 0.0, 1.0)
    patch[..., 2] = np.clip(patch[..., 2] + val * color[2], 0.0, 1.0)
    patch[..., 3] = np.clip(patch[..., 3] + val, 0.0, 1.0)


def add_ring(canvas: np.ndarray, cx: float, cy: float, radius: float, thickness: float,
             color: tuple[float, float, float], alpha: float) -> None:
    h, w, _ = canvas.shape
    yy, xx = np.mgrid[0:h, 0:w]
    r = np.hypot(xx - cx, yy - cy)
    val = np.exp(-((r - radius) / max(0.8, thickness)) ** 2) * alpha
    canvas[..., 0] = np.clip(canvas[..., 0] + val * color[0], 0.0, 1.0)
    canvas[..., 1] = np.clip(canvas[..., 1] + val * color[1], 0.0, 1.0)
    canvas[..., 2] = np.clip(canvas[..., 2] + val * color[2], 0.0, 1.0)
    canvas[..., 3] = np.clip(canvas[..., 3] + val, 0.0, 1.0)


def to_rgba_image(buf: np.ndarray) -> Image.Image:
    u8 = np.clip(buf * 255.0, 0, 255).astype(np.uint8)
    return Image.fromarray(u8, "RGBA")


def gen_vfx_sheets() -> None:
    gold = (1.0, 0.88, 0.42)
    white = (1.0, 0.99, 0.94)
    rose = (1.0, 0.46, 0.74)
    sky = (0.42, 0.84, 1.0)
    emerald = (0.50, 0.96, 0.48)
    amethyst = (0.82, 0.48, 1.0)

    # 1. hit_sparks (720x228, 10x3 = 30 frames of 72x76)
    sheet = np.zeros((228, 720, 4), dtype=np.float32)
    rng = np.random.default_rng(202612)
    pts = [(rng.uniform(0, 2 * math.pi), rng.uniform(0.55, 1.0), rng.uniform(3.5, 6.5)) for _ in range(14)]
    for age in range(30):
        col, row = age % 10, age // 10
        cell = np.zeros((76, 72, 4), dtype=np.float32)
        t = age / 29.0
        fade = (1.0 - t) ** 1.35
        # Expanding gold ring + core flash
        if age < 14:
            rt = age / 13.0
            add_ring(cell, 36.0, 38.0, 8.0 + 24.0 * rt, 2.2 * (1.0 - rt * 0.5), gold, (1.0 - rt) * 0.85)
        if age < 8:
            add_sparkle(cell, 36.0, 38.0, 22.0 * (1.0 - age / 8.0) + 4.0, white, (1.0 - age / 8.0) * 0.95)
        for ang, spd, sz in pts:
            dist = (6.0 + 27.0 * (t ** 0.72)) * spd
            px = 36.0 + dist * math.cos(ang)
            py = 38.0 + dist * math.sin(ang)
            add_sparkle(cell, px, py, sz * (1.0 - 0.45 * t), gold if spd > 0.75 else emerald, fade * 0.9)
        sheet[row * 76:(row + 1) * 76, col * 72:(col + 1) * 72] = cell
    write_sprite("hit_sparks", T.embed_pil_as_svg(to_rgba_image(sheet), 720, 228, "procedurally synthesized MD3E hit sparks 10x3"))

    # 2. hit_column (64x106)
    yy, xx = np.mgrid[0:106, 0:64]
    xw = np.exp(-((xx - 31.5) / 14.0) ** 2)
    yw = ((yy / 105.0) ** 1.45) * np.sin(np.clip(105.0 - yy, 0, 14) / 14.0 * (math.pi / 2))
    col_buf = np.zeros((106, 64, 4), dtype=np.float32)
    val = np.clip(xw * yw, 0.0, 1.0)
    col_buf[..., 0] = val * 0.95
    col_buf[..., 1] = val * 1.00
    col_buf[..., 2] = val * 0.62
    col_buf[..., 3] = val * 0.88
    write_sprite("hit_column", T.embed_pil_as_svg(to_rgba_image(col_buf), 64, 106, "procedurally synthesized hit light column"))

    # 3. hold_loop_sparks (600x500, 6x5 = 30 frames of 100x100)
    hsheet = np.zeros((500, 600, 4), dtype=np.float32)
    orbit_pts = [(i * 2 * math.pi / 12, 22 + (i % 3) * 8, 4.5 + (i % 2) * 2.5) for i in range(12)]
    for age in range(30):
        col, row = age % 6, age // 6
        cell = np.zeros((100, 100, 4), dtype=np.float32)
        t = age / 30.0
        for idx, (a0, base_r, sz) in enumerate(orbit_pts):
            phase = (t + idx / 12.0) % 1.0
            a = a0 + t * 2 * math.pi * 0.5
            r = base_r + 14.0 * phase
            fade = math.sin(phase * math.pi)
            c = gold if idx % 2 == 0 else white
            add_sparkle(cell, 50.0 + r * math.cos(a), 50.0 + r * math.sin(a), sz * (0.7 + 0.5 * fade), c, fade * 0.85)
        hsheet[row * 100:(row + 1) * 100, col * 100:(col + 1) * 100] = cell
    write_sprite("hold_loop_sparks", T.embed_pil_as_svg(to_rgba_image(hsheet), 600, 500, "procedurally synthesized hold loop sparks 6x5"))

    # 4. hold_loop_ring (180x180) & hold_loop_glow (120x120)
    defs_hr = (
        '<linearGradient id="hr" x1="0" y1="0" x2="1" y2="1">'
        f'<stop offset="0" stop-color="{T.PAL_GOLD["spec"]}" stop-opacity="0.95"/>'
        f'<stop offset="0.45" stop-color="{T.PAL_OPPONENT["light"]}" stop-opacity="0.7"/>'
        f'<stop offset="1" stop-color="{T.PAL_GOLD["core"]}" stop-opacity="0.1"/>'
        '</linearGradient>'
    )
    write_sprite("hold_loop_ring", T.svg_doc(180, 180, '<circle cx="90" cy="90" r="78" fill="none" stroke="url(#hr)" stroke-width="5"/>', defs_hr))

    defs_hg = (
        '<radialGradient id="hg" cx="0.5" cy="0.5" r="0.5">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.92"/>'
        f'<stop offset="0.4" stop-color="{T.PAL_OPPONENT["light"]}" stop-opacity="0.55"/>'
        f'<stop offset="1" stop-color="{T.PAL_OPPONENT["core"]}" stop-opacity="0"/>'
        '</radialGradient>'
    )
    write_sprite("hold_loop_glow", T.svg_doc(120, 120, '<circle cx="60" cy="60" r="58" fill="url(#hg)"/>', defs_hg))

    # 5. hold_tail_light_{red,blue} (130x130)
    for side, pal in [("red", T.PAL_LOCAL), ("blue", T.PAL_OPPONENT)]:
        defs_tl = (
            f'<radialGradient id="tg" cx="0.5" cy="0.5" r="0.5">'
            f'<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.95"/>'
            f'<stop offset="0.32" stop-color="{pal["light"]}" stop-opacity="0.72"/>'
            f'<stop offset="0.70" stop-color="{pal["core"]}" stop-opacity="0.22"/>'
            f'<stop offset="1" stop-color="{pal["core"]}" stop-opacity="0"/>'
            f'</radialGradient>'
        )
        body_tl = f'<circle cx="65" cy="65" r="60" fill="url(#tg)"/>\n  {T.four_point_star(65, 65, 34, 4.5, "#FFFFFF", 0.85)}'
        write_sprite(f"hold_tail_light_{side}", T.svg_doc(130, 130, body_tl, defs_tl))

    # 6. slide_sparks (640x144, 10x6 = 60 frames of 64x24)
    ssheet = np.zeros((144, 640, 4), dtype=np.float32)
    for pose in range(60):
        col, row = pose % 10, pose // 10
        cell = np.zeros((24, 64, 4), dtype=np.float32)
        t = pose / 60.0
        for i in range(5):
            phase = (t + i / 5.0) % 1.0
            px = 6.0 + 52.0 * phase
            py = 12.0 + 4.5 * math.sin(phase * 2 * math.pi + i)
            fade = math.sin(phase * math.pi)
            add_sparkle(cell, px, py, 4.5 + 2.0 * fade, gold if i % 2 == 0 else white, fade * 0.95)
        ssheet[row * 24:(row + 1) * 24, col * 64:(col + 1) * 64] = cell
    write_sprite("slide_sparks", T.embed_pil_as_svg(to_rgba_image(ssheet), 640, 144, "procedurally synthesized slide sparks 10x6"))

    # 7. slide_burst_orbit (448x128, 7x2 = 14 frames of 64x64)
    osheet = np.zeros((128, 448, 4), dtype=np.float32)
    for pose in range(14):
        col, row = pose % 7, pose // 7
        cell = np.zeros((64, 64, 4), dtype=np.float32)
        t = pose / 13.0
        r = 10.0 + 18.0 * t
        fade = (1.0 - t * 0.8) * min(1.0, (pose + 1) / 2.0)
        add_ring(cell, 32.0, 32.0, r, 2.2 * (1.0 - 0.35 * t), gold, fade * 0.95)
        add_ring(cell, 32.0, 32.0, r * 0.72, 1.3, white, fade * 0.55)
        osheet[row * 64:(row + 1) * 64, col * 64:(col + 1) * 64] = cell
    write_sprite("slide_burst_orbit", T.embed_pil_as_svg(to_rgba_image(osheet), 448, 128, "procedurally synthesized slide burst orbit 7x2"))

    # 8. slide_burst_embers (240x128, 6x2 = 12 frames of 40x64)
    esheet = np.zeros((128, 240, 4), dtype=np.float32)
    for pose in range(12):
        col, row = pose % 6, pose // 6
        cell = np.zeros((64, 40, 4), dtype=np.float32)
        t = pose / 11.0
        fade = 1.0 - t
        for i in range(6):
            px = 20.0 + 11.0 * math.sin(i * 1.9 + t * 3.0) * (0.4 + 0.6 * t)
            py = 56.0 - 44.0 * ((t + i * 0.12) % 1.0)
            add_sparkle(cell, px, py, 5.2 * (1.0 - 0.3 * t), gold if i % 2 == 0 else rose, fade * 0.92)
        esheet[row * 64:(row + 1) * 64, col * 40:(col + 1) * 40] = cell
    write_sprite("slide_burst_embers", T.embed_pil_as_svg(to_rgba_image(esheet), 240, 128, "procedurally synthesized slide burst embers 6x2"))

    # 9. slide_burst_flash (160x120), slide_burst_column (64x106), slide_burst_streaks (50x225)
    fbuf = np.zeros((120, 160, 4), dtype=np.float32)
    add_sparkle(fbuf, 80.0, 60.0, 52.0, gold, 0.95, aspect=0.20)
    add_sparkle(fbuf, 80.0, 60.0, 32.0, white, 0.95, aspect=0.18)
    write_sprite("slide_burst_flash", T.embed_pil_as_svg(to_rgba_image(fbuf), 160, 120, "procedurally synthesized slide burst flash"))

    cbuf = np.zeros((106, 64, 4), dtype=np.float32)
    cbuf[..., 0] = val * 1.00
    cbuf[..., 1] = val * 0.86
    cbuf[..., 2] = val * 0.40
    cbuf[..., 3] = val * 0.92
    write_sprite("slide_burst_column", T.embed_pil_as_svg(to_rgba_image(cbuf), 64, 106, "procedurally synthesized slide burst column"))

    sbuf = np.zeros((225, 50, 4), dtype=np.float32)
    yy2, xx2 = np.mgrid[0:225, 0:50]
    yfade = np.sin(yy2 / 224.0 * math.pi) ** 0.7
    streaks = np.zeros((225, 50), dtype=np.float32)
    for sx, amp in [(9, 0.55), (16, 0.85), (25, 1.0), (34, 0.85), (41, 0.55)]:
        streaks += amp * np.exp(-((xx2 - sx) / 1.5) ** 2)
    streaks = np.clip(streaks * yfade, 0.0, 1.0)
    sbuf[..., 0] = streaks * 1.00
    sbuf[..., 1] = streaks * 0.88
    sbuf[..., 2] = streaks * 0.45
    sbuf[..., 3] = streaks
    write_sprite("slide_burst_streaks", T.embed_pil_as_svg(to_rgba_image(sbuf), 50, 225, "procedurally synthesized slide burst streaks"))

    # 10. miss_sparks (784x224, 7x2 = 14 frames of 112x112)
    # Centered at y=56 so top/bottom half crops in damage.rs stay symmetric!
    msheet = np.zeros((224, 784, 4), dtype=np.float32)
    for pose in range(14):
        col, row = pose % 7, pose // 7
        cell = np.zeros((112, 112, 4), dtype=np.float32)
        t = pose / 13.0
        fade = (1.0 - t) ** 1.15
        for i in range(12):
            ang = i * 2 * math.pi / 12.0 + 0.15
            dist = 10.0 + 40.0 * (t ** 0.75)
            px = 56.0 + dist * math.cos(ang)
            py = 56.0 + dist * math.sin(ang)
            add_sparkle(cell, px, py, 6.0 * (1.0 - 0.35 * t), amethyst if i % 2 == 0 else gold, fade * 0.92)
        msheet[row * 112:(row + 1) * 112, col * 112:(col + 1) * 112] = cell
    write_sprite("miss_sparks", T.embed_pil_as_svg(to_rgba_image(msheet), 784, 224, "procedurally synthesized miss sparks 7x2"))

    # 11. miss_flare (180x180)
    mbuf = np.zeros((180, 180, 4), dtype=np.float32)
    add_ring(mbuf, 90.0, 90.0, 46.0, 6.0, amethyst, 0.75)
    add_sparkle(mbuf, 90.0, 90.0, 62.0, gold, 0.85, aspect=0.25)
    write_sprite("miss_flare", T.embed_pil_as_svg(to_rgba_image(mbuf), 180, 180, "procedurally synthesized miss flare"))

    # 12. damage_eff_{red,blue} (798x140) - bright near bottom edge y=140, fading upward
    for side, pal in [("red", T.PAL_LOCAL), ("blue", T.PAL_OPPONENT)]:
        defs_dmg = (
            f'<linearGradient id="dmg_y" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="{pal["core"]}" stop-opacity="0"/>'
            f'<stop offset="0.55" stop-color="{pal["rim"]}" stop-opacity="0.28"/>'
            f'<stop offset="0.88" stop-color="{pal["core"]}" stop-opacity="0.72"/>'
            f'<stop offset="1" stop-color="{pal["light"]}" stop-opacity="0.95"/>'
            f'</linearGradient>'
            '<linearGradient id="dmg_x" x1="0" y1="0" x2="1" y2="0">'
            '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.15"/>'
            '<stop offset="0.5" stop-color="#FFFFFF" stop-opacity="1"/>'
            '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0.15"/>'
            '</linearGradient>'
            '<mask id="dmg_m"><rect width="798" height="140" fill="url(#dmg_x)"/></mask>'
        )
        write_sprite(f"damage_eff_{side}", T.svg_doc(798, 140, '<rect width="798" height="140" fill="url(#dmg_y)" mask="url(#dmg_m)"/>', defs_dmg))


# ---------------------------------------------------------------------------
# 6. Playfield HUD Fonts (hud_digits, hud_labels, life_labels, danger_font)
# ---------------------------------------------------------------------------

def gen_hud_fonts() -> None:
    # hud_digits (840x424, 10x4 grid, cell=84x106: row0=red, row1=blue, row2=white, row3=gold)
    rows_pal = [
        ("r0", T.PAL_LOCAL["spec"], T.PAL_LOCAL["light"], T.PAL_LOCAL["core"], T.PAL_LOCAL["deep"]),
        ("r1", T.PAL_OPPONENT["spec"], T.PAL_OPPONENT["light"], T.PAL_OPPONENT["core"], T.PAL_OPPONENT["deep"]),
        ("r2", "#FFFFFF", "#F4F6FA", "#C4CBD8", "#2B3242"),
        ("r3", T.GOLD_98, T.PAL_GOLD["light"], T.PAL_GOLD["core"], T.GOLD_20),
    ]
    defs_parts = []
    text_parts = []
    for r_idx, (gid, c0, c1, c2, stroke_c) in enumerate(rows_pal):
        defs_parts.append(
            f'<linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="{c0}"/>'
            f'<stop offset="0.38" stop-color="{c1}"/>'
            f'<stop offset="0.62" stop-color="{c2}"/>'
            f'<stop offset="1" stop-color="{c0}"/>'
            f'</linearGradient>'
        )
        cy = r_idx * 106 + 53
        for d in range(10):
            cx = d * 84 + 42
            text_parts.append(
                f'<text x="{cx}" y="{cy + 30}" text-anchor="middle" '
                f'font-family=\'{T.SERIF_STACK}\' font-weight="bold" font-style="italic" font-size="88" '
                f'fill="url(#{gid})" stroke="{stroke_c}" stroke-width="5" stroke-linejoin="round" paint-order="stroke">{d}</text>'
            )
    write_sprite("hud_digits", T.svg_doc(840, 424, "\n  ".join(text_parts), "\n  ".join(defs_parts)))

    # hud_labels (384x48, 3x2 grid, cell=128x24)
    # 0=YOUR SCORE(red), 1=YOUR SCORE(blue), 2=RIVAL SCORE(red), 3=RIVAL SCORE(blue), 4=COMBO(white), 5=COMBO(gold)
    cells_hl = [
        (0, 0, "YOUR SCORE", T.PAL_LOCAL["light"], T.PAL_LOCAL["deep"], 14),
        (1, 0, "YOUR SCORE", T.PAL_OPPONENT["light"], T.PAL_OPPONENT["deep"], 14),
        (2, 0, "RIVAL SCORE", T.PAL_LOCAL["light"], T.PAL_LOCAL["deep"], 13.5),
        (0, 1, "RIVAL SCORE", T.PAL_OPPONENT["light"], T.PAL_OPPONENT["deep"], 13.5),
        (1, 1, "COMBO", "#FFFFFF", "#2B3242", 18),
        (2, 1, "COMBO", T.PAL_GOLD["light"], T.GOLD_20, 18),
    ]
    hl_parts = []
    for col, row, txt, fill_c, stroke_c, fsz in cells_hl:
        cx = col * 128 + 64
        cy = row * 24 + 17
        hl_parts.append(
            f'<text x="{cx}" y="{cy}" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
            f'font-size="{fsz}" letter-spacing="0.6" fill="{fill_c}" stroke="{stroke_c}" stroke-width="2.6" '
            f'paint-order="stroke">{txt}</text>'
        )
    write_sprite("hud_labels", T.svg_doc(384, 48, "\n  ".join(hl_parts)))

    # life_labels (400x14, 4x1 grid, cell=100x14)
    cells_ll = [
        (0, "YOUR HP", T.PAL_LOCAL["light"], T.PAL_LOCAL["deep"]),
        (1, "YOUR HP", T.PAL_OPPONENT["light"], T.PAL_OPPONENT["deep"]),
        (2, "RIVAL HP", T.PAL_LOCAL["light"], T.PAL_LOCAL["deep"]),
        (3, "RIVAL HP", T.PAL_OPPONENT["light"], T.PAL_OPPONENT["deep"]),
    ]
    ll_parts = []
    for col, txt, fill_c, stroke_c in cells_ll:
        cx = col * 100 + 50
        ll_parts.append(
            f'<text x="{cx}" y="11" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
            f'font-size="11.5" letter-spacing="0.5" fill="{fill_c}" stroke="{stroke_c}" stroke-width="2.0" '
            f'paint-order="stroke">{txt}</text>'
        )
    write_sprite("life_labels", T.svg_doc(400, 14, "\n  ".join(ll_parts)))

    # danger_font (304x52) - transparent background, calligraphic swash D + serif ANGER!
    defs_dg = (
        '<linearGradient id="dg" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFD4B8"/>'
        '<stop offset="0.38" stop-color="#FF5938"/>'
        '<stop offset="0.65" stop-color="#C71822"/>'
        '<stop offset="1" stop-color="#FF8C5A"/>'
        '</linearGradient>'
    )
    body_dg = f"""  <text x="152" y="40" text-anchor="middle" font-family='{T.SERIF_STACK}' font-weight="bold" font-style="italic"
    font-size="40" letter-spacing="3.2" fill="url(#dg)" stroke="#38080A" stroke-width="4.2" stroke-linejoin="round"
    paint-order="stroke">DANGER!</text>"""
    write_sprite("danger_font", T.svg_doc(304, 52, body_dg, defs_dg))


def main() -> int:
    SPRITES_DIR.mkdir(parents=True, exist_ok=True)
    # Notes
    gen_tap("tap_local", T.PAL_LOCAL, gold_ring=False)
    gen_tap("tap_opponent", T.PAL_OPPONENT, gold_ring=False)
    gen_tap("gold_local", T.PAL_LOCAL, gold_ring=True)
    gen_tap("gold_opponent", T.PAL_OPPONENT, gold_ring=True)
    gen_top_note("top_local", T.PAL_LOCAL)
    gen_top_note("top_opponent", T.PAL_OPPONENT)

    # Long holds
    gen_long_head("long_head_local", T.PAL_LOCAL, top=False)
    gen_long_head("long_head_opponent", T.PAL_OPPONENT, top=False)
    gen_long_head("long_head_top_local", T.PAL_LOCAL, top=True)
    gen_long_head("long_head_top_opponent", T.PAL_OPPONENT, top=True)
    gen_long_body("long_body_local", T.PAL_LOCAL)
    gen_long_body("long_body_opponent", T.PAL_OPPONENT)
    gen_long_body("long_body_top", T.PAL_TOP)
    gen_long_tail("long_tail_local", T.PAL_LOCAL, is_bg=False)
    gen_long_tail("long_tail_opponent", T.PAL_OPPONENT, is_bg=False)
    gen_long_tail("long_tail_top", T.PAL_TOP, is_bg=False)
    gen_long_tail("long_tail_bg_local", T.PAL_LOCAL, is_bg=True)
    gen_long_tail("long_tail_bg_opponent", T.PAL_OPPONENT, is_bg=True)
    gen_long_tail("long_tail_bg_top", T.PAL_TOP, is_bg=True)

    # Switch
    gen_switch_sprites()

    # Wide & Collection
    gen_wide("wide_big_local", 360, T.PAL_LOCAL)
    gen_wide("wide_big_opponent", 360, T.PAL_OPPONENT)
    gen_wide("wide_small_local", 240, T.PAL_LOCAL)
    gen_wide("wide_small_opponent", 240, T.PAL_OPPONENT)
    gen_collection_sprites()

    # Chain, Douji, Lines, Rings, Assist
    gen_chain("chain_local", T.PAL_LOCAL)
    gen_chain("chain_opponent", T.PAL_OPPONENT)
    gen_douji_sprites()
    gen_lines_and_rings()

    # VFX & HUD
    gen_vfx_sheets()
    gen_hud_fonts()
    print(f"Generated 83 sprites -> {SPRITES_DIR}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
