//! What archives and screen readers ask of a PDF beside its pages: a
//! description in XML (XMP, ISO 16684-1) and what its colors mean (ICC.1).
//! With them files keep to PDF/A-2a (ISO 19005-2) and PDF/UA-1 (ISO 14289-1).

fn escape(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            c if (c as u32) < 0x20 => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

/// `day` as 2026-12-24. Whether the file can be kept as it is for decades
/// depends on its pictures, so that is said only if it is `lasting`.
pub fn describe(title: &str, [author, subject, keywords]: &[&str; 3], day: Option<&str>, part_of: Option<u8>) -> String {
    let mut o = String::from("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    let mut part = |name: &str, at: &str, body: &str| o.push_str(&format!("<rdf:Description rdf:about=\"\" xmlns:{name}=\"{at}\">{body}</rdf:Description>\n"));
    let given = |s: &str, f: &str| if s.is_empty() { String::new() } else { f.replace('$', &escape(s)) };
    part("dc", "http://purl.org/dc/elements/1.1/", &(given(title, "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">$</rdf:li></rdf:Alt></dc:title>")
        + &given(author, "<dc:creator><rdf:Seq><rdf:li>$</rdf:li></rdf:Seq></dc:creator>") + &given(subject, "<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">$</rdf:li></rdf:Alt></dc:description>")));
    part("pdf", "http://ns.adobe.com/pdf/1.3/", &(given(keywords, "<pdf:Keywords>$</pdf:Keywords>") + "<pdf:Producer>Lilavati</pdf:Producer>"));
    if let Some(d) = day {
        part("xmp", "http://ns.adobe.com/xap/1.0/", &format!("<xmp:CreateDate>{d}T00:00:00Z</xmp:CreateDate>"));
    }
    part("pdfuaid", "http://www.aiim.org/pdfua/ns/id/", "<pdfuaid:part>1</pdfuaid:part>");
    if let Some(n) = part_of {
        part("pdfaid", "http://www.aiim.org/pdfa/ns/id/", &format!("<pdfaid:part>{n}</pdfaid:part><pdfaid:conformance>A</pdfaid:conformance>"));
        // PDF/A doesn't know PDF/UA's mark, so it has to be explained.
        o.push_str("<rdf:Description rdf:about=\"\" xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\" xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\" xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\"><pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType=\"Resource\"><pdfaSchema:schema>PDF/UA identification</pdfaSchema:schema><pdfaSchema:namespaceURI>http://www.aiim.org/pdfua/ns/id/</pdfaSchema:namespaceURI><pdfaSchema:prefix>pdfuaid</pdfaSchema:prefix><pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType=\"Resource\"><pdfaProperty:name>part</pdfaProperty:name><pdfaProperty:valueType>Integer</pdfaProperty:valueType><pdfaProperty:category>internal</pdfaProperty:category><pdfaProperty:description>Part of ISO 14289 that the file keeps to</pdfaProperty:description></rdf:li></rdf:Seq></pdfaSchema:property></rdf:li></rdf:Bag></pdfaExtension:schemas></rdf:Description>\n");
    }
    o.push_str("</rdf:RDF></x:xmpmeta>\n<?xpacket end=\"w\"?>");
    o
}

/// sRGB (IEC 61966-2-1) as an ICC profile, version 4.
pub fn srgb() -> Vec<u8> {
    let fixed = |v: &[f64]| -> Vec<u8> { v.iter().flat_map(|v| ((v * 65536.0).round() as i32).to_be_bytes()).collect() };
    let made = |kind: &[u8], body: Vec<u8>| [kind, &[0; 4], &body].concat();
    let text = |s: &str| {
        let s: Vec<u8> = s.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let head = [1u32, 12, 0x656E_5553, s.len() as u32, 28].iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
        made(b"mluc", [head, s].concat())
    };
    let xyz = |v: [f64; 3]| made(b"XYZ ", fixed(&v));
    let curve = made(b"para", [vec![0, 3, 0, 0], fixed(&[2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045])].concat());
    // Colors are given as they look under D50, the light of the print trade.
    let parts: [(&[&[u8; 4]], Vec<u8>); 8] = [
        (&[b"desc"], text("sRGB")),
        (&[b"cprt"], text("CC0")),
        (&[b"wtpt"], xyz([0.9642, 1.0, 0.8249])),
        (&[b"chad"], made(b"sf32", fixed(&[1.04788, 0.02292, -0.05022, 0.02959, 0.99048, -0.01707, -0.00925, 0.01508, 0.75168]))),
        (&[b"rXYZ"], xyz([0.43607, 0.22249, 0.01392])),
        (&[b"gXYZ"], xyz([0.38515, 0.71687, 0.09708])),
        (&[b"bXYZ"], xyz([0.14307, 0.06061, 0.7141])),
        (&[b"rTRC", b"gTRC", b"bTRC"], curve),
    ];
    let count: usize = parts.iter().map(|p| p.0.len()).sum();
    let (mut list, mut body) = ((count as u32).to_be_bytes().to_vec(), vec![]);
    for (names, b) in &parts {
        let at = 132 + 12 * count + body.len();
        for n in *names {
            list.extend_from_slice(*n);
            list.extend((at as u32).to_be_bytes());
            list.extend((b.len() as u32).to_be_bytes());
        }
        body.extend_from_slice(b);
        body.resize(body.len().next_multiple_of(4), 0);
    }
    let mut head = vec![0u8; 128];
    head[..4].copy_from_slice(&((132 + 12 * count + body.len()) as u32).to_be_bytes());
    head[8..12].copy_from_slice(&[4, 0x30, 0, 0]);
    head[12..24].copy_from_slice(b"mntrRGB XYZ ");
    head[24..36].copy_from_slice(&[7, 0xEA, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0]);
    head[36..40].copy_from_slice(b"acsp");
    head[68..80].copy_from_slice(&fixed(&[0.9642, 1.0, 0.8249]));
    [head, list, body].concat()
}
