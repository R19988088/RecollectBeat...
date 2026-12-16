"""Shared v2 design tokens & primitives: Modern Flat x iOS 27 Liquid Glass x Smartisan OS.

Every hex constant mirrors DESIGN.md so playfield sprites, built-in lettering,
UI cards/controls, and launcher icons remain visually unified.
"""

from __future__ import annotations

import base64
import io
import math
from xml.sax.saxutils import escape

from PIL import Image

# ---------------------------------------------------------------------------
# Color Tokens (v2, synchronized with DESIGN.md)
# ---------------------------------------------------------------------------

# Smartisan Cotton / Ivory Paper surfaces
SURFACE_LOWEST = "#FFFDF9"
SURFACE_LOW = "#FBF8F1"
SURFACE = "#F4EFE3"
SURFACE_HIGH = "#EAE2D0"
SURFACE_HIGHEST = "#DDD3BC"

ON_SURFACE = "#262018"
ON_SURFACE_VARIANT = "#786A54"
INK_FOREST = "#2C4A2B"

# Brushed Champagne Gold (restrained, editorial)
GOLD_98 = "#FFFBF0"
GOLD_80 = "#E8D29B"
GOLD_60 = "#C7A65E"
GOLD_40 = "#94763B"
GOLD_20 = "#4A3A1B"

# Liquid Glass Action Gems
AMETHYST_90 = "#F5DBFF"
AMETHYST_70 = "#B866EB"
AMETHYST_60 = "#8A34C9"
AMETHYST_40 = "#6A23A3"
AMETHYST_20 = "#541B87"

SAPPHIRE_90 = "#D6EEFF"
SAPPHIRE_70 = "#4DA3F5"
SAPPHIRE_60 = "#2472D4"
SAPPHIRE_20 = "#14438A"

# Nocturne Sky (playfield & icon)
NOCTURNE_LIGHT = "#1D2440"
NOCTURNE_MID = "#151B32"
NOCTURNE_DARK = "#101528"
NOCTURNE_DEEP = "#0B0F1E"

# Playfield Flat-Glass Semantic Palettes
PAL_LOCAL = {
    "spec": "#FFE6F2",
    "light": "#FF70B0",
    "core": "#ED2B84",
    "rim": "#B81562",
    "deep": "#5C0A32",
}

PAL_OPPONENT = {
    "spec": "#E0F6FF",
    "light": "#62C8FF",
    "core": "#1894EC",
    "rim": "#0D64B8",
    "deep": "#072D61",
}

PAL_TOP = {
    "spec": "#E6FFE0",
    "light": "#6EE87C",
    "core": "#27BA50",
    "rim": "#147F32",
    "deep": "#0A4019",
}

PAL_GOLD = {
    "spec": "#FFF8D6",
    "light": "#FFD65C",
    "core": "#E8A620",
    "rim": "#9E690C",
    "deep": "#4F3304",
}

PAL_AMETHYST = {
    "spec": "#F4E0FF",
    "light": "#C478FF",
    "core": "#8C3CD6",
    "rim": "#551C8F",
    "deep": "#290C4A",
}

# Difficulty Gems (balanced clarity)
DIFF_PALETTES = {
    "b": {
        "name": "BASIC",
        "light": "#7FE092",
        "core": "#2E9E4C",
        "deep": "#18632D",
        "stroke": "#11451F",
        "text": "#1E7536",
    },
    "m": {
        "name": "MEDIUM",
        "light": "#FFD375",
        "core": "#DE8A1F",
        "deep": "#8C4E0B",
        "stroke": "#5C3105",
        "text": "#A85E0A",
    },
    "h": {
        "name": "HARD",
        "light": "#FF8E8E",
        "core": "#D93B40",
        "deep": "#85191F",
        "stroke": "#540E12",
        "text": "#B32227",
    },
    "wh": {
        "name": "HARD",
        "light": "#DCA8FF",
        "core": "#9342CC",
        "deep": "#521B80",
        "stroke": "#340F54",
        "text": "#7429AD",
    },
}

