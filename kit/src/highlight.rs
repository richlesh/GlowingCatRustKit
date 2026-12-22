//! The user's Highlight color: checked buttons, selected rows and selected
//! text. Each theme (Light and Dark) has its own, stored as `#RRGGBB`.
//!
//! [`UserHighlight`] is for apps where the highlight follows the OS unless the
//! user picks one (a blank color means "use the system color"). The hex and
//! contrast helpers and [`PRESETS`] serve any app with color settings.

use serde::{Deserialize, Serialize};

/// An sRGB color as `[r, g, b]`.
pub type Rgb = [u8; 3];

/// Colors offered in the palette popup (6 × 4 swatches).
pub const PRESETS: [&str; 24] = [
    "#E53935", "#F85149", "#F0883E", "#FB8C00", "#F2C200", "#E3B341", "#FDD835", "#C0CA33",
    "#43A047", "#3FB950", "#2DA44E", "#00ACC1", "#58A6FF", "#1E88E5", "#1F6FEB", "#5C6BC0",
    "#8E24AA", "#D81B60", "#6D4C41", "#757575", "#9E9E9E", "#BDBDBD", "#455A64", "#000000",
];

/// Parse `#RRGGBB` or `RRGGBB` (any letter case, surrounding spaces ignored).
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 || !t.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// `#RRGGBB`, uppercase.
pub fn to_hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// Black or white, whichever reads better on `bg` (WCAG relative luminance).
pub fn contrast_color(bg: Rgb) -> Rgb {
    let lin = |c: u8| {
        let v = c as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * lin(bg[0]) + 0.7152 * lin(bg[1]) + 0.0722 * lin(bg[2]);
    // Black text wins when the background is brighter than this midpoint.
    if l > 0.179 {
        [0, 0, 0]
    } else {
        [255, 255, 255]
    }
}

/// A Highlight color per theme. Blank means "follow the OS selection color".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserHighlight {
    pub light: String,
    pub dark: String,
}

impl UserHighlight {
    /// True when both themes follow the OS. Apps can skip writing the field
    /// then: `#[serde(default, skip_serializing_if = "UserHighlight::is_unset")]`.
    pub fn is_unset(&self) -> bool {
        self.light.is_empty() && self.dark.is_empty()
    }

    /// The stored text for a theme (blank when following the OS).
    pub fn hex(&self, dark: bool) -> &str {
        if dark {
            &self.dark
        } else {
            &self.light
        }
    }

    /// The chosen color for a theme, or `None` to follow the OS.
    pub fn color(&self, dark: bool) -> Option<Rgb> {
        parse_hex(self.hex(dark))
    }

    /// Set a theme's color from text: a valid color is stored as `#RRGGBB`,
    /// blank text goes back to the OS color. Returns false, changing nothing,
    /// for anything else.
    pub fn set(&mut self, dark: bool, text: &str) -> bool {
        let value = if text.trim().is_empty() {
            String::new()
        } else {
            match parse_hex(text) {
                Some(rgb) => to_hex(rgb),
                None => return false,
            }
        };
        if dark {
            self.dark = value;
        } else {
            self.light = value;
        }
        true
    }

    /// Normalize valid colors to `#RRGGBB` and blank out anything invalid.
    pub fn sanitized(self) -> Self {
        let fix = |s: String| parse_hex(&s).map(to_hex).unwrap_or_default();
        Self {
            light: fix(self.light),
            dark: fix(self.dark),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        assert_eq!(parse_hex("#ff8000"), Some([255, 128, 0]));
        assert_eq!(parse_hex(" 00ff7F "), Some([0, 255, 127]));
        assert_eq!(to_hex([1, 2, 255]), "#0102FF");
        for bad in ["", "#fff", "#12345", "#1234567", "#GGGGGG", "ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
        assert!(PRESETS.iter().all(|p| parse_hex(p).is_some()));
    }

    #[test]
    fn contrast_text_is_readable() {
        assert_eq!(contrast_color([255, 255, 255]), [0, 0, 0]);
        assert_eq!(contrast_color([0, 0, 0]), [255, 255, 255]);
        assert_eq!(contrast_color([0, 0, 255]), [255, 255, 255]);
        assert_eq!(contrast_color([0x3B, 0x6F, 0xD4]), [255, 255, 255]);
        assert_eq!(contrast_color([0xB6, 0xD4, 0xFE]), [0, 0, 0]);
    }

    #[test]
    fn blank_follows_the_os_and_each_theme_is_separate() {
        let mut h = UserHighlight::default();
        assert_eq!(h.color(true), None);
        assert!(h.set(true, "ff8800"));
        assert_eq!(h.dark, "#FF8800");
        assert_eq!(h.color(true), Some([255, 136, 0]));
        assert_eq!(h.color(false), None, "Light is untouched");
        assert!(!h.set(true, "orange"), "invalid text is refused");
        assert_eq!(h.dark, "#FF8800");
        assert!(h.set(true, "  "), "blank goes back to the OS color");
        assert_eq!(h.color(true), None);
    }

    #[test]
    fn sanitizing_normalizes_and_drops_bad_values() {
        let h = UserHighlight {
            light: "abcdef".into(),
            dark: "nope".into(),
        }
        .sanitized();
        assert_eq!(h.light, "#ABCDEF");
        assert_eq!(h.dark, "");
        let missing: UserHighlight = serde_json::from_str("{}").unwrap();
        assert_eq!(missing, UserHighlight::default());
        assert!(missing.is_unset());
        assert!(!h.is_unset());
    }
}
