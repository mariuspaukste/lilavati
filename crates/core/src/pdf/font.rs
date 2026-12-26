//! Fonts inside a PDF, with only the letters that are used.
use super::objects::Out;
use crate::font::{of_file, u16be, u32be, Font};
use std::collections::BTreeMap;
use std::fmt::Write;

pub(super) fn write_font(out: &mut Out, file: usize, used: &BTreeMap<u16, char>) -> usize {
    let f = of_file(file);
    let own = crate::fonts::list().into_iter().find_map(|(n, files)| files.into_iter().find(|x| x.0 == file).map(|x| (n, x.1, x.2)));
    let bold = own.map_or(file % 2 == 1, |o| o.1);
    let name = match own {
        Some((n, bold, italic)) => format!("LILAVA+{}{}", n.chars().filter(char::is_ascii_alphanumeric).collect::<String>(), ["", "-Bold", "-Italic", "-BoldItalic"][bold as usize + 2 * italic as usize]),
        None => format!("LILAVA+Lila{}{}", ["Sans", "Serif", "Mono", "Math"][file.min(6) / 2], if bold { "-Bold" } else { "" }),
    };
    let (id, cid, desc, data, uni) = (out.id(), out.id(), out.id(), out.id(), out.id());
    let bytes = subset(f, used);
    out.stream(data, &format!("/Length1 {}", bytes.len()), &bytes);
    let k = |v: f32| (v * 1000.0).round();
    out.obj(desc, &format!(
        "<</Type/FontDescriptor/FontName/{name}/Flags {}/FontBBox[{} {} {} {}]/ItalicAngle 0/Ascent {}/Descent {}/CapHeight 700/StemV {}/FontFile2 {data} 0 R>>",
        if own.is_some() { 4 } else { [4, 6, 5, 4][file.min(6) / 2] }, k(f.bbox[0]), k(f.bbox[1]), k(f.bbox[2]), k(f.bbox[3]), k(f.ascent), k(f.descent), if bold { 140 } else { 80 }
    ));
    let widths: String = used.keys().map(|g| format!("{g}[{}]", k(f.glyph_width(*g)))).collect();
    out.obj(cid, &format!(
        "<</Type/Font/Subtype/CIDFontType2/BaseFont/{name}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {desc} 0 R/CIDToGIDMap/Identity/DW 600/W[{widths}]>>"
    ));
    let mut m = String::from("/CIDInit/ProcSet findresource begin 12 dict begin begincmap/CMapName/L def/CMapType 2 def\n1 begincodespacerange<0000><FFFF>endcodespacerange\n");
    let list: Vec<_> = used.iter().filter(|(g, _)| **g != 0).collect();
    for part in list.chunks(100) {
        let _ = writeln!(m, "{} beginbfchar", part.len());
        for (g, c) in part {
            let _ = write!(m, "<{g:04X}><");
            let said = crate::bidi::meant(**c).unwrap_or_else(|| crate::math::meant(**c).to_string());
            for u in said.encode_utf16() {
                let _ = write!(m, "{u:04X}");
            }
            m.push_str(">\n");
        }
        m.push_str("endbfchar\n");
    }
    m.push_str("endcmap CMapName currentdict/CMap defineresource pop end end");
    out.stream(uni, "", m.as_bytes());
    out.obj(id, &format!("<</Type/Font/Subtype/Type0/BaseFont/{name}/Encoding/Identity-H/DescendantFonts[{cid} 0 R]/ToUnicode {uni} 0 R>>"));
    id
}

/// The font with every unused outline dropped. Glyph numbers stay the same.
pub(super) fn subset(f: &Font, used: &BTreeMap<u16, char>) -> Vec<u8> {
    let (head, loca, glyf) = (f.table(b"head"), f.table(b"loca"), f.table(b"glyf"));
    let long = u16be(head, 50) == 1;
    let n = u16be(f.table(b"maxp"), 4) as usize;
    let at = |g: usize| if long { u32be(loca, g * 4) as usize } else { u16be(loca, g * 2) as usize * 2 };
    let mut keep = vec![false; n];
    let mut todo: Vec<usize> = used.keys().map(|g| *g as usize).chain([0]).collect();
    while let Some(g) = todo.pop() {
        if g >= n || std::mem::replace(&mut keep[g], true) {
            continue;
        }
        let b = &glyf[at(g)..at(g + 1)];
        // Accented letters are built from other glyphs, which must stay too.
        if b.len() > 10 && u16be(b, 0) & 0x8000 != 0 {
            let mut i = 10;
            loop {
                let flags = u16be(b, i);
                todo.push(u16be(b, i + 2) as usize);
                i += 4 + if flags & 1 != 0 { 4 } else { 2 };
                i += if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 };
                if flags & 0x20 == 0 {
                    break;
                }
            }
        }
    }
    let (mut g2, mut l2) = (vec![], vec![]);
    for g in 0..n {
        l2.extend((g2.len() as u32).to_be_bytes());
        if keep[g] {
            g2.extend_from_slice(&glyf[at(g)..at(g + 1)]);
            g2.resize(g2.len().next_multiple_of(4), 0);
        }
    }
    l2.extend((g2.len() as u32).to_be_bytes());
    let mut h2 = head.to_vec();
    h2[50..52].copy_from_slice(&1u16.to_be_bytes());
    let tables: [(&[u8; 4], &[u8]); 7] = [
        (b"cmap", f.table(b"cmap")), (b"glyf", &g2), (b"head", &h2), (b"hhea", f.table(b"hhea")),
        (b"hmtx", f.table(b"hmtx")), (b"loca", &l2), (b"maxp", f.table(b"maxp")),
    ];
    let mut out = vec![0, 1, 0, 0, 0, 7, 0, 64, 0, 2, 0, 48];
    let mut off = 12 + 16 * tables.len();
    for (tag, b) in &tables {
        let sum = b.chunks(4).fold(0u32, |s, c| {
            let mut w = [0; 4];
            w[..c.len()].copy_from_slice(c);
            s.wrapping_add(u32::from_be_bytes(w))
        });
        out.extend_from_slice(*tag);
        out.extend(sum.to_be_bytes());
        out.extend((off as u32).to_be_bytes());
        out.extend((b.len() as u32).to_be_bytes());
        off += b.len().next_multiple_of(4);
    }
    for (_, b) in &tables {
        out.extend_from_slice(b);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}
