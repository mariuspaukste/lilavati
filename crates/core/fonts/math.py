#!/usr/bin/env python3
"""Makes math.ttf from STIX Two Math (source/STIXTwoMath.input.ttf of
github.com/stipub/stixfonts, version 2): only the signs that formulas use here,
with the shapes of letters where plain letters are, and the taller variants
of brackets and sums in the private area. Needs fonttools.

    python3 math.py STIXTwoMath.input.ttf math.ttf
"""
import sys
from fontTools.ttLib import TTFont, newTable
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable
from fontTools import subset

t = TTFont(sys.argv[1])
c = t.getBestCmap()
order = set(t.getGlyphOrder())
m = {}
for i in range(26):
    m[0x41 + i] = c[0x1D434 + i]
    m[0x61 + i] = c.get(0x1D44E + i) or c[0x210E]
    script = {1: 0x212C, 4: 0x2130, 5: 0x2131, 7: 0x210B, 8: 0x2110, 11: 0x2112, 12: 0x2133, 17: 0x211B}
    double = {2: 0x2102, 7: 0x210D, 13: 0x2115, 15: 0x2119, 16: 0x211A, 17: 0x211D, 25: 0x2124}
    m[0xE100 + i] = c[script.get(i, 0x1D49C + i)]
    m[0xE120 + i] = c[double.get(i, 0x1D538 + i)]
    m[0xE140 + i] = c[{2: 0x212D, 7: 0x210C, 8: 0x2111, 17: 0x211C, 25: 0x2128}.get(i, 0x1D504 + i)]
for i in range(25):
    m[0x3B1 + i] = c[0x1D6FC + i]
for i, ch in enumerate("ϵϑϰϕϱϖ"):
    m[ord(ch)] = c[0x1D716 + i]
plain = "0123456789 +-=<>()[]{}|/!,.:;?*'%&ΓΔΘΛΞΠΣΥΦΨΩ∂∇∞∑∏∐∫∬∭∮⋃⋂⋁⋀⨁⨂√±∓×÷⋅∗∘∙•⊕⊖⊗⊙∩∪⊎∧∨∖†‡⋆⋄≤≥≪≫≠≡≢≈≃≅∼≁∝⊂⊃⊆⊇⊄∈∋∉⊢⊣⊨⊥∣∥≺≻⪯⪰≐≜←→↔⇐⇒⇔↦↑↓⟵⟶⟷⟸⟹⟺↪↗↘⇌∀∃∄¬∅ℓℏℜℑ℘ℵ′″‴∴∵…⋯⋮⋱∠△□◇♠♣♥♦⟨⟩⌊⌋⌈⌉‖−°ȷı"
for ch in plain:
    if ord(ch) in c: m[ord(ch)] = c[ord(ch)]
    else: print("lacks", ch)
for u in (0x302, 0x303, 0x307, 0x308, 0x30C, 0x306, 0x20D7, 0x2DC, 0x2C6):
    if u in c: m[u] = c[u]
for i, ch in enumerate("∑∏∐∫∬∭∮⋃⋂⋁⋀⨁⨂"):
    g = c[ord(ch)] + ".s1"
    if g in order: m[0xE200 + i] = g
    else: print("no large", ch)
for i, ch in enumerate("()[]{}⟨⟩|‖⌊⌋⌈⌉/\\√"):
    for k, s in enumerate((1, 2, 3, 4, 6, 8, 10, 12)):
        g = f"{c[ord(ch)]}.s{s}"
        if g in order: m[0xE300 + i * 8 + k] = g
o = subset.Options()
o.layout_features = []
o.drop_tables += ["MATH", "GPOS", "GSUB", "GDEF", "DSIG", "gasp", "fpgm", "prep", "cvt "]
o.hinting = False
o.notdef_outline = True
o.glyph_names = False
s = subset.Subsetter(o)
s.populate(glyphs=set(m.values()))
s.subset(t)
table = CmapSubtable.newSubtable(4)
table.platformID, table.platEncID, table.language, table.cmap = 3, 1, 0, m
t["cmap"] = newTable("cmap")
t["cmap"].tableVersion, t["cmap"].tables = 0, [table]
for n in list(t["name"].names):
    if n.nameID in (1, 3, 4, 16): n.string = "Lila Math"
    elif n.nameID == 6: n.string = "LilaMath"
    elif n.nameID not in (0, 2, 5, 13, 14): t["name"].names.remove(n)
t["post"].formatType = 3.0
t.save(sys.argv[2])
print(len(m), "signs")
