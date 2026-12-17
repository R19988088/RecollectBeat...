#!/usr/bin/env python3
"""Generate all 210 non-atlas UI skin SVGs under viewer/www/ui/ (v2).

v2 Aesthetic: Modern Flat (85%) x iOS 27 Liquid Glass x Smartisan OS Paper &
Champagne Foil (15%), preserving every exact pixel viewBox and layout slot.
"""

from __future__ import annotations

import base64
import io
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts/art"))

import tokens as T  # noqa: E402

UI_DIR = REPO / "viewer/www/ui"


def write_ui(name: str, content: str) -> None:
    (UI_DIR / f"{name}.svg").write_text(content, encoding="utf-8", newline="\n")


# ---------------------------------------------------------------------------
# 1. Select Background (768x1360) — Atmospheric Wallpaper Highland Valley
# ---------------------------------------------------------------------------

def _fbm_2d(h: int, w: int, seed: int, octaves: tuple[tuple[int, int, float], ...]) -> np.ndarray:
    """Fast deterministic multi-octave smooth value noise in [0, 1]."""
    rng = np.random.default_rng(seed)
    acc = np.zeros((h, w), dtype=np.float32)
    amp_sum = 0.0
    for gh, gw, amp in octaves:
        grid = rng.random((gh, gw), dtype=np.float32)
        im = Image.fromarray((grid * 255.0).astype(np.uint8), "L").resize((w, h), Image.BICUBIC)
        acc += (np.asarray(im, dtype=np.float32) / 255.0) * amp
        amp_sum += amp
    return np.clip(acc / max(1e-6, amp_sum), 0.0, 1.0)


