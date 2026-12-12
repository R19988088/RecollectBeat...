"""Shared MD3E x Reflesia design tokens and reusable SVG primitives.

Every hex constant here is the programmatic mirror of DESIGN.md so that
playfield sprites, built-in lettering/gauges, UI chrome, and game icons stay
visually unified across Web and Android.
"""

from __future__ import annotations

import base64
import io
import math
from xml.sax.saxutils import escape

from PIL import Image

# ---------------------------------------------------------------------------
# Color Tokens (synchronized with DESIGN.md)
# ---------------------------------------------------------------------------

SURFACE_LOWEST = "#FDF9EE"
SURFACE_LOW = "#F6EED8"
SURFACE = "#EFE2BE"
SURFACE_HIGH = "#E3D1A0"
SURFACE_HIGHEST = "#D2BC84"

ON_SURFACE = "#2E2012"
ON_SURFACE_VARIANT = "#6B5335"
INK_FOREST = "#27471C"

GOLD_98 = "#FFF9E6"
GOLD_80 = "#F5D98E"
GOLD_60 = "#C99B3B"
GOLD_40 = "#8C651D"
GOLD_20 = "#47300A"

AMETHYST_90 = "#F3CCFF"
AMETHYST_60 = "#A43CE0"
AMETHYST_40 = "#65199A"
AMETHYST_20 = "#330952"

SAPPHIRE_90 = "#B8E4FF"
SAPPHIRE_60 = "#2472D8"
SAPPHIRE_20 = "#0E3270"

NOCTURNE_LIGHT = "#1E264D"
NOCTURNE_MID = "#1A2142"
NOCTURNE_DARK = "#121730"
NOCTURNE_DEEP = "#0D1124"

# Playfield semantic palettes: (specular, light, core, rim, deep)
PAL_LOCAL = {
    "spec": "#FFE0F0",
    "light": "#FF78BA",
    "core": "#F22B8E",
    "rim": "#A60D5A",
    "deep": "#4A0428",
}

PAL_OPPONENT = {
    "spec": "#DCF7FF",
    "light": "#6BD2FF",
    "core": "#1898F0",
    "rim": "#0B56B3",
    "deep": "#052254",
}

PAL_TOP = {
    "spec": "#E0FFD9",
    "light": "#82F26B",
    "core": "#34C749",
    "rim": "#147824",
    "deep": "#083A12",
}

PAL_GOLD = {
    "spec": "#FFF8CF",
    "light": "#FFE066",
    "core": "#F2AE1C",
    "rim": "#9E6308",
    "deep": "#4D2C02",
}

PAL_AMETHYST = {
    "spec": "#F5DCFF",
    "light": "#CE7AFF",
    "core": "#8E34D6",
    "rim": "#4D1480",
    "deep": "#260745",
}

# Difficulty gem palettes
DIFF_PALETTES = {
    "b": {
        "name": "BASIC",
        "light": "#98F0A4",
        "core": "#2EA346",
        "deep": "#0E541E",
        "stroke": "#0A3D15",
        "text": "#176B2A",
    },
    "m": {
        "name": "MEDIUM",
        "light": "#FFE08A",
        "core": "#E38D1C",
        "deep": "#7D4204",
        "stroke": "#542A02",
        "text": "#A85D05",
    },
    "h": {
        "name": "HARD",
        "light": "#FFA3A3",
        "core": "#DC3538",
        "deep": "#7A1016",
        "stroke": "#4D080C",
        "text": "#B31D22",
    },
    "wh": {
        "name": "HARD",
        "light": "#EAB8FF",
        "core": "#9B3BD6",
        "deep": "#4A1073",
        "stroke": "#2E084A",
        "text": "#7922B0",
    },
}

SERIF_STACK = 'DejaVu Serif, Georgia, "Times New Roman", serif'
JP_SERIF_STACK = '"Noto Serif CJK JP", "Noto Serif JP", DejaVu Serif, serif'


def hex_to_rgb(hx: str) -> tuple[int, int, int]:
    hx = hx.lstrip("#")
    return int(hx[0:2], 16), int(hx[2:4], 16), int(hx[4:6], 16)


def svg_doc(width: int | float, height: int | float, body: str, defs: str = "") -> str:
    defs_block = f"<defs>\n{defs}\n</defs>\n" if defs.strip() else ""
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}">\n'
        f"{defs_block}{body}\n</svg>\n"
    )


def embed_pil_as_svg(img: Image.Image, width: int, height: int, comment: str) -> str:
    """Wrap a deterministic RGBA/RGB Pillow image in a fixed-size SVG."""
    buf = io.BytesIO()
    img.save(buf, format="PNG", compress_level=9)
    b64 = base64.b64encode(buf.getvalue()).decode("ascii")
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}">\n'
        f"  <!-- {escape(comment)} -->\n"
        f'  <image width="{width}" height="{height}" href="data:image/png;base64,{b64}"/>\n'
        f"</svg>\n"
    )


