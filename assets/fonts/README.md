# RBX Cartridge

An original pixel alphabet drawn as explicit grids in `scripts/fonts/cartridge.py`.
It reads no existing font. Capitals are seven pixels high, lowercase has a
five-pixel x-height, and narrow letters have their own widths. A one-pixel gap
separates letters before pair adjustments; digits keep equal widths.

The app embeds six faces. Show each one only at its native size, or a whole
multiple of it, so design pixels land on screen pixels.

| File | Family | Native size | Used for |
|---|---|---|---|
| `rbx-cartridge.ttf` | RBX Cartridge | 8px | the sidebar version |
| `rbx-cartridge-tracked.ttf` | RBX Cartridge Tracked | 8px | dialog footnotes |
| `rbx-cartridge-10-tracked.ttf` | RBX Cartridge 10 Tracked | 10px | body text and controls |
| `rbx-cartridge-10-semibold-tracked.ttf` | RBX Cartridge 10 Tracked | 10px | field and setting labels |
| `rbx-cartridge-18-semibold.ttf` | RBX Cartridge 18 | 18px | card and dialog titles, brand |
| `rbx-cartridge-26-semibold.ttf` | RBX Cartridge 26 | 26px | page titles |

- **Larger sizes** are drawn in `scripts/fonts/cartridge_large.py`. The 10px
  alphabet has its own nine-row capitals and six-row lowercase bodies. The 18 and
  26px letters extend stem rows and keep uniform 2 and 3px strokes, which avoids
  uneven fractional scaling.
- **Semibold** has its own outlines: stems widen while counters stay open.
- **Kerning** is in the GPOS `kern` feature, which `design/theme.rs` turns on.
- **"Tracked" faces** are one pixel wider per letter, because GPUI has no letter-spacing.

The fonts hold 104 glyphs: printable ASCII, smart quotes, dashes, ellipsis and
middle dot. Other letters, such as accents, show in a system font.

## Rebuilding

The TTF files are checked in, so app builds don't need Python. After changing a
glyph, run:

```powershell
python -m pip install fonttools
python scripts/fonts/build.py
```

It draws every size in regular, semibold and bold, checks glyph coverage, digit
widths, whole-pixel outlines and open counters, then writes the six faces here.
To use another face, add it to `build.py`, to `crates/desktop/build.rs` and to
`Type` in `crates/desktop/src/design/theme.rs`.