def gen_bg_select() -> None:
    # Synthesize at 384x680 for silky organic fBm, apply subtle depth blur, upscale cleanly.
    w, h = 384, 680
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    u = xx / (w - 1.0)
    v = yy / (h - 1.0)

    noise_a = _fbm_2d(h, w, 42, ((5, 3, 0.50), (11, 7, 0.28), (24, 15, 0.14), (48, 30, 0.08)))
    noise_b = _fbm_2d(h, w, 99, ((7, 4, 0.55), (17, 10, 0.30), (36, 22, 0.15)))

    # 1. Atmospheric Sky Gradient + warm off-center sunlight glow
    sky_top = np.array([29, 60, 128], dtype=np.float32)
    sky_mid = np.array([92, 146, 212], dtype=np.float32)
    sky_hor = np.array([220, 232, 244], dtype=np.float32)
    t_sky = np.clip(v / 0.54, 0.0, 1.0)
    sky = np.where(
        t_sky[..., None] < 0.55,
        sky_top * (1 - t_sky[..., None] / 0.55) + sky_mid * (t_sky[..., None] / 0.55),
        sky_mid * (1 - (t_sky[..., None] - 0.55) / 0.45) + sky_hor * ((t_sky[..., None] - 0.55) / 0.45),
    )
    sun_d = np.hypot((u - 0.74) * 1.0, (v - 0.29) * 1.45)
    sun_glow = np.exp(-((sun_d / 0.34) ** 2))
    sky = sky * (1.0 - 0.45 * sun_glow[..., None]) + np.array([255, 248, 226]) * (0.45 * sun_glow[..., None])

    # 2. Soft Volumetric Cumulus Bank
    ridge_cloud = 0.40 - 0.055 * np.sin(u * 9.0 + 0.6) - 0.035 * np.cos(u * 17.0) - 0.06 * (noise_a - 0.5)
    cloud_density = np.clip((v - ridge_cloud) / 0.045, 0.0, 1.0) * np.clip((0.55 - v) / 0.07, 0.0, 1.0)
    # High wispy clouds
    cirrus = np.clip((noise_b - 0.56) * 2.8, 0.0, 1.0) * np.exp(-(((v - 0.16) / 0.07) ** 2)) * 0.55
    cloud_mask = np.clip(cloud_density * (0.78 + 0.22 * noise_a) + cirrus, 0.0, 1.0)
    cloud_lit = np.array([254, 252, 246], dtype=np.float32)
    cloud_shade = np.array([186, 204, 228], dtype=np.float32)
    shade_t = np.clip((v - ridge_cloud) / 0.11, 0.0, 1.0) * 0.55 + (1.0 - noise_b) * 0.25
    cloud_col = cloud_lit * (1.0 - shade_t[..., None]) + cloud_shade * shade_t[..., None]
    canvas = sky * (1.0 - cloud_mask[..., None]) + cloud_col * cloud_mask[..., None]

    # 3. Mountain Layers with Aerial Perspective Haze
    # Distant misty alpine range
    m_far_y = 0.44 - 0.055 * np.abs(np.sin(u * 6.8 + 0.4)) - 0.03 * np.sin(u * 15.0) - 0.02 * (noise_a - 0.5)
    m_far_mask = np.clip((v - m_far_y) / 0.005, 0.0, 1.0)
    m_far_col = np.array([154, 174, 202], dtype=np.float32) + 18.0 * (1.0 - np.clip((v - m_far_y) / 0.12, 0.0, 1.0))[..., None]
    canvas = canvas * (1.0 - m_far_mask[..., None]) + m_far_col * m_far_mask[..., None]

    # Iconic right peak + left shoulder
    peak_r = 0.55 - 0.21 * np.exp(-(((u - 0.82) / 0.16) ** 2)) - 0.06 * np.exp(-(((u - 0.65) / 0.09) ** 2))
    peak_l = 0.55 - 0.13 * np.exp(-(((u - 0.14) / 0.13) ** 2))
    m_near_y = np.minimum(peak_r, peak_l) - 0.025 * (noise_b - 0.5)
    m_near_mask = np.clip((v - m_near_y) / 0.004, 0.0, 1.0)
    # Sunlit left-facing slopes vs cool slate-blue right-facing slopes
    slope_dx = np.gradient(m_near_y, axis=1)
    lit_face = np.clip(0.55 - slope_dx * 95.0, 0.0, 1.0)
    snow_cap = np.clip((0.44 - m_near_y) / 0.07 + (noise_a - 0.5) * 0.4, 0.0, 1.0)
    rock_lit = np.array([196, 206, 218], dtype=np.float32)
    rock_shade = np.array([98, 118, 146], dtype=np.float32)
    snow_col = np.array([244, 247, 252], dtype=np.float32)
    m_near_col = rock_shade * (1.0 - lit_face[..., None]) + rock_lit * lit_face[..., None]
    m_near_col = m_near_col * (1.0 - 0.72 * snow_cap[..., None]) + snow_col * (0.72 * snow_cap[..., None])
    # Atmospheric haze toward valley floor
    haze = np.clip((v - m_near_y) / 0.18, 0.0, 1.0) * 0.22
    m_near_col = m_near_col * (1.0 - haze[..., None]) + sky_hor * haze[..., None]
    canvas = canvas * (1.0 - m_near_mask[..., None]) + m_near_col * m_near_mask[..., None]

    # 4. Layered Highland Green Valley Slopes
    hill1_y = 0.505 + 0.035 * np.sin(u * 4.2 + 0.7) + 0.014 * (noise_a - 0.5)
    hill1_m = np.clip((v - hill1_y) / 0.005, 0.0, 1.0)
    hill1_c = (
        np.array([118, 158, 86], dtype=np.float32) * (1.0 - np.clip((v - hill1_y) / 0.15, 0.0, 1.0)[..., None])
        + np.array([76, 114, 54], dtype=np.float32) * np.clip((v - hill1_y) / 0.15, 0.0, 1.0)[..., None]
    )
    canvas = canvas * (1.0 - hill1_m[..., None]) + hill1_c * hill1_m[..., None]

    hill2_y = 0.565 - 0.025 * np.cos(u * 5.2 - 0.4) + 0.016 * (noise_b - 0.5)
    hill2_m = np.clip((v - hill2_y) / 0.005, 0.0, 1.0)
    grass_var = (noise_a - 0.5) * 24.0 + (noise_b - 0.5) * 14.0
    meadow_base = (
        np.array([108, 148, 72], dtype=np.float32) * (1.0 - np.clip((v - hill2_y) / 0.44, 0.0, 1.0)[..., None])
        + np.array([42, 68, 28], dtype=np.float32) * np.clip((v - hill2_y) / 0.44, 0.0, 1.0)[..., None]
    )
    meadow_base = np.clip(meadow_base + grass_var[..., None], 0.0, 255.0)
    canvas = canvas * (1.0 - hill2_m[..., None]) + meadow_base * hill2_m[..., None]

    # 5. Subtle Rocky Valley Terraces on Left & Right
    rock_l = np.clip(((0.24 - u - (v - 0.62) * 0.35 + (noise_a - 0.5) * 0.06) / 0.015), 0.0, 1.0) * \
             np.clip((v - (0.57 + u * 0.18)) / 0.01, 0.0, 1.0) * np.clip((0.72 - v) / 0.04, 0.0, 1.0)
    rock_r = np.clip(((u - 0.76 - (v - 0.62) * 0.35 + (noise_b - 0.5) * 0.06) / 0.015), 0.0, 1.0) * \
             np.clip((v - (0.55 + (1.0 - u) * 0.18)) / 0.01, 0.0, 1.0) * np.clip((0.72 - v) / 0.04, 0.0, 1.0)
    rock_m = np.clip(rock_l + rock_r, 0.0, 1.0) * 0.85
    rock_c = np.array([138, 116, 84], dtype=np.float32) + (noise_a[..., None] - 0.5) * 32.0
    canvas = canvas * (1.0 - rock_m[..., None]) + rock_c * rock_m[..., None]

    # 6. Winding Sunlit Footpath from Valley Saddle (v=0.575) to Foreground (v=1.0)
    t_path = np.clip((v - 0.57) / 0.43, 0.0, 1.0)
    path_cx = 0.52 + 0.14 * np.sin(t_path * 3.1) - 0.07 * t_path
    path_hw = 0.005 + 0.105 * (t_path ** 1.55)
    path_d = np.abs(u - path_cx) / np.maximum(1e-4, path_hw)
    path_m = np.clip((1.0 - path_d) / 0.16, 0.0, 1.0) * np.clip((v - 0.57) / 0.02, 0.0, 1.0)
    path_col = (
        np.array([230, 212, 168], dtype=np.float32) * (1.0 - t_path[..., None] * 0.68)
        + np.array([112, 92, 58], dtype=np.float32) * (t_path[..., None] * 0.68)
        + (noise_b[..., None] - 0.5) * 18.0
    )
    canvas = canvas * (1.0 - path_m[..., None]) + np.clip(path_col, 0.0, 255.0) * path_m[..., None]

    # Soft vignette & gentle wallpaper depth-of-field blur
    vig = np.clip((v - 0.72) / 0.28, 0.0, 1.0) * 0.32
    canvas = canvas * (1.0 - vig[..., None]) + np.array([16, 22, 18], dtype=np.float32) * vig[..., None]

    im = Image.fromarray(np.clip(canvas, 0, 255).astype(np.uint8), "RGB")
    im = im.filter(ImageFilter.GaussianBlur(radius=0.9))
    im = im.resize((768, 1360), Image.BICUBIC)

    buf = io.BytesIO()
    im.save(buf, format="JPEG", quality=88, optimize=True)
    b64 = base64.b64encode(buf.getvalue()).decode("ascii")
    svg = (
        '<svg xmlns="http://www.w3.org/2000/svg" width="768" height="1360" viewBox="0 0 768 1360">\n'
        '  <!-- Procedurally synthesized atmospheric highland pastoral wallpaper (v2) -->\n'
        f'  <image width="768" height="1360" href="data:image/jpeg;base64,{b64}"/>\n'
        f'  {T.four_point_star(140, 155, 4.5, 1.1, T.GOLD_98, 0.45)}\n'
        f'  {T.four_point_star(610, 215, 5.2, 1.2, "#FFFFFF", 0.55)}\n'
        '</svg>\n'
    )
    write_ui("bg_select", svg)


# ---------------------------------------------------------------------------
# 2. Smartisan Cotton Paper Panels & Song Cards
# ---------------------------------------------------------------------------