def parchment_defs(prefix: str = "rb") -> str:
    return f"""  <linearGradient id="{prefix}_parchment" x1="0" y1="0" x2="0.15" y2="1">
    <stop offset="0" stop-color="{SURFACE_LOWEST}"/>
    <stop offset="0.38" stop-color="{SURFACE_LOW}"/>
    <stop offset="1" stop-color="{SURFACE}"/>
  </linearGradient>
  <linearGradient id="{prefix}_parchment_card" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{SURFACE_LOWEST}"/>
    <stop offset="0.55" stop-color="{SURFACE_LOW}"/>
    <stop offset="1" stop-color="{SURFACE_HIGH}"/>
  </linearGradient>
  <linearGradient id="{prefix}_gold_rim" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="{GOLD_98}"/>
    <stop offset="0.28" stop-color="{GOLD_80}"/>
    <stop offset="0.56" stop-color="{GOLD_40}"/>
    <stop offset="0.82" stop-color="{GOLD_80}"/>
    <stop offset="1" stop-color="{GOLD_40}"/>
  </linearGradient>
  <linearGradient id="{prefix}_gold_metal" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{GOLD_98}"/>
    <stop offset="0.24" stop-color="{GOLD_80}"/>
    <stop offset="0.49" stop-color="{GOLD_60}"/>
    <stop offset="0.52" stop-color="{GOLD_40}"/>
    <stop offset="0.84" stop-color="{GOLD_80}"/>
    <stop offset="1" stop-color="{GOLD_40}"/>
  </linearGradient>"""


def scroll_corner_group(x: float, y: float, sx: float = 1.0, sy: float = 1.0,
                        stroke: str = GOLD_40, accent: str = GOLD_80,
                        scale: float = 1.0) -> str:
    """Reflesia-inspired tapered filigree botanical corner flourish."""
    return (
        f'<g transform="translate({x:.2f} {y:.2f}) scale({sx * scale:.3f} {sy * scale:.3f})">'
        # Tapered outer sweep + inner curl
        f'<path d="M 1 1 C 10 0.5, 19 3.5, 23 11 C 25.5 15.8, 21.8 21, 16.8 19.6 '
        f'C 13.4 18.6, 12.6 14.5, 15.2 12.6 C 17.4 11.1, 20 12.2, 20 14.4 '
        f'C 18.4 13.5, 16.5 14.2, 16.8 16 C 17.2 18, 20.5 17.6, 21 14 '
        f'C 21.8 8.2, 14.2 3.4, 3.2 2.8 Z" fill="{stroke}" stroke="none"/>'
        f'<path d="M 2 2 C 11 1.5, 19 4.5, 22.2 11.2" fill="none" stroke="{accent}" '
        f'stroke-width="0.9" stroke-linecap="round" opacity="0.85"/>'
        f'<path d="M 23.5 9 C 29 9.8, 34 7.8, 37.5 4.2" fill="none" stroke="{stroke}" '
        f'stroke-width="1.2" stroke-linecap="round"/>'
        f'<path d="M 7.5 14.5 C 8.5 21.5, 6.2 27.5, 3.2 31.5" fill="none" stroke="{stroke}" '
        f'stroke-width="1.1" stroke-linecap="round" opacity="0.88"/>'
        f'<circle cx="2.5" cy="2.5" r="2.1" fill="{accent}" stroke="{stroke}" stroke-width="0.8"/>'
        f'<circle cx="38" cy="4" r="1.1" fill="{accent}"/>'
        f'</g>'
    )


def four_point_star(cx: float, cy: float, r_outer: float, r_inner: float | None = None,
                    fill: str = GOLD_98, opacity: float = 1.0, extra: str = "") -> str:
    """MD3E crisp 4-point sparkle star path."""
    ri = r_inner if r_inner is not None else r_outer * 0.24
    pts = [
        (cx, cy - r_outer),
        (cx + ri, cy - ri),
        (cx + r_outer, cy),
        (cx + ri, cy + ri),
        (cx, cy + r_outer),
        (cx - ri, cy + ri),
        (cx - r_outer, cy),
        (cx - ri, cy - ri),
    ]
    d = (
        f"M {pts[0][0]:.2f} {pts[0][1]:.2f} "
        + " ".join(f"L {px:.2f} {py:.2f}" for px, py in pts[1:])
        + " Z"
    )
    op = f' opacity="{opacity:.3f}"' if opacity < 1.0 else ""
    return f'<path d="{d}" fill="{fill}"{op} {extra}/>'


