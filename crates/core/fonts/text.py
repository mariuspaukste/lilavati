"""Makes the built-in text fonts from Liberation 2 (OFL): the letters that they
have, and those given here. Widths, outlines and kerning stay as they are.
    python3 text.py FOLDER_OF_LIBERATION
"""
import sys
from pathlib import Path
from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).parent
# Hebrew letters and signs, and the shekel.
MORE = [*range(0x5D0, 0x5EB), 0x5BE, 0x5F3, 0x5F4, 0x20AA]
for own, name in {'sans': 'Sans', 'serif': 'Serif', 'mono': 'Mono'}.items():
    for style in 'Regular', 'Bold':
        to = HERE / f'{own}-{style.lower()}.ttf'
        old, font = TTFont(to), TTFont(Path(sys.argv[1]) / f'Liberation{name}-{style}.ttf')
        o = subset.Options()
        o.legacy_kern, o.layout_features, o.hinting, o.notdef_outline, o.name_IDs, o.glyph_names = 'kern' in old, [], False, True, [1, 2], False
        o.drop_tables += ['GPOS', 'GSUB', 'GDEF', 'FFTM', 'DSIG', 'gasp', 'STAT']
        s = subset.Subsetter(o)
        s.populate(unicodes=[*old.getBestCmap(), *MORE])
        s.subset(font)
        for t in set(font.keys()) - set(old.keys()):
            if t != 'GlyphOrder': del font[t]
        # A changed font may not be called Liberation, so it keeps the name that it has here.
        font['name'] = old['name']
        font.save(to)
        new = TTFont(to)
        a, b = old.getBestCmap(), new.getBestCmap()
        assert all(old['hmtx'][a[c]] == new['hmtx'][b[c]] for c in a), own
        assert not o.legacy_kern or len(new['kern'].kernTables[0].kernTable) >= len(old['kern'].kernTables[0].kernTable)
        print(to.name, len(a), '->', len(b), to.stat().st_size)