def gen_main_base() -> None:
    defs = T.paper_defs("mb")
    body = f"""  <!-- Smartisan Cotton Paper reliquary card -->
  <rect x="3" y="3" width="746" height="264" rx="14" fill="url(#mb_paper)" stroke="{T.GOLD_60}" stroke-width="1.3"/>
  <rect x="4" y="4" width="744" height="262" rx="13" fill="none" stroke="#FFFFFF" stroke-width="0.9" opacity="0.82"/>

  <!-- Left cover debossed tray (x=16..260, y=13..257) -->
  <rect x="16" y="13" width="244" height="244" rx="10" fill="{T.SURFACE_HIGH}" fill-opacity="0.55" stroke="{T.SURFACE_HIGHEST}" stroke-width="1.0"/>
  <rect x="20" y="17" width="236" height="236" rx="8" fill="{T.SURFACE_LOWEST}" fill-opacity="0.78"/>

  <!-- Middle info column: debossed flat slots -->
  <rect x="265" y="25" width="219" height="21" rx="5" fill="{T.SURFACE_LOWEST}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>
  <text x="273" y="39" font-family='{T.SERIF_STACK}' font-size="10" font-weight="bold" letter-spacing="0.4" fill="{T.ON_SURFACE_VARIANT}">BPM</text>
  <line x1="306" y1="29" x2="306" y2="42" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>

  <text x="268" y="61" font-family='{T.SERIF_STACK}' font-size="9" font-weight="bold" letter-spacing="0.6" fill="{T.ON_SURFACE_VARIANT}">MUSIC</text>
  <rect x="265" y="65" width="219" height="29" rx="6" fill="{T.SURFACE_LOWEST}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>

  <text x="268" y="109" font-family='{T.SERIF_STACK}' font-size="9" font-weight="bold" letter-spacing="0.6" fill="{T.ON_SURFACE_VARIANT}">ARTIST</text>
  <rect x="265" y="113" width="219" height="29" rx="6" fill="{T.SURFACE_LOWEST}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>

  <text x="268" y="157" font-family='{T.SERIF_STACK}' font-size="9" font-weight="bold" letter-spacing="0.6" fill="{T.ON_SURFACE_VARIANT}">DIFFICULTY</text>
  <rect x="265" y="161" width="219" height="83" rx="8" fill="{T.SURFACE_LOWEST}" fill-opacity="0.72" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>
  <line x1="274" y1="194" x2="475" y2="194" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.8"/>

  <!-- Hairline divider & subtle right arcs -->
  <line x1="496" y1="24" x2="496" y2="246" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>
  <path d="M 526 36 Q 618 20 710 36" fill="none" stroke="{T.GOLD_60}" stroke-width="0.85" opacity="0.42"/>
  <path d="M 536 234 Q 618 248 700 234" fill="none" stroke="{T.GOLD_60}" stroke-width="0.85" opacity="0.35"/>

  <!-- Restrained brushed-gold corner foil filigree -->
  {T.fine_filigree_corner(5, 5, 1, 1, T.GOLD_60, T.GOLD_80, 0.95)}
  {T.fine_filigree_corner(747, 5, -1, 1, T.GOLD_60, T.GOLD_80, 0.95)}
  {T.fine_filigree_corner(5, 265, 1, -1, T.GOLD_60, T.GOLD_80, 0.95)}
  {T.fine_filigree_corner(747, 265, -1, -1, T.GOLD_60, T.GOLD_80, 0.95)}"""
    write_ui("main_base", T.svg_doc(752, 270, body, defs))


def gen_card_bases() -> None:
    for fam, pal in T.DIFF_PALETTES.items():
        gem_defs, gem_body = T.liquid_glass_orb(14.5, 14, 8.2, pal["light"], pal["core"], pal["deep"], pal["stroke"], f"cb_{fam}", bezel=True)
        defs = T.paper_defs(f"cb_{fam}") + "\n" + gem_defs + f"""
  <linearGradient id="cb_{fam}_jacket" x1="0" y1="0" x2="0.4" y2="1">
    <stop offset="0" stop-color="{pal['light']}"/><stop offset="0.52" stop-color="{pal['core']}"/><stop offset="1" stop-color="{pal['deep']}"/>
  </linearGradient>
  <linearGradient id="cb_{fam}_rim" x1="0.1" y1="0.05" x2="0.9" y2="0.95">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.68"/>
    <stop offset="0.45" stop-color="#FFFFFF" stop-opacity="0.12"/>
    <stop offset="1" stop-color="#FFFFFF" stop-opacity="0.32"/>
  </linearGradient>"""
        body = f"""  <rect x="4" y="4" width="314" height="144" rx="10" fill="url(#cb_{fam}_paper_card)" stroke="{T.GOLD_60}" stroke-width="1.15"/>
  <rect x="5" y="5" width="312" height="142" rx="9" fill="none" stroke="#FFFFFF" stroke-width="0.8" opacity="0.82"/>

  <!-- Left Liquid Glass jacket plate (x=17..140, y=16..139) -->
  <rect x="17" y="16" width="123" height="123" rx="6" fill="url(#cb_{fam}_jacket)" stroke="{pal['stroke']}" stroke-width="1.0"/>
  <rect x="18" y="17" width="121" height="121" rx="5" fill="none" stroke="url(#cb_{fam}_rim)" stroke-width="1.1"/>

  <!-- Debossed flat slots (aligned to SelectScreen 0.444 / 0.158 & 0.362) -->
  <text x="145" y="20" font-family='{T.SERIF_STACK}' font-size="8.5" font-weight="bold" letter-spacing="0.4" fill="{T.ON_SURFACE_VARIANT}">MUSIC</text>
  <rect x="143" y="24" width="150" height="19" rx="4.5" fill="{T.SURFACE_LOWEST}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.85"/>

  <text x="145" y="51" font-family='{T.SERIF_STACK}' font-size="8.5" font-weight="bold" letter-spacing="0.4" fill="{T.ON_SURFACE_VARIANT}">ARTIST</text>
  <rect x="143" y="55" width="150" height="19" rx="4.5" fill="{T.SURFACE_LOWEST}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.85"/>

  <text x="145" y="117" font-family='{T.SERIF_STACK}' font-size="8" font-weight="bold" letter-spacing="0.4" fill="{T.ON_SURFACE_VARIANT}">DIFFICULTY</text>
  <line x1="143" y1="121" x2="232" y2="121" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.85"/>
  <text x="145" y="137" font-family='{T.SERIF_STACK}' font-size="14" font-weight="bold" fill="{pal['text']}">{pal['name']}</text>
  <rect x="237" y="86" width="56" height="53" rx="7" fill="{T.SURFACE_LOWEST}" fill-opacity="0.78" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.85"/>

  {T.fine_filigree_corner(316, 6, -1, 1, T.GOLD_60, T.GOLD_80, 0.78)}
  {T.fine_filigree_corner(6, 146, 1, -1, T.GOLD_60, T.GOLD_80, 0.78)}
  {T.fine_filigree_corner(316, 146, -1, -1, T.GOLD_60, T.GOLD_80, 0.78)}
  {gem_body}"""
        write_ui(f"card_base_{fam}", T.svg_doc(322, 152, body, defs))

    # card_base_light (326x156) - crisp gold hairline glow
    defs_cl = f"""  <linearGradient id="gold_glow" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="{T.GOLD_98}"/><stop offset="0.45" stop-color="{T.PAL_GOLD['light']}"/><stop offset="1" stop-color="{T.GOLD_98}"/>
  </linearGradient>"""
    body_cl = f"""  <rect x="6" y="6" width="314" height="144" rx="11" fill="none" stroke="url(#gold_glow)" stroke-width="2.8" opacity="0.88"/>
  <rect x="8.5" y="8.5" width="309" height="139" rx="9" fill="none" stroke="#FFFFFF" stroke-width="0.9" opacity="0.70"/>
  {T.four_point_star(16, 16, 7.5, 1.8, T.GOLD_98, 0.95)}
  {T.four_point_star(310, 140, 7.5, 1.8, T.GOLD_98, 0.95)}"""
    write_ui("card_base_light", T.svg_doc(326, 156, body_cl, defs_cl))

    # card_base_sdw (330x160) - soft Smartisan elevation shadow
    body_sdw = f"""  <rect x="4" y="6" width="322" height="150" rx="13" fill="{T.ON_SURFACE}" opacity="0.10"/>
  <rect x="7" y="8" width="316" height="146" rx="11" fill="{T.ON_SURFACE}" opacity="0.16"/>
  <rect x="9" y="10" width="312" height="142" rx="10" fill="{T.ON_SURFACE}" opacity="0.24"/>"""
    write_ui("card_base_sdw", T.svg_doc(330, 160, body_sdw))

    # card_select (318x160) - Clean flat Amethyst focus ring
    defs_cs = f"""  <linearGradient id="ame_bar" x1="0" y1="0" x2="1" y2="0">
    <stop offset="0" stop-color="{T.AMETHYST_40}"/><stop offset="0.5" stop-color="{T.AMETHYST_70}"/><stop offset="1" stop-color="{T.AMETHYST_40}"/>
  </linearGradient>"""
    body_cs = f"""  <rect x="2" y="2" width="314" height="156" rx="11" fill="{T.AMETHYST_60}" fill-opacity="0.10" stroke="{T.AMETHYST_70}" stroke-width="1.8"/>
  <rect x="2" y="2" width="314" height="5" rx="2.5" fill="url(#ame_bar)"/>
  <rect x="2" y="153" width="314" height="5" rx="2.5" fill="url(#ame_bar)"/>"""
    write_ui("card_select", T.svg_doc(318, 160, body_cs, defs_cs))

    defs_e0 = (
        f'<linearGradient id="trail"><stop offset="0" stop-color="{T.AMETHYST_90}" stop-opacity="0"/>'
        f'<stop offset="0.5" stop-color="{T.AMETHYST_90}" stop-opacity="0.65"/><stop offset="1" stop-color="#FFFFFF"/></linearGradient>'
    )
    write_ui("card_select_eff_00", T.svg_doc(50, 4, '<rect width="50" height="4" rx="2" fill="url(#trail)"/>', defs_e0))
    defs_e1 = (
        f'<linearGradient id="lbar"><stop offset="0" stop-color="{T.AMETHYST_40}"/>'
        f'<stop offset="0.5" stop-color="{T.AMETHYST_90}"/><stop offset="1" stop-color="{T.AMETHYST_40}"/></linearGradient>'
    )
    write_ui("card_select_eff_01", T.svg_doc(316, 4, '<rect x="1" width="314" height="4" rx="2" fill="url(#lbar)"/>', defs_e1))


