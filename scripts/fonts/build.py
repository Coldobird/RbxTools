"""Writes the fonts the app embeds to assets/fonts (requires fonttools).

Every size and weight is drawn and checked; only the faces `Type` uses in
crates/desktop/src/design/theme.rs are kept. GPUI has no letter-spacing, so the
faces the design tracks by one pixel get a "Tracked" family whose every advance
is one pixel wider, kerning included.
"""
import sys
from pathlib import Path
from shutil import copyfile
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True

import cartridge
import cartridge_large
from fontTools.ttLib import TTFont

FONTS = Path(__file__).resolve().parents[2] / "assets/fonts"
PLAIN = ["rbx-cartridge", "rbx-cartridge-18-semibold", "rbx-cartridge-26-semibold"]
# Faces used with 1px tracking, and their native size (pixels per em).
TRACKED = {"rbx-cartridge": 8, "rbx-cartridge-10": 10, "rbx-cartridge-10-semibold": 10}


def rename(font: TTFont, suffix: str) -> None:
    for record in font["name"].names:
        if record.nameID in (1, 4, 16):
            record.string = f"{record.toUnicode()} {suffix}" if record.nameID != 4 else record.toUnicode().replace(" Regular", "") + f" {suffix}"
        elif record.nameID == 6:
            record.string = record.toUnicode().replace("-", f"{suffix}-", 1)


def track(source: Path, pixels_per_em: int, target: Path) -> None:
    font = TTFont(source)
    unit = font["head"].unitsPerEm // pixels_per_em
    assert unit * pixels_per_em == font["head"].unitsPerEm, "tracking must be whole font units"
    metrics = font["hmtx"].metrics
    for glyph, (advance, lsb) in metrics.items():
        if advance:
            metrics[glyph] = (advance + unit, lsb)
    font["hhea"].advanceWidthMax += unit
    rename(font, "Tracked")
    font.save(target)


with TemporaryDirectory() as folder:
    drawn = Path(folder)
    cartridge.build(drawn)
    cartridge_large.build(drawn)
    for name in PLAIN:
        copyfile(drawn / f"{name}.ttf", FONTS / f"{name}.ttf")
    for name, pixels_per_em in TRACKED.items():
        track(drawn / f"{name}.ttf", pixels_per_em, FONTS / f"{name}-tracked.ttf")
