# Regenerate the bundled UI serif subset:
# guix shell python python-fonttools -- python3 player/scripts/subset-font.py [SOURCE.ttf] [DEST.ttf]
# SOURCE defaults to $LXGW_NEOSONG_TTF; DEST defaults to the bundled game_serif.ttf in this repo.
# Subset LXGW Neo ZhiSong (霞鹜新致宋, IPA Font License v1.0) for the player UI.
# Same JIS X 0208 coverage extraction as before: cp932 reverse-decode gives exactly the
# kanji/kana/symbols used in Japanese text. IPA license requires the font name to be kept
# with any derivative — the subset keeps the original name table entries.
from fontTools.subset import Subsetter, Options, load_font, save_font

def jis_x0208_unicodes():
    chars = set()
    for hi in range(0x81, 0xA0):
        for lo in list(range(0x40, 0x7F)) + list(range(0x80, 0xFD)):
            try:
                chars.update(ord(c) for c in bytes([hi, lo]).decode('cp932'))
            except (UnicodeDecodeError, ValueError):
                continue
    return chars

BASE = set()
for a, b in [(0x0020, 0x007E), (0x00A0, 0x00FF), (0x2010, 0x203B), (0xFF00, 0xFFEF),
             (0x2160, 0x217F), (0x2605, 0x266F)]:
    BASE.update(range(a, b + 1))

UNICODES = sorted(BASE | jis_x0208_unicodes())

def subset(src, dst):
    opts = Options()
    opts.name_IDs = ['*']
    opts.glyph_names = False
    opts.notdef_outline = True
    font = load_font(src, opts)
    ss = Subsetter(opts)
    ss.populate(unicodes=UNICODES)
    ss.subset(font)
    save_font(font, dst, opts)
    print('subset ->', dst, len(UNICODES), 'codepoints')

import os
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_DST = REPO_ROOT / 'player/app/src/main/res/font/game_serif.ttf'
src = sys.argv[1] if len(sys.argv) > 1 else os.environ.get('LXGW_NEOSONG_TTF')
if not src:
    # Last-resort fallback for the original author's Guix home profile layout.
    candidate = Path.home() / '.guix-home/profile/share/fonts/truetype/LXGWNeoZhiSong.ttf'
    src = str(candidate) if candidate.exists() else None
if not src:
    raise SystemExit('source font not given: pass SOURCE.ttf or set LXGW_NEOSONG_TTF')
dst = sys.argv[2] if len(sys.argv) > 2 else str(DEFAULT_DST)
subset(src, dst)