# ---------------------------------------------------------------------------
# 3. Liquid Glass Orbs, Select Bracket, Titles, Plates, Empty Jackets
# ---------------------------------------------------------------------------

def gen_difficulty_and_jackets() -> None:
    for fam, pal in T.DIFF_PALETTES.items():
        for prefix, sz in [("main_dif_base", 58), ("card_dif_base", 52)]:
            r = sz * 0.45
            d_defs, d_body = T.liquid_glass_orb(sz / 2, sz / 2, r, pal["light"], pal["core"], pal["deep"], pal["stroke"], f"{prefix}_{fam}", bezel=True)
            write_ui(f"{prefix}_{fam}", T.svg_doc(sz, sz, d_body, d_defs))

        write_ui(
            f"main_dif_{fam}",
            T.svg_doc(
                92, 16,
                f'<text x="46" y="12.5" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' '
                f'font-size="13" font-weight="bold" letter-spacing="0.5" fill="{pal["text"]}">{pal["name"]}</text>',
            ),
        )
        write_ui(
            f"main_dif_title_{fam}",
            T.svg_doc(
                50, 24,
                f'<text x="25" y="16" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' '
                f'font-size="11" font-weight="bold" fill="#FFFFFF" stroke="{pal["stroke"]}" '
                f'stroke-width="2.0" stroke-linejoin="round" paint-order="stroke">{pal["name"]}</text>',
            ),
        )

        mj_defs = f"""  <linearGradient id="plate_{fam}" x1="0" y1="0" x2="0.3" y2="1">
    <stop offset="0" stop-color="{pal['light']}"/><stop offset="0.52" stop-color="{pal['core']}"/><stop offset="1" stop-color="{pal['deep']}"/>
  </linearGradient>"""
        mj_body = (
            f'<rect x="1" y="1" width="216" height="216" rx="8" fill="url(#plate_{fam})" stroke="{pal["stroke"]}" stroke-width="1.2"/>'
            '<rect x="3" y="3" width="212" height="212" rx="6.5" fill="none" stroke="#FFFFFF" stroke-width="0.9" opacity="0.45"/>'
        )
        write_ui(f"main_mj_base_{fam}", T.svg_doc(218, 218, mj_body, mj_defs))

    # main_dif_select (78x62) - delicate brushed-gold bracket
    defs_ds = T.paper_defs("mds")
    wing = (
        f'<path d="M 22 10 C 12 11, 7 20, 7 31 C 7 42, 12 51, 22 52" fill="none" stroke="{T.GOLD_60}" stroke-width="1.6" stroke-linecap="round"/>'
        f'<path d="M 16 16 C 11 13, 12 7, 17 7" fill="none" stroke="{T.GOLD_80}" stroke-width="1.2" stroke-linecap="round"/>'
        f'<path d="M 16 46 C 11 49, 12 55, 17 55" fill="none" stroke="{T.GOLD_80}" stroke-width="1.2" stroke-linecap="round"/>'
        f'{T.four_point_star(7, 31, 3.8, 1.0, T.GOLD_98, 0.92)}'
    )
    write_ui("main_dif_select", T.svg_doc(78, 62, f'<g>{wing}</g>\n  <g transform="translate(78 0) scale(-1 1)">{wing}</g>', defs_ds))

    # mj_none (212x212) & mjs_none (120x120)
    for name, sz in [("mj_none", 212), ("mjs_none", 120)]:
        sc = sz / 212.0
        defs_n = T.paper_defs(name) + f"""
  <linearGradient id="{name}_leaf" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="#76C252"/><stop offset="1" stop-color="{T.INK_FOREST}"/>
  </linearGradient>"""
        body_n = f"""  <rect width="{sz}" height="{sz}" rx="{6 * sc:.1f}" fill="url(#{name}_paper)"/>
  <rect x="{3 * sc:.2f}" y="{3 * sc:.2f}" width="{sz - 6 * sc:.2f}" height="{sz - 6 * sc:.2f}" rx="{4 * sc:.1f}" fill="none" stroke="{T.SURFACE_HIGHEST}" stroke-width="{1.1 * sc:.2f}"/>
  <g transform="translate({sz / 2:.1f} {sz / 2:.1f}) scale({sc:.5f})" fill="none" stroke-linecap="round">
    <circle r="56" stroke="{T.GOLD_60}" stroke-width="1.8" opacity="0.72"/>
    <circle r="44" stroke="{T.GOLD_80}" stroke-width="1.0" opacity="0.62"/>
    <path d="M 0 -56 C 32 -44, 44 -8, 32 22 C 22 44, -8 52, -28 36 C -45 24, -44 -2, -26 -12 C -14 -19, 2 -14, 4 0"
          stroke="{T.GOLD_60}" stroke-width="2.0" opacity="0.85"/>
    <g fill="url(#{name}_leaf)" opacity="0.82">
      <path d="M 40 -52 C 58 -66, 78 -64, 88 -50 C 74 -48, 62 -40, 56 -26 C 48 -34, 42 -44, 40 -52 Z"/>
      <path d="M -46 42 C -60 56, -60 74, -46 84 C -40 70, -28 62, -14 60 C -24 52, -36 46, -46 42 Z"/>
    </g>
    {T.four_point_star(0, 0, 11, 2.8, T.GOLD_60, 0.85)}
  </g>"""
        write_ui(name, T.svg_doc(sz, sz, body_n, defs_n))

    defs_st = f"""  <radialGradient id="st_halo" cx="0.5" cy="0.5" r="0.5">
    <stop offset="0" stop-color="#FFFFFF"/><stop offset="0.5" stop-color="{T.PAL_GOLD['light']}" stop-opacity="0.65"/><stop offset="1" stop-color="{T.PAL_GOLD['core']}" stop-opacity="0"/>
  </radialGradient>"""
    write_ui("clear_star", T.svg_doc(22, 22,
        '<circle cx="11" cy="11" r="10" fill="url(#st_halo)"/>\n  ' + T.four_point_star(11, 11, 9.2, 2.0, "#FFFFFF", 0.98), defs_st))