SERIF_STACK = 'DejaVu Serif, Georgia, "Times New Roman", serif'
CJK_SERIF_STACK = '"LXGW Neo ZhiSong", "Noto Serif CJK SC", "Noto Serif SC", "Noto Serif CJK JP", DejaVu Serif, serif'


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


def embed_pil_as_svg(img: Image.Image, width: int, height: int, comment: str,
                     fmt: str = "PNG", quality: int = 90) -> str:
    """Wrap a deterministic Pillow image in a fixed-size SVG."""
    buf = io.BytesIO()
    if fmt == "JPEG":
        img.convert("RGB").save(buf, format="JPEG", quality=quality, optimize=True)
        mime = "image/jpeg"
    else:
        img.save(buf, format="PNG", compress_level=9)
        mime = "image/png"
    b64 = base64.b64encode(buf.getvalue()).decode("ascii")
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}">\n'
        f"  <!-- {escape(comment)} -->\n"
        f'  <image width="{width}" height="{height}" href="data:{mime};base64,{b64}"/>\n'
        f"</svg>\n"
    )


def paper_defs(prefix: str = "rb") -> str:
    """Smartisan cotton paper + brushed champagne gold gradients."""
    return f"""  <linearGradient id="{prefix}_paper" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{SURFACE_LOWEST}"/>
    <stop offset="0.35" stop-color="{SURFACE_LOW}"/>
    <stop offset="1" stop-color="{SURFACE}"/>
  </linearGradient>
  <linearGradient id="{prefix}_paper_card" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{SURFACE_LOWEST}"/>
    <stop offset="1" stop-color="{SURFACE_LOW}"/>
  </linearGradient>
  <linearGradient id="{prefix}_gold_hair" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="{GOLD_80}"/>
    <stop offset="0.45" stop-color="{GOLD_60}"/>
    <stop offset="1" stop-color="{GOLD_40}"/>
  </linearGradient>
  <linearGradient id="{prefix}_gold_smooth" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{GOLD_98}"/>
    <stop offset="0.45" stop-color="{GOLD_80}"/>
    <stop offset="1" stop-color="{GOLD_60}"/>
  </linearGradient>"""


def fine_filigree_corner(x: float, y: float, sx: float = 1.0, sy: float = 1.0,
                         stroke: str = GOLD_60, accent: str = GOLD_80,
                         scale: float = 1.0) -> str:
    """Delicate Smartisan book-corner gold foil filigree (0.9px-1.1px)."""
    return (
        f'<g transform="translate({x:.2f} {y:.2f}) scale({sx * scale:.3f} {sy * scale:.3f})" '
        f'fill="none" stroke-linecap="round">'
        f'<path d="M 2 2 C 11 2, 18 5, 20.5 11.5 C 22.2 15.8, 18.8 19.2, 15.2 17.8 '
        f'C 12.6 16.8, 12.6 13.4, 15 12.4 C 16.6 11.8, 18 12.6, 17.8 14.0" '
        f'stroke="{stroke}" stroke-width="1.15"/>'
        f'<path d="M 21 9.5 C 26 10, 31 8, 35 4.5" stroke="{stroke}" stroke-width="0.95" opacity="0.85"/>'
        f'<path d="M 7.5 14 C 8 20.5, 6 26, 3.5 30" stroke="{stroke}" stroke-width="0.95" opacity="0.85"/>'
        f'<circle cx="2.5" cy="2.5" r="1.4" fill="{accent}" stroke="{stroke}" stroke-width="0.7"/>'
        f'</g>'
    )


def four_point_star(cx: float, cy: float, r_outer: float, r_inner: float | None = None,
                    fill: str = GOLD_98, opacity: float = 1.0, extra: str = "") -> str:
    ri = r_inner if r_inner is not None else r_outer * 0.22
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


