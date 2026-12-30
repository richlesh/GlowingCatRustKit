//! The user's OS accent and selection colors, and the OS default font size.
//!
//! Each platform has its own reader (`macos`, `windows`, `linux`);
//! [`system_colors`] and [`system_font_size`] pick the right one. When the OS
//! colors can't be read, `system_colors` returns `None` and apps fall back to
//! Slint's Palette defaults.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// An sRGB color as 8-bit components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// The OS colors apps theme with: the selection background and text, and the
/// control accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemColors {
    pub highlight: Rgb,
    pub highlight_text: Rgb,
    pub accent: Rgb,
}

impl Rgb {
    /// Black or white, whichever is legible on this color (by perceptual
    /// luminance). Used where the OS gives an accent but no matching text
    /// color, such as the Linux XDG accent-color setting.
    pub fn contrast_text(self) -> Rgb {
        // Rec. 601 luma.
        let l = 0.299 * self.r as f32 + 0.587 * self.g as f32 + 0.114 * self.b as f32;
        if l > 140.0 {
            Rgb { r: 0, g: 0, b: 0 }
        } else {
            Rgb {
                r: 255,
                g: 255,
                b: 255,
            }
        }
    }
}

/// Read the current OS accent and selection colors, or `None` if unavailable.
pub fn system_colors() -> Option<SystemColors> {
    #[cfg(target_os = "macos")]
    {
        macos::system_colors()
    }
    #[cfg(target_os = "windows")]
    {
        windows::system_colors()
    }
    #[cfg(target_os = "linux")]
    {
        linux::system_colors()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

/// The lightest and heaviest "System" font sizes, in logical pixels. The
/// OS's own UI font is used within these; outside them (a desktop set to a
/// very large font, or a reading in the wrong units) it is clamped, so the
/// app's layouts still fit. Larger text is the Large font size setting.
pub const SYSTEM_FONT_MIN_PX: f32 = 11.0;
pub const SYSTEM_FONT_MAX_PX: f32 = 14.0;

/// The OS default UI font size in logical pixels, used for the "System"
/// font size setting, between [`SYSTEM_FONT_MIN_PX`] and
/// [`SYSTEM_FONT_MAX_PX`]. Falls back to 13.0 where it can't be read.
pub fn system_font_size() -> f32 {
    clamp_font(os_font_size())
}

fn clamp_font(px: f32) -> f32 {
    if px.is_finite() {
        px.clamp(SYSTEM_FONT_MIN_PX, SYSTEM_FONT_MAX_PX)
    } else {
        13.0
    }
}

fn os_font_size() -> f32 {
    #[cfg(target_os = "macos")]
    {
        macos::system_font_size().unwrap_or(13.0)
    }
    #[cfg(target_os = "windows")]
    {
        windows::system_font_size().unwrap_or(13.0)
    }
    #[cfg(target_os = "linux")]
    {
        linux::system_font_size().unwrap_or(13.0)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        13.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_text_is_black_on_light_and_white_on_dark() {
        let white = Rgb {
            r: 255,
            g: 255,
            b: 255,
        };
        let black = Rgb { r: 0, g: 0, b: 0 };
        assert_eq!(white.contrast_text(), black);
        assert_eq!(black.contrast_text(), white);
        // A mid blue reads better with white text.
        assert_eq!(
            Rgb {
                r: 0,
                g: 90,
                b: 200
            }
            .contrast_text(),
            white
        );
    }

    #[test]
    fn the_system_font_is_kept_to_a_readable_range() {
        assert_eq!(clamp_font(13.0), 13.0);
        assert_eq!(
            clamp_font(27.0),
            SYSTEM_FONT_MAX_PX,
            "a 9 pt font at 225% scaling"
        );
        assert_eq!(clamp_font(6.0), SYSTEM_FONT_MIN_PX);
        assert_eq!(clamp_font(f32::NAN), 13.0);
    }

    #[test]
    fn readers_do_not_panic() {
        // The values depend on the machine; only check they are sane.
        let px = system_font_size();
        assert!(px > 4.0 && px < 100.0, "{px}");
        let _ = system_colors();
    }
}
