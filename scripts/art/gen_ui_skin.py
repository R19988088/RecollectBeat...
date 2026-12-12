#!/usr/bin/env python3
"""Generate all 211 non-atlas UI skin SVGs under viewer/www/ui/.

Implements the MD3E x Reflesia Parchment Reliquary & Highland Pastoral aesthetic
defined in DESIGN.md and scripts/art/tokens.py, preserving exact pixel viewBoxes
and slot alignment contracts for both Android Compose and Web Viewer.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts/art"))

import tokens as T  # noqa: E402

UI_DIR = REPO / "viewer/www/ui"


def write_ui(name: str, content: str) -> None:
    (UI_DIR / f"{name}.svg").write_text(content, encoding="utf-8", newline="\n")


# ---------------------------------------------------------------------------
# 1. Select Background (768x1360) - MD3E Expressive Highland Pastoral Sky
# ---------------------------------------------------------------------------

def gen_bg_select() -> None:
    defs = f"""  <linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#172E6E"/>
    <stop offset="0.22" stop-color="#2B5AA8"/>
    <stop offset="0.44" stop-color="#699EE0"/>
    <stop offset="0.58" stop-color="#CBE3FA"/>
    <stop offset="0.72" stop-color="#EFE9D2"/>
    <stop offset="1" stop-color="#C2D9A8"/>
  </linearGradient>
  <radialGradient id="sun_glow" cx="0.74" cy="0.34" r="0.45">
    <stop offset="0" stop-color="#FFFBE6" stop-opacity="0.88"/>
    <stop offset="0.35" stop-color="#FFE9AA" stop-opacity="0.36"/>
    <stop offset="1" stop-color="#699EE0" stop-opacity="0"/>
  </radialGradient>
  <linearGradient id="cloud_lit" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.96"/>
    <stop offset="0.65" stop-color="#EDF4FD" stop-opacity="0.88"/>
    <stop offset="1" stop-color="#B8CEE8" stop-opacity="0.72"/>
  </linearGradient>
  <linearGradient id="cloud_soft" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.68"/>
    <stop offset="1" stop-color="#9BBBE0" stop-opacity="0.22"/>
  </linearGradient>
  <linearGradient id="peak_far" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#B8C9DE"/>
    <stop offset="0.55" stop-color="#8FA6C2"/>
    <stop offset="1" stop-color="#7690AD"/>
  </linearGradient>
  <linearGradient id="peak_sun" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="#E7EEF6"/>
    <stop offset="0.45" stop-color="#B0C0D4"/>
    <stop offset="1" stop-color="#7C8FA6"/>
  </linearGradient>
  <linearGradient id="peak_shade" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="#687C99"/>
    <stop offset="1" stop-color="#455670"/>
  </linearGradient>
  <linearGradient id="hill_far" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#7EA658"/>
    <stop offset="1" stop-color="#4F793A"/>
  </linearGradient>
  <linearGradient id="hill_mid" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#6E9946"/>
    <stop offset="0.6" stop-color="#487330"/>
    <stop offset="1" stop-color="#2E4D1F"/>
  </linearGradient>
  <linearGradient id="cliff_l" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="#8C7452"/>
    <stop offset="0.6" stop-color="#5E4D36"/>
    <stop offset="1" stop-color="#3B3122"/>
  </linearGradient>
  <linearGradient id="cliff_r" x1="1" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#9E8460"/>
    <stop offset="0.6" stop-color="#66533A"/>
    <stop offset="1" stop-color="#3F3424"/>
  </linearGradient>
  <linearGradient id="meadow" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#749E48"/>
    <stop offset="0.5" stop-color="#4A722E"/>
    <stop offset="1" stop-color="#243C18"/>
  </linearGradient>
  <linearGradient id="trail" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#EAD8A8"/>
    <stop offset="0.45" stop-color="#C9AF76"/>
    <stop offset="0.85" stop-color="#8F7549"/>
    <stop offset="1" stop-color="#56472B"/>
  </linearGradient>
  <linearGradient id="bottom_vignette" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#121A14" stop-opacity="0"/>
    <stop offset="1" stop-color="#0D140F" stop-opacity="0.58"/>
  </linearGradient>"""

    body = f"""  <rect width="768" height="1360" fill="url(#sky)"/>
  <rect width="768" height="820" fill="url(#sun_glow)"/>

  <!-- High altitude drifting cirrus & sunlit cumulus -->
  <path d="M -20 190 Q 60 165, 130 185 Q 185 162, 240 195 Q 190 218, 120 212 Q 40 220, -20 190 Z" fill="url(#cloud_soft)"/>
  <path d="M 480 155 Q 550 130, 625 148 Q 695 125, 785 160 L 785 205 Q 680 195, 595 190 Q 525 188, 480 155 Z" fill="url(#cloud_soft)"/>

  <!-- Sculpted cumulus bank behind mountain ridge (single unified path, no overlap seam) -->
  <path d="M -30 560 C 10 475, 95 450, 148 492 C 185 430, 275 432, 315 495 C 350 470, 415 480, 442 528 C 472 478, 520 472, 548 505 C 585 405, 710 385, 788 458 L 788 670 L -30 670 Z" fill="url(#cloud_lit)" opacity="0.93"/>

  <!-- Distant hazy range -->
  <path d="M 0 650 L 125 565 L 228 608 L 325 552 L 420 598 L 538 545 L 655 588 L 768 532 L 768 780 L 0 780 Z" fill="url(#peak_far)" opacity="0.72"/>

  <!-- Signature right alpine peak (sculpted sunlit & shadowed faces) -->
  <path d="M 415 745 L 555 538 L 624 446 L 674 495 L 718 470 L 768 525 L 768 780 L 415 780 Z" fill="url(#peak_sun)"/>
  <path d="M 624 446 L 642 540 L 675 580 L 718 470 L 674 495 Z" fill="url(#peak_shade)" opacity="0.65"/>
  <path d="M 624 446 L 605 512 L 568 552 L 598 565 L 548 640 L 635 615 L 655 680 L 415 745 L 555 538 Z" fill="#FFFFFF" opacity="0.32"/>

  <!-- Left alpine shoulder -->
  <path d="M -10 740 L 72 560 L 152 605 L 238 555 L 348 685 L 348 800 L -10 800 Z" fill="url(#peak_sun)"/>
  <path d="M 72 560 L 118 655 L 152 605 Z" fill="url(#peak_shade)" opacity="0.58"/>

  <!-- Lush green valley slopes -->
  <path d="M 0 660 C 120 620, 240 675, 365 705 C 495 735, 625 655, 768 625 L 768 920 L 0 920 Z" fill="url(#hill_far)"/>
  <path d="M 0 735 C 145 705, 265 760, 395 776 C 530 794, 650 726, 768 708 L 768 1020 L 0 1020 Z" fill="url(#hill_mid)"/>

  <!-- Flanking sculpted rocky terraces tucked into valley slopes -->
  <path d="M -10 760 L 92 802 L 154 872 L 178 965 L -10 990 Z" fill="url(#cliff_l)"/>
  <path d="M -10 760 L 92 802 L 122 844 L 46 844 L -10 822 Z" fill="#B69C74" opacity="0.58"/>
  <path d="M 778 728 L 672 784 L 610 868 L 588 968 L 778 990 Z" fill="url(#cliff_r)"/>
  <path d="M 778 728 L 672 784 L 640 828 L 718 824 L 778 796 Z" fill="#BEA47C" opacity="0.58"/>
  <path d="M -10 735 C 40 738, 86 768, 114 812 C 62 802, 18 792, -10 778 Z" fill="#5D8C3B"/>
  <path d="M 778 708 C 722 714, 676 748, 652 794 C 702 784, 744 776, 778 760 Z" fill="#5D8C3B"/>

  <!-- Foreground highland meadow (opaque down to bottom edge so no seam appears) -->
  <path d="M -10 936 C 140 890, 285 918, 415 940 C 555 964, 670 920, 778 938 L 778 1365 L -10 1365 Z" fill="url(#meadow)"/>

  <!-- Soft undulating foreground hillside shadows -->
  <path d="M -10 1105 C 125 1072, 235 1125, 340 1190 L 310 1365 L -10 1365 Z" fill="#32521D" opacity="0.45"/>
  <path d="M 778 1095 C 650 1068, 540 1120, 445 1195 L 470 1365 L 778 1365 Z" fill="#2D4A1A" opacity="0.45"/>

  <!-- Single continuous non-self-intersecting highland footpath from saddle (y=774) to foreground (y=1360) -->
  <path d="M 392 774 C 446 822, 494 888, 496 968 C 498 1042, 424 1110, 360 1185 C 318 1235, 296 1295, 288 1362 L 456 1362 C 464 1288, 486 1218, 526 1152 C 574 1072, 578 982, 536 904 C 498 836, 444 794, 398 774 Z" fill="url(#trail)"/>
  <path d="M 395 776 C 454 828, 526 912, 528 996 C 530 1070, 456 1142, 396 1222 C 362 1268, 344 1314, 338 1362" fill="none" stroke="#FFF6DA" stroke-width="5" stroke-linecap="round" opacity="0.28"/>

  <!-- Atmospheric ground vignette & distant sky glints -->
  <rect y="1020" width="768" height="340" fill="url(#bottom_vignette)"/>
  {T.four_point_star(128, 128, 5.5, 1.5, T.GOLD_98, 0.55)}
  {T.four_point_star(642, 232, 6.5, 1.6, "#FFFFFF", 0.65)}
  {T.four_point_star(342, 345, 4.5, 1.2, T.GOLD_98, 0.50)}
  {T.four_point_star(556, 392, 4.0, 1.1, "#FFFFFF", 0.55)}"""
    write_ui("bg_select", T.svg_doc(768, 1360, body, defs))


# ---------------------------------------------------------------------------
# 2. Detail Panel (main_base, 752x270) & Song Cards (card_base_*, etc.)
# ---------------------------------------------------------------------------

def gen_main_base() -> None:
    defs = T.parchment_defs("mb") + f"""
  <linearGradient id="mb_slot" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#FFFDF7"/>
    <stop offset="1" stop-color="{T.SURFACE_LOWEST}"/>
  </linearGradient>"""
    body = f"""  <!-- Outer parchment reliquary frame -->
  <rect x="3" y="3" width="746" height="264" rx="14" fill="url(#mb_parchment)" stroke="{T.GOLD_40}" stroke-width="2.4"/>
  <rect x="7.5" y="7.5" width="737" height="255" rx="10.5" fill="none" stroke="url(#mb_gold_rim)" stroke-width="1.3"/>
  <rect x="10.5" y="10.5" width="731" height="249" rx="8.5" fill="none" stroke="#FFFFFF" stroke-width="0.7" opacity="0.55"/>

  <!-- Left cover recess (aligns with SelectScreen main_mj_base at x=31..249, y=27..245) -->
  <rect x="16" y="13" width="244" height="244" rx="10" fill="{T.SURFACE_HIGH}" fill-opacity="0.55" stroke="{T.GOLD_60}" stroke-width="1.4"/>
  <rect x="20" y="17" width="236" height="236" rx="8" fill="{T.SURFACE_LOWEST}" fill-opacity="0.65" stroke="{T.GOLD_80}" stroke-width="0.8"/>

  <!-- Middle info column: tonal nested slots (no dashed borders) -->
  <!-- BPM slot: x=265..484, y=25..46; includes internal "BPM |" on left -->
  <rect x="265" y="25" width="219" height="21" rx="5" fill="url(#mb_slot)" stroke="{T.GOLD_60}" stroke-width="1.1"/>
  <text x="272" y="39" font-family='{T.SERIF_STACK}' font-size="10.5" font-weight="bold" font-style="italic" fill="{T.ON_SURFACE_VARIANT}">BPM</text>
  <line x1="306" y1="28.5" x2="306" y2="42.5" stroke="{T.GOLD_60}" stroke-width="1"/>

  <!-- MUSIC slot: y=65..94 -->
  <text x="268" y="61" font-family='{T.SERIF_STACK}' font-size="9.5" font-weight="bold" font-style="italic" letter-spacing="0.6" fill="{T.ON_SURFACE_VARIANT}">MUSIC</text>
  <rect x="265" y="65" width="219" height="29" rx="6" fill="url(#mb_slot)" stroke="{T.GOLD_60}" stroke-width="1.1"/>

  <!-- ARTIST slot: y=113..142 -->
  <text x="268" y="109" font-family='{T.SERIF_STACK}' font-size="9.5" font-weight="bold" font-style="italic" letter-spacing="0.6" fill="{T.ON_SURFACE_VARIANT}">ARTIST</text>
  <rect x="265" y="113" width="219" height="29" rx="6" fill="url(#mb_slot)" stroke="{T.GOLD_60}" stroke-width="1.1"/>

  <!-- DIFFICULTY tonal tray: y=161..244 -->
  <text x="268" y="157" font-family='{T.SERIF_STACK}' font-size="9.5" font-weight="bold" font-style="italic" letter-spacing="0.6" fill="{T.ON_SURFACE_VARIANT}">DIFFICULTY</text>
  <rect x="265" y="161" width="219" height="83" rx="8" fill="{T.SURFACE_LOWEST}" fill-opacity="0.72" stroke="{T.GOLD_60}" stroke-width="1.1"/>
  <line x1="273" y1="194" x2="476" y2="194" stroke="{T.SURFACE_HIGHEST}" stroke-width="1"/>

  <!-- Vertical filigree divider between info & action panel -->
  <line x1="496" y1="26" x2="496" y2="244" stroke="{T.GOLD_60}" stroke-width="1.1" opacity="0.8"/>
  <circle cx="496" cy="22" r="2.2" fill="{T.GOLD_80}" stroke="{T.GOLD_40}" stroke-width="0.8"/>
  <circle cx="496" cy="248" r="2.2" fill="{T.GOLD_80}" stroke="{T.GOLD_40}" stroke-width="0.8"/>

  <!-- Subtle right-panel golden celestial arcs -->
  <path d="M 518 42 Q 618 18 718 42" fill="none" stroke="{T.GOLD_60}" stroke-width="1.1" opacity="0.55"/>
  <path d="M 526 228 Q 618 248 710 228" fill="none" stroke="{T.GOLD_60}" stroke-width="1.0" opacity="0.45"/>
  {T.four_point_star(618, 28, 4.5, 1.2, T.GOLD_60, 0.55)}

  <!-- Four corner flourishes -->
  {T.scroll_corner_group(5, 5, 1, 1, T.GOLD_40, T.GOLD_80, 1.05)}
  {T.scroll_corner_group(747, 5, -1, 1, T.GOLD_40, T.GOLD_80, 1.05)}
  {T.scroll_corner_group(5, 265, 1, -1, T.GOLD_40, T.GOLD_80, 1.05)}
  {T.scroll_corner_group(747, 265, -1, -1, T.GOLD_40, T.GOLD_80, 1.05)}"""
    write_ui("main_base", T.svg_doc(752, 270, body, defs))


def gen_card_bases() -> None:
    for fam, pal in T.DIFF_PALETTES.items():
        gem_defs, gem_body = T.gem_orb_svg(15, 14, 9.2, pal["light"], pal["core"], pal["deep"], pal["stroke"], f"cb_{fam}")
        defs = T.parchment_defs(f"cb_{fam}") + "\n" + gem_defs + f"""
  <linearGradient id="cb_{fam}_jacket" x1="0" y1="0" x2="0.4" y2="1">
    <stop offset="0" stop-color="{pal['light']}"/>
    <stop offset="0.45" stop-color="{pal['core']}"/>
    <stop offset="1" stop-color="{pal['deep']}"/>
  </linearGradient>
  <linearGradient id="cb_{fam}_sheen" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.34"/>
    <stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>
  </linearGradient>"""
        body = f"""  <!-- Parchment card body -->
  <rect x="4" y="4" width="314" height="144" rx="10" fill="url(#cb_{fam}_parchment_card)" stroke="{T.GOLD_40}" stroke-width="1.8"/>
  <rect x="7.5" y="7.5" width="307" height="137" rx="7.5" fill="none" stroke="url(#cb_{fam}_gold_rim)" stroke-width="0.9" opacity="0.85"/>

  <!-- Left difficulty-tinted jacket plate (x=17..140, y=16..139) -->
  <rect x="17" y="16" width="123" height="123" rx="6" fill="url(#cb_{fam}_jacket)" stroke="{pal['stroke']}" stroke-width="1.6"/>
  <rect x="18" y="17" width="121" height="32" rx="5" fill="url(#cb_{fam}_sheen)"/>
  <circle cx="96" cy="96" r="24" fill="none" stroke="#FFFFFF" stroke-width="2.6" opacity="0.18"/>
  <circle cx="96" cy="96" r="14" fill="none" stroke="#FFFFFF" stroke-width="1.4" opacity="0.14"/>

  <!-- Tonal nested info slots (aligning with SelectScreen 0.444/0.158 & 0.362) -->
  <text x="145" y="20" font-family='{T.SERIF_STACK}' font-size="9" font-weight="bold" font-style="italic" fill="{T.ON_SURFACE_VARIANT}">MUSIC</text>
  <rect x="143" y="24" width="150" height="19" rx="4.5" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_60}" stroke-width="1.0"/>

  <text x="145" y="51" font-family='{T.SERIF_STACK}' font-size="9" font-weight="bold" font-style="italic" fill="{T.ON_SURFACE_VARIANT}">ARTIST</text>
  <rect x="143" y="55" width="150" height="19" rx="4.5" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_60}" stroke-width="1.0"/>

  <!-- Bottom difficulty label & level pill -->
  <text x="145" y="117" font-family='{T.SERIF_STACK}' font-size="8.5" font-weight="bold" font-style="italic" fill="{T.ON_SURFACE_VARIANT}">DIFFICULTY</text>
  <line x1="143" y1="121" x2="233" y2="121" stroke="{T.GOLD_60}" stroke-width="1.0"/>
  <text x="145" y="137" font-family='{T.SERIF_STACK}' font-size="14.5" font-weight="bold" fill="{pal['text']}">{pal['name']}</text>
  <rect x="237" y="86" width="56" height="53" rx="8" fill="{T.SURFACE_LOWEST}" fill-opacity="0.82" stroke="{T.GOLD_60}" stroke-width="1.0"/>

  <!-- Corner filigree & top-left inlaid gem clasp -->
  {T.scroll_corner_group(316, 6, -1, 1, T.GOLD_40, T.GOLD_80, 0.85)}
  {T.scroll_corner_group(6, 146, 1, -1, T.GOLD_40, T.GOLD_80, 0.85)}
  {T.scroll_corner_group(316, 146, -1, -1, T.GOLD_40, T.GOLD_80, 0.85)}
  <path d="M 16 14 C 28 6, 42 5, 52 8" fill="none" stroke="{T.GOLD_40}" stroke-width="1.4" stroke-linecap="round"/>
  <path d="M 14 16 C 6 28, 5 42, 8 52" fill="none" stroke="{T.GOLD_40}" stroke-width="1.4" stroke-linecap="round"/>
  {gem_body}"""
        write_ui(f"card_base_{fam}", T.svg_doc(322, 152, body, defs))

    # card_base_light (326x156) - cleared gold aura frame (BlendMode.Plus)
    defs_cl = f"""  <linearGradient id="gold_glow" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="{T.GOLD_98}"/>
    <stop offset="0.35" stop-color="{T.PAL_GOLD['light']}"/>
    <stop offset="0.68" stop-color="{T.GOLD_98}"/>
    <stop offset="1" stop-color="{T.PAL_GOLD['core']}"/>
  </linearGradient>"""
    body_cl = f"""  <rect x="6" y="6" width="314" height="144" rx="11" fill="none" stroke="url(#gold_glow)" stroke-width="4.5" opacity="0.88"/>
  <rect x="9" y="9" width="308" height="138" rx="8" fill="none" stroke="#FFFFFF" stroke-width="1.2" opacity="0.72"/>
  {T.four_point_star(16, 16, 8.5, 2.2, T.GOLD_98, 0.95)}
  {T.four_point_star(310, 140, 8.5, 2.2, T.GOLD_98, 0.95)}"""
    write_ui("card_base_light", T.svg_doc(326, 156, body_cl, defs_cl))

    # card_base_sdw (330x160) - soft warm espresso elevation shadow
    body_sdw = f"""  <rect x="4" y="5" width="322" height="150" rx="13" fill="{T.ON_SURFACE}" opacity="0.14"/>
  <rect x="7" y="7" width="316" height="146" rx="11" fill="{T.ON_SURFACE}" opacity="0.24"/>
  <rect x="9" y="9" width="312" height="142" rx="10" fill="{T.ON_SURFACE}" opacity="0.34"/>"""
    write_ui("card_base_sdw", T.svg_doc(330, 160, body_sdw))

    # card_select (318x160) - MD3E Royal Amethyst selection border
    defs_cs = f"""  <linearGradient id="metal" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{T.GOLD_98}"/><stop offset="0.35" stop-color="{T.GOLD_80}"/>
    <stop offset="0.75" stop-color="{T.GOLD_60}"/><stop offset="1" stop-color="{T.GOLD_40}"/>
  </linearGradient>
  <linearGradient id="ame" x1="0" y1="0" x2="1" y2="0">
    <stop offset="0" stop-color="{T.AMETHYST_40}"/><stop offset="0.5" stop-color="{T.AMETHYST_60}"/><stop offset="1" stop-color="{T.AMETHYST_40}"/>
  </linearGradient>"""
    body_cs = f"""  <rect x="2" y="2" width="314" height="156" rx="11" fill="{T.AMETHYST_60}" fill-opacity="0.28" stroke="url(#metal)" stroke-width="2.4"/>
  <rect x="2" y="2" width="314" height="7" rx="3.5" fill="url(#ame)" stroke="url(#metal)" stroke-width="1.2"/>
  <rect x="2" y="151" width="314" height="7" rx="3.5" fill="url(#ame)" stroke="url(#metal)" stroke-width="1.2"/>"""
    write_ui("card_select", T.svg_doc(318, 160, body_cs, defs_cs))

    # card_select_eff_00 (50x4) & card_select_eff_01 (316x4)
    defs_e0 = (
        f'<linearGradient id="trail"><stop offset="0" stop-color="{T.AMETHYST_90}" stop-opacity="0.02"/>'
        f'<stop offset="0.45" stop-color="{T.AMETHYST_90}" stop-opacity="0.65"/>'
        f'<stop offset="1" stop-color="#FFFFFF"/></linearGradient>'
    )
    write_ui("card_select_eff_00", T.svg_doc(50, 4, '<rect width="50" height="4" rx="2" fill="url(#trail)"/>', defs_e0))

    defs_e1 = (
        f'<linearGradient id="lbar"><stop offset="0" stop-color="{T.AMETHYST_40}"/>'
        f'<stop offset="0.5" stop-color="{T.AMETHYST_90}"/><stop offset="1" stop-color="{T.AMETHYST_40}"/></linearGradient>'
    )
    write_ui("card_select_eff_01", T.svg_doc(316, 4, '<rect x="1" width="314" height="4" rx="2" fill="url(#lbar)"/>', defs_e1))


# ---------------------------------------------------------------------------
# 3. Difficulty Orbs, Select Bracket, Titles, Plates, Placeholder Jackets
# ---------------------------------------------------------------------------

def gen_difficulty_and_jackets() -> None:
    for fam, pal in T.DIFF_PALETTES.items():
        # main_dif_base_* (58x58) & card_dif_base_* (52x52)
        for prefix, sz in [("main_dif_base", 58), ("card_dif_base", 52)]:
            r = sz * 0.45
            d_defs, d_body = T.gem_orb_svg(sz / 2, sz / 2, r, pal["light"], pal["core"], pal["deep"], pal["stroke"], f"{prefix}_{fam}")
            write_ui(f"{prefix}_{fam}", T.svg_doc(sz, sz, d_body, d_defs))

        # main_dif_* (92x16)
        write_ui(
            f"main_dif_{fam}",
            T.svg_doc(
                92, 16,
                f'<text x="46" y="12.5" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' '
                f'font-size="13.5" font-weight="bold" letter-spacing="0.4" fill="{pal["text"]}">{pal["name"]}</text>',
            ),
        )

        # main_dif_title_* (50x24)
        write_ui(
            f"main_dif_title_{fam}",
            T.svg_doc(
                50, 24,
                f'<text x="25" y="16" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' '
                f'font-size="11.5" font-weight="bold" fill="#FFFFFF" stroke="{pal["stroke"]}" '
                f'stroke-width="2.8" stroke-linejoin="round" paint-order="stroke">{pal["name"]}</text>',
            ),
        )

        # main_mj_base_* (218x218)
        mj_defs = f"""  <linearGradient id="plate_{fam}" x1="0" y1="0" x2="0.4" y2="1">
    <stop offset="0" stop-color="{pal['light']}"/>
    <stop offset="0.48" stop-color="{pal['core']}"/>
    <stop offset="1" stop-color="{pal['deep']}"/>
  </linearGradient>"""
        mj_body = (
            f'<rect x="1" y="1" width="216" height="216" rx="8" fill="url(#plate_{fam})" stroke="{pal["stroke"]}" stroke-width="2"/>'
            '<rect x="4" y="4" width="210" height="58" rx="6" fill="#FFFFFF" opacity="0.20"/>'
            '<rect x="4" y="4" width="210" height="210" rx="6" fill="none" stroke="#FFFFFF" stroke-width="0.9" opacity="0.38"/>'
        )
        write_ui(f"main_mj_base_{fam}", T.svg_doc(218, 218, mj_body, mj_defs))

    # main_dif_select (78x62) - Symmetrical Reflesia filigree bracket around active orb
    defs_ds = T.parchment_defs("mds")
    wing = (
        f'<path d="M 22 9 C 12 10, 6 19, 6 31 C 6 43, 12 52, 22 53" fill="none" stroke="{T.GOLD_20}" stroke-width="4.2" stroke-linecap="round"/>'
        f'<path d="M 22 9 C 12 10, 6 19, 6 31 C 6 43, 12 52, 22 53" fill="none" stroke="url(#mds_gold_rim)" stroke-width="2.4" stroke-linecap="round"/>'
        f'<path d="M 15 16 C 10 12, 11 5, 17 5 C 21 5, 21 10, 18 11" fill="none" stroke="{T.GOLD_80}" stroke-width="1.6" stroke-linecap="round"/>'
        f'<path d="M 15 46 C 10 50, 11 57, 17 57 C 21 57, 21 52, 18 51" fill="none" stroke="{T.GOLD_80}" stroke-width="1.6" stroke-linecap="round"/>'
        f'{T.four_point_star(6, 31, 4.5, 1.2, T.GOLD_98, 0.95)}'
    )
    body_ds = f'<g>{wing}</g>\n  <g transform="translate(78 0) scale(-1 1)">{wing}</g>'
    write_ui("main_dif_select", T.svg_doc(78, 62, body_ds, defs_ds))

    # mj_none (212x212) & mjs_none (120x120)
    for name, sz in [("mj_none", 212), ("mjs_none", 120)]:
        sc = sz / 212.0
        defs_n = T.parchment_defs(name) + f"""
  <linearGradient id="{name}_leaf" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="#87CC5C"/><stop offset="1" stop-color="{T.INK_FOREST}"/>
  </linearGradient>"""
        body_n = f"""  <rect width="{sz}" height="{sz}" rx="{6 * sc:.1f}" fill="url(#{name}_parchment)"/>
  <rect x="{4 * sc:.2f}" y="{4 * sc:.2f}" width="{sz - 8 * sc:.2f}" height="{sz - 8 * sc:.2f}" rx="{4 * sc:.1f}" fill="none" stroke="{T.GOLD_60}" stroke-width="{1.6 * sc:.2f}"/>
  <g transform="translate({sz / 2:.1f} {sz / 2:.1f}) scale({sc:.5f})" fill="none" stroke-linecap="round">
    <circle r="58" stroke="{T.GOLD_60}" stroke-width="3.6" opacity="0.88"/>
    <circle r="46" stroke="{T.GOLD_80}" stroke-width="1.5" opacity="0.72"/>
    <path d="M 0 -58 C 34 -46, 46 -8, 34 22 C 24 46, -8 54, -30 38 C -48 25, -46 -2, -28 -12 C -14 -20, 2 -14, 4 0"
          stroke="{T.GOLD_40}" stroke-width="3.0" opacity="0.9"/>
    <g fill="url(#{name}_leaf)" opacity="0.88">
      <path d="M 40 -52 C 58 -66, 78 -64, 88 -50 C 74 -48, 62 -40, 56 -26 C 48 -34, 42 -44, 40 -52 Z"/>
      <path d="M -46 42 C -60 56, -60 74, -46 84 C -40 70, -28 62, -14 60 C -24 52, -36 46, -46 42 Z"/>
    </g>
    {T.four_point_star(0, 0, 14, 3.6, T.GOLD_60, 0.9)}
    <circle r="5" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_40}" stroke-width="1.8"/>
  </g>"""
        write_ui(name, T.svg_doc(sz, sz, body_n, defs_n))

    # clear_star (22x22)
    defs_st = f"""  <radialGradient id="st_halo" cx="0.5" cy="0.5" r="0.5">
    <stop offset="0" stop-color="#FFFFFF"/>
    <stop offset="0.45" stop-color="{T.PAL_GOLD['light']}" stop-opacity="0.7"/>
    <stop offset="1" stop-color="{T.PAL_GOLD['core']}" stop-opacity="0"/>
  </radialGradient>"""
    body_st = (
        '<circle cx="11" cy="11" r="10.5" fill="url(#st_halo)"/>\n  '
        + T.four_point_star(11, 11, 9.8, 2.3, "#FFFFFF", 0.98)
    )
    write_ui("clear_star", T.svg_doc(22, 22, body_st, defs_st))


# ---------------------------------------------------------------------------
# 4. Expressive Pill Buttons & Toggles
# ---------------------------------------------------------------------------

def gen_buttons() -> None:
    def pill_btn(name: str, w: int, h: int, c_spec: str, c_core: str, c_deep: str, wing_c: str) -> None:
        cy = h / 2
        defs = T.parchment_defs(name) + f"""
  <linearGradient id="{name}_gem" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{c_spec}"/>
    <stop offset="0.28" stop-color="{c_core}"/>
    <stop offset="0.74" stop-color="{c_deep}"/>
    <stop offset="1" stop-color="{c_core}"/>
  </linearGradient>
  <linearGradient id="{name}_gloss" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.62"/>
    <stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>
  </linearGradient>"""
        # Winged gold filigree side clasps + full pill gem capsule
        wing_l = (
            f'<path d="M 38 14 C 18 14, 7 24, 5 {cy:.1f} C 7 {h - 24:.1f}, 18 {h - 14:.1f}, 38 {h - 14:.1f} Z" fill="{wing_c}" opacity="0.88"/>'
            f'<path d="M 32 10 C 12 10, 3 22, 3 {cy:.1f} C 3 {h - 22:.1f}, 12 {h - 10:.1f}, 32 {h - 10:.1f}" fill="none" stroke="{T.GOLD_20}" stroke-width="3.6" stroke-linecap="round"/>'
            f'<path d="M 32 10 C 12 10, 3 22, 3 {cy:.1f} C 3 {h - 22:.1f}, 12 {h - 10:.1f}, 32 {h - 10:.1f}" fill="none" stroke="url(#{name}_gold_rim)" stroke-width="2.0" stroke-linecap="round"/>'
            f'<path d="M 22 18 C 12 16, 10 8, 18 5 M 22 {h - 18:.1f} C 12 {h - 16:.1f}, 10 {h - 8:.1f}, 18 {h - 5:.1f}" fill="none" stroke="url(#{name}_gold_rim)" stroke-width="1.6" stroke-linecap="round"/>'
        )
        body = f"""  <g>{wing_l}</g>
  <g transform="translate({w} 0) scale(-1 1)">{wing_l}</g>
  <rect x="20" y="7" width="{w - 40}" height="{h - 14}" rx="{(h - 14) / 2:.1f}" fill="url(#{name}_gold_rim)" stroke="{T.GOLD_20}" stroke-width="1.6"/>
  <rect x="24.5" y="11.5" width="{w - 49}" height="{h - 23}" rx="{(h - 23) / 2:.1f}" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_40}" stroke-width="1.0"/>
  <rect x="27" y="14" width="{w - 54}" height="{h - 28}" rx="{(h - 28) / 2:.1f}" fill="url(#{name}_gem)"/>
  <rect x="33" y="16" width="{w - 66}" height="{(h - 28) * 0.44:.1f}" rx="{(h - 28) * 0.22:.1f}" fill="url(#{name}_gloss)"/>"""
        write_ui(name, T.svg_doc(w, h, body, defs))

    pill_btn("main_decide_bt_base", 230, 80, T.AMETHYST_90, T.AMETHYST_60, T.AMETHYST_20, "#3D2478")
    pill_btn("select_close_bt", 224, 74, T.SAPPHIRE_90, T.SAPPHIRE_60, T.SAPPHIRE_20, "#143566")

    # main_change_bt_00 / 01 (102x20)
    for idx, label in [(0, "スキルレート表示へ切替"), (1, "レベル表示へ切替")]:
        defs_cb = T.parchment_defs(f"mcb{idx}")
        body_cb = f"""  <rect x="0.8" y="0.8" width="100.4" height="18.4" rx="9.2" fill="url(#mcb{idx}_parchment_card)" stroke="{T.GOLD_40}" stroke-width="1.2"/>
  <rect x="2.2" y="2.2" width="97.6" height="15.6" rx="7.8" fill="none" stroke="#FFFFFF" stroke-width="0.7" opacity="0.85"/>
  <g transform="translate(51 10.2) scale(0.72 1) translate(-51 -10.2)">
    <text x="51" y="10.4" text-anchor="middle" dominant-baseline="central" font-family='{T.JP_SERIF_STACK}' font-weight="bold" font-size="11.5"
      fill="{T.AMETHYST_40}" stroke="#FFFFFF" stroke-width="2.4" paint-order="stroke">{label}</text>
  </g>"""
        write_ui(f"main_change_bt_{idx:02d}", T.svg_doc(102, 20, body_cb, defs_cb))


# ---------------------------------------------------------------------------
# 5. Result Screen Suite
# ---------------------------------------------------------------------------

def gen_result_suite() -> None:
    # result_base (376x636)
    defs_rb = T.parchment_defs("rb")
    # Row bands at y=335..596 matching ResultNumbers.kt rows
    row_bands = "".join(
        f'<rect x="20" y="{336 + i * 29}" width="336" height="29" fill="{T.SURFACE_LOWEST}" fill-opacity="{0.55 if i % 2 == 0 else 0.15}"/>'
        for i in range(9)
    )
    row_lines = "".join(
        f'<line x1="20" y1="{365 + i * 29}" x2="356" y2="{365 + i * 29}" stroke="{T.GOLD_60}" stroke-width="0.8" opacity="0.75"/>'
        for i in range(8)
    )
    body_rb = f"""  <rect x="3" y="3" width="370" height="630" rx="14" fill="url(#rb_parchment)" stroke="{T.GOLD_40}" stroke-width="2.6"/>
  <rect x="8.5" y="8.5" width="359" height="619" rx="10.5" fill="none" stroke="url(#rb_gold_rim)" stroke-width="1.4"/>

  <!-- Right-top RANK & SHOP & NAME tonal nested boxes -->
  <text x="193" y="122" font-family='{T.SERIF_STACK}' font-size="11" font-weight="bold" fill="{T.ON_SURFACE_VARIANT}">RANK</text>
  <rect x="190" y="126" width="166" height="76" rx="7" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_60}" stroke-width="1.1"/>

  <text x="193" y="219" font-family='{T.SERIF_STACK}' font-size="11" font-weight="bold" fill="{T.ON_SURFACE_VARIANT}">SHOP &amp; NAME</text>
  <rect x="190" y="223" width="166" height="78" rx="7" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_60}" stroke-width="1.1"/>
  <line x1="194" y1="262" x2="352" y2="262" stroke="{T.GOLD_60}" stroke-width="0.9" opacity="0.75"/>

  <!-- Score ledger tray -->
  <rect x="18" y="310" width="340" height="298" rx="9" fill="{T.SURFACE_LOW}" stroke="{T.GOLD_60}" stroke-width="1.2"/>
  {row_bands}
  {row_lines}

  <!-- Row labels matching ResultNumbers.kt positions & semantic inks -->
  <g font-family='{T.SERIF_STACK}' font-weight="bold" font-size="18.5">
    <text x="28" y="358" fill="{T.PAL_LOCAL['rim']}">SCORE</text>
    <text x="28" y="416" fill="{T.PAL_GOLD['rim']}">GREAT</text>
    <text x="28" y="445" fill="#B53824">GOOD</text>
    <text x="28" y="474" fill="{T.PAL_OPPONENT['rim']}">KEEP</text>
    <text x="28" y="503" fill="{T.PAL_AMETHYST['rim']}">MISS</text>
    <text x="28" y="561" fill="{T.INK_FOREST}">MAX COMBO</text>
    <text x="28" y="589" font-size="13.5" fill="{T.ON_SURFACE_VARIANT}">ACHIEVEMENT RATE</text>
  </g>
  <g font-family='{T.SERIF_STACK}' font-weight="bold" font-size="17" fill="{T.ON_SURFACE}">
    <text x="307" y="531">/</text>
    <text x="270" y="560">/</text>
    <text x="307" y="589">.</text>
    <text x="333" y="589">%</text>
  </g>

  {T.scroll_corner_group(5, 5, 1, 1, T.GOLD_40, T.GOLD_80, 1.0)}
  {T.scroll_corner_group(371, 5, -1, 1, T.GOLD_40, T.GOLD_80, 1.0)}
  {T.scroll_corner_group(5, 631, 1, -1, T.GOLD_40, T.GOLD_80, 1.0)}
  {T.scroll_corner_group(371, 631, -1, -1, T.GOLD_40, T.GOLD_80, 1.0)}"""
    write_ui("result_base", T.svg_doc(376, 636, body_rb, defs_rb))

    # result_base_01 (376x248) - JUST COLLECTION & SKILL POINTS
    g_p, b_p = T.gem_orb_svg(50, 98, 11, T.PAL_LOCAL["light"], T.PAL_LOCAL["core"], T.PAL_LOCAL["deep"], T.PAL_LOCAL["rim"], "rb01_p")
    g_b, b_b = T.gem_orb_svg(50, 127, 11, T.PAL_OPPONENT["light"], T.PAL_OPPONENT["core"], T.PAL_OPPONENT["deep"], T.PAL_OPPONENT["rim"], "rb01_b")
    defs_01 = T.parchment_defs("rb01") + "\n" + g_p + "\n" + g_b + f"""
  <linearGradient id="rb01_inlay" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{T.ON_SURFACE}"/>
    <stop offset="0.5" stop-color="{T.ON_SURFACE_VARIANT}"/>
    <stop offset="1" stop-color="{T.ON_SURFACE}"/>
  </linearGradient>"""
    body_01 = f"""  <rect x="4" y="4" width="368" height="240" rx="14" fill="url(#rb01_parchment)" stroke="{T.GOLD_40}" stroke-width="2.4"/>
  <rect x="9" y="9" width="358" height="230" rx="10.5" fill="none" stroke="url(#rb01_gold_rim)" stroke-width="1.3"/>
  <g fill="url(#rb01_inlay)" stroke="url(#rb01_gold_rim)" stroke-width="1.6">
    <rect x="21" y="20" width="334" height="28" rx="9"/>
    <rect x="21" y="51" width="334" height="24" rx="7"/>
    <rect x="21" y="158" width="334" height="31" rx="8"/>
    <rect x="21" y="191" width="334" height="31" rx="8"/>
  </g>
  <rect x="32" y="81" width="162" height="63" rx="6" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_60}" stroke-width="1.0"/>
  <line x1="34" y1="112.5" x2="192" y2="112.5" stroke="{T.GOLD_60}" stroke-width="0.9"/>
  <rect x="198" y="102" width="146" height="42" rx="6" fill="{T.SURFACE_LOWEST}" stroke="{T.GOLD_60}" stroke-width="1.0"/>
  {b_p}
  {b_b}
  <g font-family='{T.SERIF_STACK}' font-weight="bold" fill="{T.GOLD_98}">
    <text x="188" y="40" text-anchor="middle" font-size="19.5">JUST COLLECTION</text>
    <text x="188" y="67.5" text-anchor="middle" font-size="13">Aim for JUST on every object!</text>
    <text x="29" y="180" font-size="17.5">SKILL POINTS</text>
    <text x="29" y="212" font-size="15">TOTAL SKILL POINTS</text>
  </g>
  <g fill="{T.ON_SURFACE_VARIANT}" font-family='{T.SERIF_STACK}' font-weight="bold">
    <text x="206" y="97" font-size="12.5">TOTAL</text>
    <path d="m 136 90 -7 17 m 7 13 -7 17 m 157 -15 -7 17" stroke="{T.ON_SURFACE_VARIANT}" stroke-width="1.8"/>
  </g>
  {T.scroll_corner_group(5, 5, 1, 1, T.GOLD_40, T.GOLD_80, 0.95)}
  {T.scroll_corner_group(371, 5, -1, 1, T.GOLD_40, T.GOLD_80, 0.95)}
  {T.scroll_corner_group(5, 243, 1, -1, T.GOLD_40, T.GOLD_80, 0.95)}
  {T.scroll_corner_group(371, 243, -1, -1, T.GOLD_40, T.GOLD_80, 0.95)}"""
    write_ui("result_base_01", T.svg_doc(376, 248, body_01, defs_01))

    # result_{you,rival}_{red,blue} (350x39)
    for who, label in [("you", "YOU"), ("rival", "RIVAL")]:
        for side, pal in [("red", T.PAL_LOCAL), ("blue", T.PAL_OPPONENT)]:
            defs_b = T.parchment_defs(f"ban_{who}_{side}") + f"""
  <linearGradient id="face_{who}_{side}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{pal['deep']}"/>
    <stop offset="0.22" stop-color="{pal['core']}"/>
    <stop offset="0.78" stop-color="{pal['rim']}"/>
    <stop offset="1" stop-color="{pal['deep']}"/>
  </linearGradient>"""
            body_b = f"""  <rect x="2" y="4" width="346" height="31" rx="15.5" fill="url(#ban_{who}_{side}_gold_rim)" stroke="{T.GOLD_20}" stroke-width="1.4"/>
  <rect x="6" y="7.5" width="338" height="24" rx="12" fill="url(#face_{who}_{side})"/>
  <rect x="14" y="9" width="322" height="9" rx="4.5" fill="#FFFFFF" opacity="0.18"/>
  {T.four_point_star(24, 19.5, 4.5, 1.2, T.GOLD_98, 0.9)}
  {T.four_point_star(326, 19.5, 4.5, 1.2, T.GOLD_98, 0.9)}
  <text x="175" y="25.5" text-anchor="middle" font-family='{T.SERIF_STACK}' font-weight="bold" font-size="18.5" letter-spacing="2.2"
    fill="{T.GOLD_98}" stroke="{pal['deep']}" stroke-width="2.6" paint-order="stroke">{label}</text>"""
            write_ui(f"result_{who}_{side}", T.svg_doc(350, 39, body_b, defs_b))

    # result_title_clear & result_title_failed (230x94)
    for name, c_init, rest, c0, c1, c2, stroke_c in [
        ("result_title_clear", "C", "LEAR", "#F4FFE0", T.PAL_TOP["light"], T.PAL_TOP["rim"], "#0D3816"),
        ("result_title_failed", "F", "AILED", "#EEF4FF", "#9EB8FA", T.AMETHYST_40, "#1A1940"),
    ]:
        defs_t = f"""  <linearGradient id="en" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{c0}"/><stop offset="0.35" stop-color="{c1}"/>
    <stop offset="0.52" stop-color="#FFFFFF"/><stop offset="0.62" stop-color="{c2}"/>
    <stop offset="1" stop-color="{c1}"/>
  </linearGradient>"""
        body_t = f"""  <g font-family='{T.SERIF_STACK}' font-weight="bold">
    <text x="10" y="78" font-size="84" font-style="italic" fill="url(#en)" stroke="{stroke_c}" stroke-width="4.5" stroke-linejoin="round" paint-order="stroke">{c_init}</text>
    <text x="68" y="76" font-size="48" letter-spacing="-1.5" fill="url(#en)" stroke="{stroke_c}" stroke-width="3.6" stroke-linejoin="round" paint-order="stroke">{rest}</text>
  </g>"""
        write_ui(name, T.svg_doc(230, 94, body_t, defs_t))

    # record_word (132x24)
    defs_rec = T.parchment_defs("rec")
    body_rec = (
        f'<text x="66" y="18" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
        f'font-size="16" letter-spacing="0.6" fill="url(#rec_gold_metal)" stroke="{T.GOLD_20}" '
        f'stroke-width="2.6" paint-order="stroke">NEW RECORD</text>'
    )
    write_ui("record_word", T.svg_doc(132, 24, body_rec, defs_rec))

    # Ranks 00..06 (C, B, A, AA, AAA, AAA+, S) in both result_rank_l (140x70) & match_card_rank (38x20)
    ranks = [
        ("C", "#F6E8FF", "#C395F2", "#593080"),
        ("B", "#E6F6FF", "#7AC5FA", "#1B528A"),
        ("A", "#E8FFE6", "#7CE075", "#1A6B29"),
        ("AA", T.GOLD_98, T.PAL_GOLD["light"], T.GOLD_40),
        ("AAA", "#FFF8DE", "#FFD644", "#995B06"),
        ("AAA+", "#FFEBF6", "#FF8CD0", "#9E1666"),
        ("S", "#FFFBF0", "#FFB3DC", "#8E1A5C"),
    ]
    for idx, (txt, c0, c1, c2) in enumerate(ranks):
        # result_rank_l_00..06 (140x70)
        defs_rl = f"""  <linearGradient id="rk" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#FFFFFF"/><stop offset="0.22" stop-color="{c0}"/>
    <stop offset="0.48" stop-color="{c1}"/><stop offset="0.72" stop-color="{c2}"/>
    <stop offset="1" stop-color="{c1}"/>
  </linearGradient>"""
        fsz = 58 if len(txt) <= 2 else (44 if len(txt) == 3 else 36)
        body_rl = f"""  <text x="70" y="54" text-anchor="middle" font-family='{T.SERIF_STACK}' font-weight="bold" font-style="italic"
    font-size="{fsz}" fill="url(#rk)" stroke="{c2}" stroke-width="3.6" stroke-linejoin="round" paint-order="stroke">{txt}</text>"""
        write_ui(f"result_rank_l_{idx:02d}", T.svg_doc(140, 70, body_rl, defs_rl))

        # match_card_rank_00..06 (38x20)
        fsz_s = 16 if len(txt) <= 2 else (13.5 if len(txt) == 3 else 11.5)
        body_rs = f"""  <text x="19" y="15" text-anchor="middle" font-family='{T.SERIF_STACK}' font-weight="bold" font-style="italic"
    font-size="{fsz_s}" fill="url(#rk)" stroke="{T.ON_SURFACE}" stroke-width="2.4" stroke-linejoin="round" paint-order="stroke">{txt}</text>"""
        write_ui(f"match_card_rank_{idx:02d}", T.svg_doc(38, 20, body_rs, defs_rl))

    # match_card_rank_base (92x24)
    defs_mcr = T.parchment_defs("mcr")
    body_mcr = f"""  <rect x="1" y="1" width="90" height="22" rx="6" fill="url(#mcr_parchment_card)" stroke="{T.GOLD_40}" stroke-width="1.3"/>
  <rect x="3" y="3" width="86" height="18" rx="4.5" fill="none" stroke="url(#mcr_gold_rim)" stroke-width="0.8"/>
  <text x="10" y="15.5" font-family='{T.SERIF_STACK}' font-weight="bold" font-size="9" fill="{T.ON_SURFACE_VARIANT}">RANK</text>"""
    write_ui("match_card_rank_base", T.svg_doc(92, 24, body_mcr, defs_mcr))


# ---------------------------------------------------------------------------
# 6. Character Emblem Cards & Frames
# ---------------------------------------------------------------------------

def gen_characards() -> None:
    for name, pal, sky_top, sky_bot in [
        ("characard_s_000", T.PAL_LOCAL, "#FFF6DE", "#A6284F"),
        ("characard_s_008", T.PAL_OPPONENT, "#EEF8FF", "#1E4B8A"),
    ]:
        defs = f"""  <linearGradient id="sky" x1="0" y1="0" x2="0.7" y2="1">
    <stop offset="0" stop-color="{sky_top}"/><stop offset="0.52" stop-color="{pal['light']}" stop-opacity="0.65"/><stop offset="1" stop-color="{sky_bot}"/>
  </linearGradient>
  <linearGradient id="gem" x1="0" y1="0" x2="0.8" y2="1">
    <stop offset="0" stop-color="{pal['spec']}"/><stop offset="0.38" stop-color="{pal['core']}"/><stop offset="1" stop-color="{pal['deep']}"/>
  </linearGradient>
  <linearGradient id="feather" x1="0" y1="0" x2="0.3" y2="1">
    <stop offset="0" stop-color="#FFFFFF"/><stop offset="0.6" stop-color="{T.SURFACE_LOW}"/><stop offset="1" stop-color="{T.SURFACE_HIGH}"/>
  </linearGradient>
  <g id="wing" stroke-linejoin="round">
    <path fill="url(#gem)" stroke="{pal['deep']}" stroke-width="1.2" d="M 80 137 Q 58 67 8 38 Q 13 70 29 89 L 9 77 Q 23 105 46 119 L 21 110 Q 37 135 67 144 Z"/>
    <path fill="url(#feather)" stroke="{T.GOLD_60}" stroke-width="1" d="M 78 135 Q 57 94 20 65 Q 25 78 40 94 L 31 92 L 51 116 L 41 112 Q 59 132 78 135 Z"/>
  </g>"""
        body = f"""  <rect width="160" height="230" fill="url(#sky)"/>
  <g fill="none" stroke="{T.GOLD_98}">
    <circle cx="80" cy="100" r="54" stroke-width="1.4" opacity="0.85"/>
    <circle cx="80" cy="100" r="46" stroke-width="0.9" opacity="0.6"/>
    <path d="M 80 24 V 176 M 8 100 H 152 M 26 46 L 134 154 M 134 46 L 26 154" stroke-width="0.9" opacity="0.45"/>
  </g>
  <use href="#wing"/><use href="#wing" transform="translate(160 0) scale(-1 1)"/>
  <path d="M 46 222 L 67 156 L 80 118 L 93 156 L 114 222 L 80 200 Z" fill="url(#feather)" stroke="{T.GOLD_60}" stroke-width="1.1"/>
  <path d="M 60 176 L 80 116 L 100 176 L 80 161 Z" fill="url(#gem)" stroke="{T.GOLD_98}" stroke-width="1.6"/>
  <path d="M 80 74 L 97 104 L 80 134 L 63 104 Z" fill="url(#gem)" stroke="{T.GOLD_98}" stroke-width="2.4"/>
  {T.four_point_star(80, 104, 13, 3.2, T.GOLD_98, 0.96)}
  <path d="M 8 38 V 8 H 38 M 122 8 H 152 V 38 M 8 192 V 222 H 38 M 122 222 H 152 V 192" fill="none" stroke="{T.GOLD_98}" stroke-width="1.8"/>"""
        write_ui(name, T.svg_doc(160, 230, body, defs))

    # friend_card_waku_00 (178x258)
    defs_fw = T.parchment_defs("fw")
    body_fw = f"""  <rect x="2" y="2" width="174" height="254" rx="8" fill="none" stroke="{T.GOLD_40}" stroke-width="3.2"/>
  <rect x="5" y="5" width="168" height="248" rx="6" fill="none" stroke="url(#fw_gold_rim)" stroke-width="1.4"/>
  {T.scroll_corner_group(4, 4, 1, 1, T.GOLD_40, T.GOLD_80, 0.72)}
  {T.scroll_corner_group(174, 4, -1, 1, T.GOLD_40, T.GOLD_80, 0.72)}
  {T.scroll_corner_group(4, 254, 1, -1, T.GOLD_40, T.GOLD_80, 0.72)}
  {T.scroll_corner_group(174, 254, -1, -1, T.GOLD_40, T.GOLD_80, 0.72)}"""
    write_ui("friend_card_waku_00", T.svg_doc(178, 258, body_fw, defs_fw))


# ---------------------------------------------------------------------------
# 7. Level & Skill-Rate Digits (144 files)
# ---------------------------------------------------------------------------

def gen_digit_glyphs() -> None:
    for fam, pal in T.DIFF_PALETTES.items():
        # main_difas_<fam>_00..15 -> "1".."16" (36x32)
        for i in range(16):
            txt = str(i + 1)
            sx = 0.80 if len(txt) == 1 else 0.78
            fsz = 32 if len(txt) == 1 else 29
            body = (
                f'<g transform="translate(18 0) scale({sx} 1) translate(-18 0)">'
                f'<text x="18" y="26.5" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
                f'font-style="italic" font-size="{fsz}" fill="#FFFFFF" stroke="{pal["stroke"]}" '
                f'stroke-width="3.8" stroke-linejoin="round" paint-order="stroke">{txt}</text>'
                f'</g>'
            )
            write_ui(f"main_difas_{fam}_{i:02d}", T.svg_doc(36, 32, body))

        # main_skillas_a_<fam>_00..09 -> "0".."9" (36x32)
        for i in range(10):
            body_a = (
                f'<g transform="translate(18 0) scale(0.82 1) translate(-18 0)">'
                f'<text x="18" y="26.5" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
                f'font-style="italic" font-size="31" fill="#FFFFFF" stroke="{pal["stroke"]}" '
                f'stroke-width="3.8" stroke-linejoin="round" paint-order="stroke">{i}</text>'
                f'</g>'
            )
            write_ui(f"main_skillas_a_{fam}_{i:02d}", T.svg_doc(36, 32, body_a))

            # main_skillas_b_<fam>_00..09 -> "0".."9" (20x32)
            body_b = (
                f'<g transform="translate(10 0) scale(0.76 1) translate(-10 0)">'
                f'<text x="10" y="24.5" text-anchor="middle" font-family=\'{T.SERIF_STACK}\' font-weight="bold" '
                f'font-style="italic" font-size="23" fill="#FFFFFF" stroke="{pal["stroke"]}" '
                f'stroke-width="3.2" stroke-linejoin="round" paint-order="stroke">{i}</text>'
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
    print(f"Generated {count} UI SVGs -> {UI_DIR}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
