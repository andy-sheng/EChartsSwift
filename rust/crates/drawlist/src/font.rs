//! The font of a text.
//!
//! Drawing and measuring have to agree on the font, or the layout reserves another width than the glyphs take. So there is
//! one place that reads CSS fonts, and each platform has one function from here to its font type.

/// What a CSS family means on every platform. The faces are the choice of the platform.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Family {
    SansSerif,
    Serif,
    Monospace,
    Named(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    pub size: f64,
    pub family: Family,
    pub bold: bool,
    pub italic: bool,
}

impl Font {
    /// Reads a CSS font, for example `italic bold 12px sans-serif`. The default font for an empty string.
    ///
    /// It looks for a size in pixels and for bold and italic in front of it, and takes the rest as the family.
    pub fn parse(css: &str) -> Font {
        let mut font = Font { size: 12.0, family: Family::SansSerif, bold: false, italic: false };
        let mut rest = css.trim_start();
        while !rest.is_empty() {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let token = rest[..end].to_ascii_lowercase();
            rest = rest[end..].trim_start();
            // `12px`, or `12px/14` with a line height
            let size = token.split('/').next().and_then(|t| t.strip_suffix("px")).and_then(|t| t.parse::<f64>().ok());
            if let Some(size) = size {
                if size > 0.0 {
                    font.size = size;
                }
                if !rest.is_empty() {
                    font.family = Font::family(rest.trim_end());
                }
                break;
            }
            match &*token {
                "bold" | "bolder" => font.bold = true,
                "italic" | "oblique" => font.italic = true,
                _ => font.bold |= token.parse::<f64>().is_ok_and(|weight| weight >= 600.0),
            }
        }
        font
    }

    /// The first family of a CSS list. A list with a generic family means that one.
    fn family(css: &str) -> Family {
        let lower = css.to_ascii_lowercase();
        if lower.contains("sans-serif") {
            Family::SansSerif
        } else if lower.contains("mono") {
            Family::Monospace
        } else if lower.contains("serif") {
            Family::Serif
        } else {
            let first = css.split(',').next().unwrap_or(css);
            Family::Named(first.trim_matches([' ', '\'', '"']).to_string())
        }
    }

    /// 1 bold, 2 italic
    pub fn flags(&self) -> u32 {
        self.bold as u32 | (self.italic as u32) << 1
    }

    /// The number of the family and its name, which is empty unless the family is `Named`.
    pub fn family_code(&self) -> (u32, &str) {
        match &self.family {
            Family::SansSerif => (0, ""),
            Family::Serif => (1, ""),
            Family::Monospace => (2, ""),
            Family::Named(name) => (3, name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_fonts() {
        let font = Font::parse("italic bold 12.5px/14px Helvetica Neue, Arial");
        assert_eq!(font, Font { size: 12.5, family: Family::Named("Helvetica Neue".into()), bold: true, italic: true });
        let font = Font::parse("normal 700 20px \"Microsoft YaHei\", sans-serif");
        assert_eq!(font, Font { size: 20.0, family: Family::SansSerif, bold: true, italic: false });
        assert_eq!(Font::parse(""), Font::parse("12px sans-serif"));
        assert_eq!(Font::parse("400 9px monospace").family, Family::Monospace);
    }
}
