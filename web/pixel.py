"""Makes pixel.ttf, the letters of the tool itself: DejaVu Sans Condensed Bold
as its own hints draw it at nine dots, with each dot a square.
    python3 web/pixel.py /usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-Bold.ttf
"""
import sys, os, unicodedata
from PIL import Image, ImageDraw, ImageFont
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

SIZE, DOT = 9, 100
src = sys.argv[1]
font = ImageFont.truetype(src, SIZE, layout_engine=ImageFont.Layout.BASIC)
has = TTFont(src).getBestCmap()
chars = [*range(0x20, 0x7F), *range(0xA0, 0x180), *map(ord, "–—‘’“”„•…€→←↑↓▾▴▸◂✓✕×")]
chars = [c for c in dict.fromkeys(chars) if c in has]

def outline(on):
    """Edges between a dot and no dot, joined into loops."""
    go = {}
    for x, y in on:
        for a, b, near in (((x, y), (x, y + 1), (x - 1, y)), ((x, y + 1), (x + 1, y + 1), (x, y + 1)), ((x + 1, y + 1), (x + 1, y), (x + 1, y)), ((x + 1, y), (x, y), (x, y - 1))):
            if near not in on: go.setdefault(a, []).append(b)
    while go:
        start = at = next(iter(go)); loop = []; came = None
        while True:
            to = go[at]
            # Where two dots touch at a corner, turn right, so that each keeps its own loop.
            k = 0
            if len(to) > 1 and came:
                d = (at[0] - came[0], at[1] - came[1]); right = (d[1], -d[0])
                k = next((i for i, t in enumerate(to) if (t[0] - at[0], t[1] - at[1]) == right), 0)
            new = to.pop(k)
            if not to: del go[at]
            loop.append(at); came, at = at, new
            if at == start: break
        yield [p for i, p in enumerate(loop) if (p[0] - loop[i - 1][0]) * (loop[(i + 1) % len(loop)][1] - p[1]) != (p[1] - loop[i - 1][1]) * (loop[(i + 1) % len(loop)][0] - p[0])]

low = {}
up, down = font.getmetrics()
glyphs, widths, cmap = {".notdef": TTGlyphPen(None).glyph()}, {".notdef": (5 * DOT, 0)}, {}
for c in chars:
    w = round(font.getlength(chr(c)))
    # Behind an H, so that all stand on the same line.
    lead = round(font.getlength("H"))
    im = Image.new("1", (lead + w + 8, up + down + 8), 0)
    ImageDraw.Draw(im).text((4, up + 4), "H" + chr(c), font=font, fill=1, anchor="ls")
    ImageDraw.Draw(im).rectangle((0, 0, 3 + lead, im.height), fill=0)
    on = {(x - 4 - lead, up + 4 - y - 1) for y in range(im.height) for x in range(im.width) if im.getpixel((x, y))}
    # A letter with something above it stands as low as it does without.
    parts = unicodedata.normalize("NFD", chr(c))
    if len(parts) == 2 and on and c != 0x149 and unicodedata.combining(parts[1]) == 230 and ord(parts[0]) in low:
        by = min(y for _, y in on) - low[ord(parts[0])]
        on = {(x, y - by) for x, y in on}
    if on: low[c] = min(y for _, y in on)
    pen = TTGlyphPen(None)
    for loop in outline(on):
        pen.moveTo((loop[0][0] * DOT, loop[0][1] * DOT))
        for p in loop[1:]: pen.lineTo((p[0] * DOT, p[1] * DOT))
        pen.closePath()
    n = f"u{c:04X}"
    glyphs[n], cmap[c] = pen.glyph(), n
    widths[n] = (w * DOT, min([x for x, _ in on] or [0]) * DOT)
fb = FontBuilder(SIZE * DOT, isTTF=True)
fb.setupGlyphOrder(list(glyphs)); fb.setupCharacterMap(cmap); fb.setupGlyf(glyphs); fb.setupHorizontalMetrics(widths)
fb.setupHorizontalHeader(ascent=up * DOT, descent=-down * DOT)
fb.setupNameTable({"familyName": "Lila Pixel", "styleName": "Bold", "copyright": "Drawn from DejaVu Sans, which comes from Bitstream Vera, copyright 2003 by Bitstream, Inc. Changes are in the public domain."})
fb.setupOS2(sTypoAscender=up * DOT, sTypoDescender=-down * DOT, usWinAscent=up * DOT, usWinDescent=down * DOT); fb.setupPost()
fb.font["head"].created = fb.font["head"].modified = 0
fb.font.recalcTimestamp = False
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "pixel.ttf")
fb.save(out); print(len(chars), "letters,", os.path.getsize(out), "bytes")