# ---------------------------------------------------------------------------
# 4. iOS 27 Liquid Glass Pill Buttons & Toggles
# ---------------------------------------------------------------------------

def gen_buttons() -> None:
    def liquid_glass_pill(name: str, w: int, h: int, c_light: str, c_core: str, c_deep: str, rim_c: str) -> None:
        cy = h / 2
        defs = T.paper_defs(name) + f"""
  <linearGradient id="{name}_glass" x1="0.1" y1="0" x2="0.9" y2="1">
    <stop offset="0" stop-color="{c_light}"/>
    <stop offset="0.52" stop-color="{c_core}"/>
    <stop offset="1" stop-color="{c_deep}"/>
  </linearGradient>
  <linearGradient id="{name}_rim" x1="0.15" y1="0" x2="0.85" y2="1">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.92"/>
    <stop offset="0.4" stop-color="{rim_c}" stop-opacity="0.45"/>
    <stop offset="0.75" stop-color="{rim_c}" stop-opacity="0.15"/>
    <stop offset="1" stop-color="#FFFFFF" stop-opacity="0.55"/>
  </linearGradient>"""
        wing_l = (
            f'<path d="M 32 14 C 14 14, 6 24, 6 {cy:.1f} C 6 {h - 24:.1f}, 14 {h - 14:.1f}, 32 {h - 14:.1f}" '
            f'fill="none" stroke="{T.GOLD_60}" stroke-width="1.6" stroke-linecap="round"/>'
            f'<path d="M 22 18 C 14 17, 13 10, 19 8 M 22 {h - 18:.1f} C 14 {h - 17:.1f}, 13 {h - 10:.1f}, 19 {h - 8:.1f}" '
            f'fill="none" stroke="{T.GOLD_80}" stroke-width="1.15" stroke-linecap="round"/>'
        )
        r_pill = (h - 22) / 2
        body = f"""  <g>{wing_l}</g>
  <g transform="translate({w} 0) scale(-1 1)">{wing_l}</g>
  <rect x="21" y="9" width="{w - 42}" height="{h - 18}" rx="{(h - 18) / 2:.1f}" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_60}" stroke-width="1.1"/>
  <rect x="24" y="11" width="{w - 48}" height="{h - 22}" rx="{r_pill:.1f}" fill="url(#{name}_glass)"/>
  <rect x="25" y="12" width="{w - 50}" height="{h - 24}" rx="{r_pill - 1:.1f}" fill="none" stroke="url(#{name}_rim)" stroke-width="1.2"/>"""
        write_ui(name, T.svg_doc(w, h, body, defs))

    liquid_glass_pill("main_decide_bt_base", 230, 80, T.AMETHYST_70, T.AMETHYST_60, T.AMETHYST_20, T.AMETHYST_90)
    liquid_glass_pill("select_close_bt", 224, 74, T.SAPPHIRE_70, T.SAPPHIRE_60, T.SAPPHIRE_20, T.SAPPHIRE_90)

    change_buttons = [
        # index, asset suffix, label, font stack, font size, horizontal scale
        (0, "", "切至技巧系数", T.CJK_SERIF_STACK, 11, 0.92),
        (1, "", "切至等级", T.CJK_SERIF_STACK, 11, 0.92),
        (0, "_en", "Switch to Skill Rate", T.SERIF_STACK, 9, 0.92),
        (1, "_en", "Switch to Level", T.SERIF_STACK, 9, 0.92),
        (0, "_ja", "スキルレート表示に切替", T.CJK_SERIF_STACK, 8.5, 0.92),
        (1, "_ja", "レベル表示に切替", T.CJK_SERIF_STACK, 8.5, 0.92),
    ]
    for idx, suffix, label, font_stack, font_size, scale_x in change_buttons:
        uid = f"mcb{idx}{suffix}"
        defs_cb = T.paper_defs(uid)
        body_cb = f"""  <rect x="0.8" y="0.8" width="100.4" height="18.4" rx="9.2" fill="url(#{uid}_paper_card)" stroke="{T.GOLD_60}" stroke-width="0.95"/>
  <rect x="1.8" y="1.8" width="98.4" height="16.4" rx="8.2" fill="none" stroke="#FFFFFF" stroke-width="0.7" opacity="0.85"/>
  <g transform="translate(51 10.2) scale({scale_x} 1) translate(-51 -10.2)">
    <text x="51" y="10.4" text-anchor="middle" dominant-baseline="central" font-family='{font_stack}' font-weight="bold" font-size="{font_size}"
      fill="{T.AMETHYST_40}">{label}</text>
  </g>"""
        write_ui(f"main_change_bt_{idx:02d}{suffix}", T.svg_doc(102, 20, body_cb, defs_cb))


