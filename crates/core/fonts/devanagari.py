"""Makes the built-in letters for Hindi, Marathi, Nepali and Sanskrit from
Poppins (OFL), with its rules for how they join.
    python3 devanagari.py FOLDER_OF_POPPINS
"""
import sys
from pathlib import Path
from fontTools import subset
from fontTools.ttLib import TTFont

for style in 'Regular', 'Bold':
    font = TTFont(Path(sys.argv[1]) / f'Poppins-{style}.ttf')
    o = subset.Options()
    o.layout_features, o.hinting, o.notdef_outline, o.name_IDs, o.glyph_names = ['*'], False, True, [0, 1, 2, 13, 14], False
    o.drop_tables += ['DSIG', 'gasp', 'STAT']
    s = subset.Subsetter(o)
    s.populate(unicodes=[*range(0x900, 0x980), 0x20, 0x200C, 0x200D, 0x25CC, 0x20B9])
    s.subset(font)
    to = Path(__file__).parent / f'devanagari-{style.lower()}.ttf'
    font.save(to)
    print(to.name, len(font.getBestCmap()), to.stat().st_size)