def gem_orb_svg(cx: float, cy: float, r: float, light: str, core: str, deep: str,
                stroke: str, uid: str, rim_light: str = GOLD_98, rim_mid: str = GOLD_60,
                rim_dark: str = GOLD_40, bezel: bool = True) -> tuple[str, str]:
    """Return (defs, body) for an expressive Reflesia-style glass orb in a gold bezel."""
    defs = (
        f'<radialGradient id="{uid}_gem" cx="0.36" cy="0.28" r="0.72">'
        f'<stop offset="0" stop-color="#FFFFFF"/>'
        f'<stop offset="0.16" stop-color="{light}"/>'
        f'<stop offset="0.58" stop-color="{core}"/>'
        f'<stop offset="0.92" stop-color="{deep}"/>'
        f'<stop offset="1" stop-color="{stroke}"/>'
        f'</radialGradient>'
        f'<linearGradient id="{uid}_bezel" x1="0" y1="0" x2="0.8" y2="1">'
        f'<stop offset="0" stop-color="{rim_light}"/>'
        f'<stop offset="0.35" stop-color="{rim_mid}"/>'
        f'<stop offset="0.7" stop-color="{rim_dark}"/>'
        f'<stop offset="1" stop-color="{rim_mid}"/>'
        f'</linearGradient>'
        f'<linearGradient id="{uid}_gloss" x1="0" y1="0" x2="0" y2="1">'
        f'<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.88"/>'
        f'<stop offset="1" stop-color="#FFFFFF" stop-opacity="0.0"/>'
        f'</linearGradient>'
    )
    parts: list[str] = []
    if bezel:
        parts.append(
            f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{r:.2f}" '
            f'fill="url(#{uid}_bezel)" stroke="{GOLD_20}" stroke-width="{max(0.8, r*0.04):.2f}"/>'
        )
        inner_r = r * 0.84
    else:
        inner_r = r
    parts.append(
        f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{inner_r:.2f}" '
        f'fill="url(#{uid}_gem)" stroke="{stroke}" stroke-width="{max(0.7, r*0.035):.2f}"/>'
    )
    # Inner rim glow
    parts.append(
        f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{inner_r * 0.86:.2f}" '
        f'fill="none" stroke="{light}" stroke-width="{max(0.7, r*0.03):.2f}" opacity="0.48"/>'
    )
    # Top specular crescent
    gx, gy = cx, cy - inner_r * 0.44
    rx, ry = inner_r * 0.60, inner_r * 0.30
    parts.append(
        f'<ellipse cx="{gx:.2f}" cy="{gy:.2f}" rx="{rx:.2f}" ry="{ry:.2f}" '
        f'fill="url(#{uid}_gloss)"/>'
    )
    # Crisp catchlight dot
    parts.append(
        f'<ellipse cx="{cx - inner_r * 0.32:.2f}" cy="{cy - inner_r * 0.38:.2f}" '
        f'rx="{inner_r * 0.16:.2f}" ry="{inner_r * 0.10:.2f}" '
        f'transform="rotate(-28 {cx - inner_r * 0.32:.2f} {cy - inner_r * 0.38:.2f})" '
        f'fill="#FFFFFF" opacity="0.92"/>'
    )
    # Bottom bounce light
    parts.append(
        f'<path d="M {cx - inner_r * 0.56:.2f} {cy + inner_r * 0.52:.2f} '
        f'A {inner_r * 0.72:.2f} {inner_r * 0.72:.2f} 0 0 0 '
        f'{cx + inner_r * 0.56:.2f} {cy + inner_r * 0.52:.2f}" '
        f'fill="none" stroke="{light}" stroke-width="{max(1.0, r*0.06):.2f}" '
        f'stroke-linecap="round" opacity="0.55"/>'
    )
    return defs, "\n".join(parts)


def original_r_emblem(cx: float, cy: float, scale: float = 1.0,
                      fill: str = "#FFFFFF", stroke: str = "#FFFFFF",
                      opacity: float = 0.95) -> str:
    """Original calligraphic 'R' ribbon mark authored for RecollectBeat notes."""
    # Designed in a 40x40 centered coordinate frame around (0, 0).
    return (
        f'<g transform="translate({cx:.2f} {cy:.2f}) scale({scale:.3f})" opacity="{opacity:.2f}">'
        # Outer flowing calligraphic loop
        f'<path d="M -11 11 C -15 8, -14 -4, -6 -11 C 2 -17, 13 -15, 13 -7 '
        f'C 13 -1, 5 2, -2 2 C 3 5, 8 11, 13 12 C 10 14, 5 13, 1 9 '
        f'C -3 5, -5 2, -7 1 L -9 13 C -10 15, -13 14, -11 11 Z" '
        f'fill="{fill}" fill-opacity="0.22" stroke="{stroke}" stroke-width="2.1" '
        f'stroke-linecap="round" stroke-linejoin="round"/>'
        # Inner stem flourish
        f'<path d="M -4 -10 L -9 12 M -6 -6 C 1 -12, 9 -11, 9 -6 C 9 -2, 2 0, -4 0" '
        f'fill="none" stroke="#FFFFFF" stroke-width="1.3" stroke-linecap="round" opacity="0.9"/>'
        f'</g>'
    )


def arc_points(cx: float, cy: float, r: float, a0_deg: float, a1_deg: float) -> tuple[float, float, float, float]:
    a0 = math.radians(a0_deg)
    a1 = math.radians(a1_deg)
    return (
        cx + r * math.cos(a0),
        cy + r * math.sin(a0),
        cx + r * math.cos(a1),
        cy + r * math.sin(a1),
    )