# ---------------------------------------------------------------------------
# 5. Result Screen Suite — Smartisan Editorial Paper
# ---------------------------------------------------------------------------

def gen_result_suite() -> None:
    defs_rb = T.paper_defs("rb")
    row_bands = "".join(
        f'<rect x="20" y="{336 + i * 29}" width="336" height="29" fill="{T.SURFACE_LOWEST}" fill-opacity="{0.75 if i % 2 == 0 else 0.15}"/>'
        for i in range(9)
    )
    row_lines = "".join(
        f'<line x1="20" y1="{365 + i * 29}" x2="356" y2="{365 + i * 29}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.75"/>'
        for i in range(8)
    )
    body_rb = f"""  <rect x="3" y="3" width="370" height="630" rx="14" fill="url(#rb_paper)" stroke="{T.GOLD_60}" stroke-width="1.3"/>
  <rect x="4.5" y="4.5" width="367" height="627" rx="12.5" fill="none" stroke="#FFFFFF" stroke-width="0.85" opacity="0.82"/>

  <text x="193" y="122" font-family='{T.SERIF_STACK}' font-size="10.5" font-weight="bold" letter-spacing="0.4" fill="{T.ON_SURFACE_VARIANT}">RANK</text>
  <rect x="190" y="126" width="166" height="76" rx="7" fill="{T.SURFACE_LOWEST}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>

  <text x="193" y="219" font-family='{T.SERIF_STACK}' font-size="10.5" font-weight="bold" letter-spacing="0.4" fill="{T.ON_SURFACE_VARIANT}">SHOP &amp; NAME</text>
  <rect x="190" y="223" width="166" height="78" rx="7" fill="{T.SURFACE_LOWEST}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>
  <line x1="196" y1="262" x2="350" y2="262" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.8"/>

  <rect x="18" y="310" width="340" height="298" rx="9" fill="{T.SURFACE_LOW}" stroke="{T.SURFACE_HIGHEST}" stroke-width="1.0"/>
  {row_bands}
  {row_lines}

  <g font-family='{T.SERIF_STACK}' font-weight="bold" font-size="18">
    <text x="28" y="358" fill="{T.PAL_LOCAL['rim']}">SCORE</text>
    <text x="28" y="416" fill="{T.PAL_GOLD['rim']}">GREAT</text>
    <text x="28" y="445" fill="#B53824">GOOD</text>
    <text x="28" y="474" fill="{T.PAL_OPPONENT['rim']}">KEEP</text>
    <text x="28" y="503" fill="{T.PAL_AMETHYST['rim']}">MISS</text>
    <text x="28" y="561" fill="{T.INK_FOREST}">MAX COMBO</text>
    <text x="28" y="589" font-size="13.5" fill="{T.ON_SURFACE_VARIANT}">ACHIEVEMENT RATE</text>
  </g>
  <g font-family='{T.SERIF_STACK}' font-weight="bold" font-size="17" fill="{T.ON_SURFACE}">
    <text x="307" y="531">/</text><text x="270" y="560">/</text>
    <text x="307" y="589">.</text><text x="333" y="589">%</text>
  </g>

  {T.fine_filigree_corner(5, 5, 1, 1, T.GOLD_60, T.GOLD_80, 0.9)}
  {T.fine_filigree_corner(371, 5, -1, 1, T.GOLD_60, T.GOLD_80, 0.9)}
  {T.fine_filigree_corner(5, 631, 1, -1, T.GOLD_60, T.GOLD_80, 0.9)}
  {T.fine_filigree_corner(371, 631, -1, -1, T.GOLD_60, T.GOLD_80, 0.9)}"""
    write_ui("result_base", T.svg_doc(376, 636, body_rb, defs_rb))

    g_p, b_p = T.liquid_glass_orb(50, 98, 10, T.PAL_LOCAL["light"], T.PAL_LOCAL["core"], T.PAL_LOCAL["deep"], T.PAL_LOCAL["rim"], "rb01_p")
    g_b, b_b = T.liquid_glass_orb(50, 127, 10, T.PAL_OPPONENT["light"], T.PAL_OPPONENT["core"], T.PAL_OPPONENT["deep"], T.PAL_OPPONENT["rim"], "rb01_b")
    defs_01 = T.paper_defs("rb01") + "\n" + g_p + "\n" + g_b + f"""
  <linearGradient id="rb01_inlay" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#786348"/><stop offset="1" stop-color="#564530"/>
  </linearGradient>"""
    body_01 = f"""  <rect x="4" y="4" width="368" height="240" rx="14" fill="url(#rb01_paper)" stroke="{T.GOLD_60}" stroke-width="1.3"/>
  <rect x="5.5" y="5.5" width="365" height="237" rx="12.5" fill="none" stroke="#FFFFFF" stroke-width="0.85" opacity="0.82"/>
  <g fill="url(#rb01_inlay)" stroke="{T.GOLD_60}" stroke-width="0.9">
    <rect x="21" y="20" width="334" height="28" rx="9"/>
    <rect x="21" y="51" width="334" height="24" rx="7"/>
    <rect x="21" y="158" width="334" height="31" rx="8"/>
    <rect x="21" y="191" width="334" height="31" rx="8"/>
  </g>
  <rect x="32" y="81" width="162" height="63" rx="6" fill="{T.SURFACE_LOWEST}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>
  <line x1="36" y1="112.5" x2="190" y2="112.5" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.8"/>
  <rect x="198" y="102" width="146" height="42" rx="6" fill="{T.SURFACE_LOWEST}" stroke="{T.SURFACE_HIGHEST}" stroke-width="0.9"/>
  {b_p}
  {b_b}
  <g font-family='{T.SERIF_STACK}' font-weight="bold" fill="{T.GOLD_98}">
    <text x="188" y="40" text-anchor="middle" font-size="19">JUST COLLECTION</text>
    <text x="188" y="67.5" text-anchor="middle" font-size="13">Aim for JUST on every object!</text>
    <text x="30" y="180" font-size="17">SKILL POINTS</text>
    <text x="30" y="212" font-size="14.5">TOTAL SKILL POINTS</text>
  </g>
  <g fill="{T.ON_SURFACE_VARIANT}" font-family='{T.SERIF_STACK}' font-weight="bold">
    <text x="206" y="97" font-size="12">TOTAL</text>
    <path d="m 136 90 -7 17 m 7 13 -7 17 m 157 -15 -7 17" stroke="{T.ON_SURFACE_VARIANT}" stroke-width="1.6"/>
  </g>
  {T.fine_filigree_corner(5, 5, 1, 1, T.GOLD_60, T.GOLD_80, 0.85)}
  {T.fine_filigree_corner(371, 5, -1, 1, T.GOLD_60, T.GOLD_80, 0.85)}
  {T.fine_filigree_corner(5, 243, 1, -1, T.GOLD_60, T.GOLD_80, 0.85)}
  {T.fine_filigree_corner(371, 243, -1, -1, T.GOLD_60, T.GOLD_80, 0.85)}"""
    write_ui("result_base_01", T.svg_doc(376, 248, body_01, defs_01))

    for who, label in [("you", "YOU"), ("rival", "RIVAL")]:
        for side, pal in [("red", T.PAL_LOCAL), ("blue", T.PAL_OPPONENT)]:
            defs_b = f"""  <linearGradient id="face_{who}_{side}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{pal['core']}"/><stop offset="1" stop-color="{pal['deep']}"/>
  </linearGradient>"""
            body_b = f"""  <rect x="4" y="6" width="342" height="27" rx="13.5" fill="url(#face_{who}_{side})" stroke="{T.GOLD_60}" stroke-width="1.1"/>
  <rect x="5" y="7" width="340" height="25" rx="12.5" fill="none" stroke="#FFFFFF" stroke-width="0.8" opacity="0.45"/>
  {T.four_point_star(22, 19.5, 4.0, 1.0, T.GOLD_98, 0.9)}
  {T.four_point_star(328, 19.5, 4.0, 1.0, T.GOLD_98, 0.9)}
  <text x="175" y="25" text-anchor="middle" font-family='{T.SERIF_STACK}' font-weight="bold" font-size="17.5" letter-spacing="2.2"
    fill="{T.GOLD_98}">{label}</text>"""
            write_ui(f"result_{who}_{side}", T.svg_doc(350, 39, body_b, defs_b))

    for name, c_init, rest, c0, c1, stroke_c in [
        ("result_title_clear", "C", "LEAR", "#ECFFE0", T.PAL_TOP["core"], "#124220"),
        ("result_title_failed", "F", "AILED", "#EEF4FF", "#6882E0", "#1E2252"),
    ]:
        defs_t = f"""  <linearGradient id="en" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#FFFFFF"/><stop offset="0.35" stop-color="{c0}"/><stop offset="1" stop-color="{c1}"/>
  </linearGradient>"""
        body_t = f"""  <g font-family='{T.SERIF_STACK}' font-weight="bold">
    <text x="10" y="78" font-size="84" font-style="italic" fill="url(#en)" stroke="{stroke_c}" stroke-width="2.4" stroke-linejoin="round" paint-order="stroke">{c_init}</text>
    <text x="68" y="76" font-size="48" letter-spacing="-1.5" fill="url(#en)" stroke="{stroke_c}" stroke-width="2.0" stroke-linejoin="round" paint-order="stroke">{rest}</text>
  </g>"""
        write_ui(name, T.svg_doc(230, 94, body_t, defs_t))

    defs_rec = T.paper_defs("rec")
    write_ui("record_word", T.svg_doc(132, 24,
        f'<text x="66" y="18" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
        f'font-size="15.5" letter-spacing="0.6" fill="url(#rec_gold_smooth)" stroke="{T.GOLD_40}" '
        f'stroke-width="1.5" paint-order="stroke">NEW RECORD</text>', defs_rec))

    ranks = [
        ("C", "#F6E8FF", "#9A62D6", "#45246B"),
        ("B", "#E6F6FF", "#4E9FE8", "#184678"),
        ("A", "#E8FFE6", "#3EBE5C", "#135222"),
        ("AA", T.GOLD_98, "#E3AE36", "#6E4D12"),
        ("AAA", "#FFF8DE", "#F2A818", "#7A4806"),
        ("AAA+", "#FFEBF6", "#EB4B9C", "#78144B"),
        ("S", "#FFFBF0", "#FF78B8", "#731444"),
    ]
    for idx, (txt, c0, c1, c2) in enumerate(ranks):
        defs_rl = f"""  <linearGradient id="rk" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#FFFFFF"/><stop offset="0.30" stop-color="{c0}"/><stop offset="1" stop-color="{c1}"/>
  </linearGradient>"""
        fsz = 58 if len(txt) <= 2 else (44 if len(txt) == 3 else 36)
        write_ui(f"result_rank_l_{idx:02d}", T.svg_doc(140, 70,
            f'<text x="70" y="54" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" font-style="italic" '
            f'font-size="{fsz}" fill="url(#rk)" stroke="{c2}" stroke-width="2.0" stroke-linejoin="round" paint-order="stroke">{txt}</text>', defs_rl))
        fsz_s = 16 if len(txt) <= 2 else (13.5 if len(txt) == 3 else 11.5)
        write_ui(f"match_card_rank_{idx:02d}", T.svg_doc(38, 20,
            f'<text x="19" y="15" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" font-style="italic" '
            f'font-size="{fsz_s}" fill="url(#rk)" stroke="{c2}" stroke-width="1.4" stroke-linejoin="round" paint-order="stroke">{txt}</text>', defs_rl))

    defs_mcr = T.paper_defs("mcr")
    body_mcr = f"""  <rect x="1" y="1" width="90" height="22" rx="6" fill="url(#mcr_paper_card)" stroke="{T.GOLD_60}" stroke-width="1.0"/>
  <text x="10" y="15.5" font-family='{T.SERIF_STACK}' font-weight="bold" font-size="9" fill="{T.ON_SURFACE_VARIANT}">RANK</text>"""
    write_ui("match_card_rank_base", T.svg_doc(92, 24, body_mcr, defs_mcr))


