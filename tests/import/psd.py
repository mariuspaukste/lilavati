"""Makes card.psd: a small Photoshop file with a plain layer, a round picture
called {photo}, a drawn shape, words with a field, and a hidden group."""
import struct as s, sys, os
W, H = 300, 180
u32, i32, u16 = (lambda v: s.pack('>I', v)), (lambda v: s.pack('>i', v)), (lambda v: s.pack('>H', v))
def block(k, d): d += b'\0' * (len(d) % 2); return b'8BIM' + k + u32(len(d)) + d
def uni(t): return u32(len(t)) + t.encode('utf-16-be')
def rle(line):
    out = b''; i = 0
    while i < len(line):
        n = 1
        while n < 128 and i + n < len(line) and line[i + n] == line[i]: n += 1
        out += bytes([257 - n, line[i]]) if n > 1 else bytes([0, line[i]]); i += n
    return out
def layer(name, at, dots=None, flags=0, opacity=255, extra=b''):
    t, l, b, r = at; w, h = r - l, b - t; ch = []
    for k, c in ((-1, 3), (0, 0), (1, 1), (2, 2)):
        if dots:
            rows = [rle(bytes(dots(x, y)[c] for x in range(w))) for y in range(h)]
            d = u16(1) + b''.join(u16(len(q)) for q in rows) + b''.join(rows)
        else: d = u16(0)
        ch.append((k, d))
    n = name.encode('mac-roman', 'replace'); p = bytes([len(n)]) + n; p += b'\0' * (-len(p) % 4)
    ex = u32(0) + u32(0) + p + block(b'luni', uni(name)) + extra
    return (b''.join(i32(v) for v in at) + u16(4) + b''.join(s.pack('>hI', k, len(d)) for k, d in ch) + b'8BIMnorm' + bytes([opacity, 0, flags, 0]) + u32(len(ex)) + ex, b''.join(d for _, d in ch))
def num(k, v): return k + b'doub' + s.pack('>d', v)
def fix(v): return i32(round(v * (1 << 24)))
def knot(kind, x, y): return u16(kind) + (fix(y / H) + fix(x / W)) * 3
color = lambda r, g, b: b'Clr Objc' + num(b'Rd  ', r) + num(b'Grn ', g) + num(b'Bl  ', b)
tri = [(20, 150), (120, 150), (70, 110)]
path = u32(3) + u32(0) + u16(6) + bytes(24) + u16(0) + u16(3) + bytes(22) + b''.join(knot(2, *p) for p in tri)
notes = b'''<< /EngineDict << /Editor << >> /ParagraphRun << /RunArray [ << /ParagraphSheet << /Properties << /Justification 0 >> >> >> ] >>
/StyleRun << /RunArray [ << /StyleSheet << /StyleSheetData << /Font 0 /FontSize 24.0 /FauxBold true /AutoLeading true /FillColor << /Type 1 /Values [ 1.0 1.0 1.0 1.0 ] >> >> >> >> ] >> >> >>'''
words = 'Hello, {guest.name}'
text = u16(1) + b''.join(s.pack('>d', v) for v in (1, 0, 0, 1, 20, 60)) + u16(50) + u32(16) + b'Txt TEXT' + uni(words + '\0') + b'EngineDatatdta' + u32(len(notes)) + notes
def disk(x, y): return (242, 177, 52, 255 if (x - 40) ** 2 + (y - 40) ** 2 < 1600 else 0)
all = [layer('Background', (0, 0, H, W), lambda x, y: (15, 92, 92, 255)),
       layer('{photo}', (20, 200, 100, 280), disk),
       layer('Triangle', (0, 0, 0, 0), extra=block(b'SoCo', color(200, 40, 60)) + block(b'vmsk', path), opacity=128),
       layer(words, (40, 20, 66, 190), extra=block(b'TySh', text)),
       layer('</Layer group>', (0, 0, 0, 0), extra=block(b'lsct', u32(3))),
       layer('never seen', (0, 0, 10, 10), lambda x, y: (255, 0, 0, 255)),
       layer('Notes', (0, 0, 0, 0), flags=2, extra=block(b'lsct', u32(1)))]
info = u16(len(all)) + b''.join(a for a, _ in all) + b''.join(d for _, d in all); info += b'\0' * (len(info) % 2)
body = u32(len(info)) + info + u32(0)
f = b'8BPS' + u16(1) + bytes(6) + u16(3) + u32(H) + u32(W) + u16(8) + u16(3) + u32(0) + u32(0) + u32(len(body)) + body + u16(1) + u16(len(rle(bytes(W)))) * (3 * H) + rle(bytes(W)) * (3 * H)
open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'card.psd'), 'wb').write(f)
