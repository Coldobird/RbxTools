"""Write the TrueType copies of the UI fonts that the GPUI app embeds.

DirectWrite cannot load WOFF2, so every font in assets/fonts is unpacked to
assets/fonts/ttf. GPUI has no letter-spacing, so the faces the design tracks by
one pixel also get a "Tracked" family whose every advance is one pixel wider:
the same positions CSS `letter-spacing: 1px` gives, kerning included.
Rebuild after changing any WOFF2 font (requires fonttools and brotli).
"""
from pathlib import Path
from fontTools.ttLib import TTFont

root = Path(__file__).resolve().parent.parent
fonts = root / "assets/fonts"
out = fonts / "ttf"
out.mkdir(exist_ok=True)

# Faces used with 1px tracking, at their native size (pixels per em).
TRACKED = {"rbx-cartridge.woff2": 8, "rbx-cartridge-10.woff2": 10, "rbx-cartridge-10-semibold.woff2": 10}


def rename(font: TTFont, suffix: str) -> None:
    for record in font["name"].names:
        if record.nameID in (1, 4, 16):
            record.string = f"{record.toUnicode()} {suffix}" if record.nameID != 4 else record.toUnicode().replace(" Regular", "") + f" {suffix}"
        elif record.nameID == 6:
            record.string = record.toUnicode().replace("-", f"{suffix}-", 1)


for source in sorted(fonts.glob("*.woff2")):
    font = TTFont(source)
    font.flavor = None
    font.save(out / source.with_suffix(".ttf").name)
    if source.name in TRACKED:
        tracked = TTFont(source)
        tracked.flavor = None
        unit = tracked["head"].unitsPerEm // TRACKED[source.name]
        assert unit * TRACKED[source.name] == tracked["head"].unitsPerEm, "tracking must be whole font units"
        metrics = tracked["hmtx"].metrics
        for glyph, (advance, lsb) in metrics.items():
            if advance:
                metrics[glyph] = (advance + unit, lsb)
        tracked["hhea"].advanceWidthMax += unit
        rename(tracked, "Tracked")
        tracked.save(out / source.name.replace(".woff2", "-tracked.ttf"))

for path in sorted(out.glob("*.ttf")):
    names = TTFont(path)["name"]
    print(path.name, "|", names.getDebugName(1), "|", names.getDebugName(2), "|", names.getDebugName(6))