# ---------------------------------------------------------------------------
# 6. Smartisan Precision Geometric Character Emblem Cards & Frame
# ---------------------------------------------------------------------------

def gen_characards() -> None:
    for name, pal, sky_top, sky_bot in [
        ("characard_s_000", T.PAL_LOCAL, "#FBF2F6", "#8F2248"),
        ("characard_s_008", T.PAL_OPPONENT, "#F0F6FC", "#1B467C"),
    ]:
        defs = f"""  <linearGradient id="sky" x1="0" y1="0" x2="0.4" y2="1">
    <stop offset="0" stop-color="{sky_top}"/><stop offset="0.55" stop-color="{pal['light']}" stop-opacity="0.48"/><stop offset="1" stop-color="{sky_bot}"/>
  </linearGradient>
  <linearGradient id="gem" x1="0" y1="0" x2="0.8" y2="1">
    <stop offset="0" stop-color="{pal['light']}"/><stop offset="0.55" stop-color="{pal['core']}"/><stop offset="1" stop-color="{pal['deep']}"/>
  </linearGradient>
  <g id="wing" stroke-linejoin="round">
    <path fill="url(#gem)" stroke="#FFFFFF" stroke-width="0.9" d="M 80 136 Q 58 70 14 44 Q 18 74 33 91 L 15 80 Q 28 106 49 119 L 25 111 Q 40 134 68 142 Z"/>
    <path fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_60}" stroke-width="0.8" d="M 78 134 Q 58 95 24 68 Q 29 80 43 94 L 34 93 L 52 115 L 43 112 Q 60 131 78 134 Z"/>
  </g>"""
        body = f"""  <rect width="160" height="230" fill="url(#sky)"/>
  <g fill="none" stroke="{T.GOLD_98}">
    <circle cx="80" cy="100" r="52" stroke-width="1.0" opacity="0.65"/>
    <circle cx="80" cy="100" r="42" stroke-width="0.7" opacity="0.45"/>
    <path d="M 80 28 V 172 M 12 100 H 148" stroke-width="0.7" opacity="0.35"/>
  </g>
  <use href="#wing"/><use href="#wing" transform="translate(160 0) scale(-1 1)"/>
  <path d="M 52 214 L 70 156 L 80 124 L 90 156 L 108 214 L 80 196 Z" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_60}" stroke-width="0.9"/>
  <path d="M 80 76 L 95 104 L 80 132 L 65 104 Z" fill="url(#gem)" stroke="{T.GOLD_98}" stroke-width="1.5"/>
  {T.four_point_star(80, 104, 11, 2.5, "#FFFFFF", 0.95)}
  <path d="M 10 34 V 10 H 34 M 126 10 H 150 V 34 M 10 196 V 220 H 34 M 126 220 H 150 V 196" fill="none" stroke="{T.GOLD_98}" stroke-width="1.2"/>"""
        write_ui(name, T.svg_doc(160, 230, body, defs))

    body_fw = f"""  <rect x="2" y="2" width="174" height="254" rx="8" fill="none" stroke="{T.GOLD_60}" stroke-width="1.6"/>
  <rect x="4.5" y="4.5" width="169" height="249" rx="6" fill="none" stroke="{T.GOLD_80}" stroke-width="0.8"/>
  {T.fine_filigree_corner(4, 4, 1, 1, T.GOLD_60, T.GOLD_80, 0.7)}
  {T.fine_filigree_corner(174, 4, -1, 1, T.GOLD_60, T.GOLD_80, 0.7)}
  {T.fine_filigree_corner(4, 254, 1, -1, T.GOLD_60, T.GOLD_80, 0.7)}
  {T.fine_filigree_corner(174, 254, -1, -1, T.GOLD_60, T.GOLD_80, 0.7)}"""
    write_ui("friend_card_waku_00", T.svg_doc(178, 258, body_fw))