def liquid_glass_orb(cx: float, cy: float, r: float, light: str, core: str, deep: str,
                     stroke: str, uid: str, bezel: bool = True) -> tuple[str, str]:
    """iOS 27 Liquid Glass orb: translucent core + 1px directional specular rim hairline."""
    defs = (
        f'<linearGradient id="{uid}_body" x1="0.18" y1="0.06" x2="0.82" y2="0.96">'
        f'<stop offset="0" stop-color="{light}"/>'
        f'<stop offset="0.52" stop-color="{core}"/>'
        f'<stop offset="1" stop-color="{deep}"/>'
        f'</linearGradient>'
        f'<radialGradient id="{uid}_inner" cx="0.35" cy="0.30" r="0.65">'
        f'<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.36"/>'
        f'<stop offset="0.55" stop-color="{light}" stop-opacity="0.12"/>'
        f'<stop offset="1" stop-color="{deep}" stop-opacity="0"/>'
        f'</radialGradient>'
        f'<linearGradient id="{uid}_rim" x1="0.15" y1="0.05" x2="0.85" y2="0.95">'
        f'<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.90"/>'
        f'<stop offset="0.40" stop-color="{light}" stop-opacity="0.35"/>'
        f'<stop offset="0.72" stop-color="{light}" stop-opacity="0.10"/>'
        f'<stop offset="1" stop-color="#FFFFFF" stop-opacity="0.52"/>'
        f'</linearGradient>'
        f'<linearGradient id="{uid}_gold" x1="0" y1="0" x2="1" y2="1">'
        f'<stop offset="0" stop-color="{GOLD_80}"/>'
        f'<stop offset="0.55" stop-color="{GOLD_60}"/>'
        f'<stop offset="1" stop-color="{GOLD_40}"/>'
        f'</linearGradient>'
    )
    parts: list[str] = []
    if bezel:
        # Subtle Smartisan chamfered gold collar (thin, not chunky)
        parts.append(
            f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{r:.2f}" '
            f'fill="url(#{uid}_gold)" stroke="{GOLD_40}" stroke-width="0.7"/>'
        )
        ir = r * 0.89
    else:
        ir = r
    parts.append(
        f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{ir:.2f}" '
        f'fill="url(#{uid}_body)" stroke="{stroke}" stroke-width="{max(0.6, r*0.025):.2f}"/>'
    )
    parts.append(
        f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{ir:.2f}" fill="url(#{uid}_inner)"/>'
    )
    # 1px Liquid Glass directional specular rim hairline (NO plastic oval!)
    parts.append(
        f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{ir - 1.0:.2f}" '
        f'fill="none" stroke="url(#{uid}_rim)" stroke-width="{max(1.0, r*0.055):.2f}"/>'
    )
    return defs, "\n".join(parts)


def original_r_emblem(cx: float, cy: float, scale: float = 1.0,
                      stroke: str = "#FFFFFF", opacity: float = 0.92) -> str:
    """Clean modern single-line calligraphic 'R' ribbon mark."""
    return (
        f'<g transform="translate({cx:.2f} {cy:.2f}) scale({scale:.3f})" opacity="{opacity:.2f}">'
        f'<path d="M -9.5 10.5 C -12.5 7.5, -11.5 -3.5, -4.5 -9.5 C 2.5 -14.5, 11.5 -12.5, 11.5 -5.8 '
        f'C 11.5 -0.2, 4.5 2.2, -2.0 2.2 C 2.5 5.2, 7.2 10.2, 11.2 11.4 '
        f'C 8.5 13.0, 4.2 12.0, 0.8 8.4 C -2.5 5.0, -4.4 2.2, -6.2 1.4 L -8.2 12.2" '
        f'fill="none" stroke="{stroke}" stroke-width="2.1" '
        f'stroke-linecap="round" stroke-linejoin="round"/>'
        f'<path d="M -4.2 -8.6 L -8.2 11.2" fill="none" stroke="#FFFFFF" '
        f'stroke-width="1.35" stroke-linecap="round" opacity="0.88"/>'
        f'</g>'
    )
