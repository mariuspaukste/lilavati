//! A color, as `#rgb`, `#rrggbb` or `#rrggbbaa`.

/// 0xRRGGBBAA. Zero alpha means "none".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Color(pub u32);

impl Color {
    pub fn parse(s: &str) -> Result<Color, String> {
        if s == "none" || s == "transparent" {
            return Ok(Color(0));
        }
        let bad = || format!("bad color \"{s}\": use #rgb, #rrggbb, #rrggbbaa or none");
        let h = s.strip_prefix('#').ok_or_else(bad)?;
        if !h.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let v = u32::from_str_radix(h, 16).map_err(|_| bad())?;
        Ok(Color(match h.len() {
            3 => (v >> 8 & 15) * 0x1100_0000 | (v >> 4 & 15) * 0x11_0000 | (v & 15) * 0x1100 | 0xFF,
            6 => v << 8 | 0xFF,
            8 => v,
            _ => return Err(bad()),
        }))
    }
    pub fn css(self) -> String {
        match self.0 & 0xFF {
            0 => "none".into(),
            0xFF => format!("#{:06x}", self.0 >> 8),
            _ => format!("#{:08x}", self.0),
        }
    }
    pub fn visible(self) -> bool {
        self.0 & 0xFF != 0
    }
}