# ---------------------------------------------------------------------------
# 7. Crisp Editorial Level & Skill-Rate Digits (144 files)
# ---------------------------------------------------------------------------

def gen_digit_glyphs() -> None:
    for fam, pal in T.DIFF_PALETTES.items():
        for i in range(16):
            txt = str(i + 1)
            sx = 0.80 if len(txt) == 1 else 0.78
            fsz = 31 if len(txt) == 1 else 28
            body = (
                f'<g transform="translate(18 0) scale({sx} 1) translate(-18 0)">'
                f'<text x="18" y="26.5" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
                f'font-style="italic" font-size="{fsz}" fill="#FFFFFF" stroke="{pal["stroke"]}" '
                f'stroke-width="2.4" stroke-linejoin="round" paint-order="stroke">{txt}</text>'
                f'</g>'
            )
            write_ui(f"main_difas_{fam}_{i:02d}", T.svg_doc(36, 32, body))

        for i in range(10):
            body_a = (
                f'<g transform="translate(18 0) scale(0.82 1) translate(-18 0)">'
                f'<text x="18" y="26.5" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
                f'font-style="italic" font-size="30" fill="#FFFFFF" stroke="{pal["stroke"]}" '
                f'stroke-width="2.4" stroke-linejoin="round" paint-order="stroke">{i}</text>'
                f'</g>'
            )
            write_ui(f"main_skillas_a_{fam}_{i:02d}", T.svg_doc(36, 32, body_a))

            body_b = (
                f'<g transform="translate(10 0) scale(0.76 1) translate(-10 0)">'
                f'<text x="10" y="24.5" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
                f'font-style="italic" font-size="22" fill="#FFFFFF" stroke="{pal["stroke"]}" '
                f'stroke-width="2.0" stroke-linejoin="round" paint-order="stroke">{i}</text>'
                f'</g>'
            )
            write_ui(f"main_skillas_b_{fam}_{i:02d}", T.svg_doc(20, 32, body_b))


def main() -> int:
    UI_DIR.mkdir(parents=True, exist_ok=True)
    gen_bg_select()
    gen_main_base()
    gen_card_bases()
    gen_difficulty_and_jackets()
    gen_buttons()
    gen_result_suite()
    gen_characards()
    gen_digit_glyphs()
    count = len([p for p in UI_DIR.glob("*.svg") if p.stem != "atlas"])
    print(f"Generated {count} v2 UI SVGs -> {UI_DIR}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
