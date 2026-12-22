//! A minimal Glowing Cat app built on GlowingCatRustKit. It shows how an app
//! uses the kit's settings, license check, theme and dialogs, and it is where
//! the kit's dialogs are tested.

use glowingcat_rust_kit as kit;
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::rc::Rc;

slint::include_modules!();

/// The app's own settings, stored next to the kit's in one file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub greeting: String,
    /// The Highlight color per theme; blank follows the OS.
    #[serde(default)]
    pub highlight: kit::highlight::UserHighlight,
}

/// A real app uses the salt from its git-ignored license.rs.
const SALT: &str = "template-salt";

impl kit::AppSettings for Prefs {
    const SLUG: &'static str = "glowingcat-template";
    const LICENSE_SALT: &'static str = SALT;
    fn sanitize(&mut self) {
        self.highlight = std::mem::take(&mut self.highlight).sanitized();
    }
}

/// Use the user's Highlight color for the theme, or the OS one when blank.
fn apply_highlight(w: &MainWindow, h: &kit::highlight::UserHighlight, dark: bool) {
    let theme = w.global::<Theme>();
    match h.color(dark) {
        Some(rgb) => {
            let col = |[r, g, b]: kit::highlight::Rgb| {
                slint::Brush::SolidColor(slint::Color::from_rgb_u8(r, g, b))
            };
            theme.set_user_highlight(col(rgb));
            theme.set_user_highlight_text(col(kit::highlight::contrast_color(rgb)));
            theme.set_has_user_highlight(true);
        }
        None => theme.set_has_user_highlight(false),
    }
    w.set_hl_hex(h.hex(dark).into());
    let [r, g, b] = h.color(dark).unwrap_or([128, 128, 128]);
    w.set_hl_color(slint::Color::from_rgb_u8(r, g, b));
}

pub type Settings = kit::Settings<Prefs>;

/// Push the OS selection and accent colors into the kit's Theme.
fn apply_system_colors(w: &MainWindow) {
    if let Some(c) = kit::sys_colors::system_colors() {
        let theme = w.global::<Theme>();
        let col = |c: kit::sys_colors::Rgb| {
            slint::Brush::SolidColor(slint::Color::from_rgb_u8(c.r, c.g, c.b))
        };
        theme.set_sys_highlight(col(c.highlight));
        theme.set_sys_highlight_text(col(c.highlight_text));
        theme.set_sys_accent(col(c.accent));
        theme.set_has_sys_colors(true);
    }
}

fn build_window(
    settings: Settings,
) -> Result<(MainWindow, Rc<RefCell<Settings>>), slint::PlatformError> {
    let w = MainWindow::new()?;
    let settings = Rc::new(RefCell::new(settings));
    w.set_app_version(env!("CARGO_PKG_VERSION").into());
    apply_system_colors(&w);
    {
        let s = settings.borrow();
        w.set_theme_dark(s.theme_is_dark());
        w.set_licensed(s.is_licensed());
        w.set_settings_greeting(s.greeting.clone().into());
        apply_highlight(&w, &s.highlight, s.theme_is_dark());
    }
    let presets: Vec<Swatch> = kit::highlight::PRESETS
        .iter()
        .map(|h| {
            let [r, g, b] = kit::highlight::parse_hex(h).unwrap_or([128, 128, 128]);
            Swatch {
                color: slint::Color::from_rgb_u8(r, g, b),
                hex: (*h).into(),
            }
        })
        .collect();
    w.set_hl_presets(slint::ModelRc::new(slint::VecModel::from(presets)));
    let (weak, s) = (w.as_weak(), settings.clone());
    w.on_hl_edited(move |text| {
        let Some(w) = weak.upgrade() else { return };
        let dark = w.get_theme_dark();
        let mut s = s.borrow_mut();
        if s.highlight.set(dark, text.as_str()) {
            apply_highlight(&w, &s.highlight, dark);
        }
    });
    w.on_open_url(|url| {
        if let Err(e) = kit::browser::open(url.as_str()) {
            eprintln!("could not open {url}: {e}");
        }
    });
    let weak = w.as_weak();
    w.on_license_key_edited(move || {
        let Some(w) = weak.upgrade() else { return };
        let formatted = kit::license::format_key(&w.get_license_key());
        if formatted != w.get_license_key().as_str() {
            w.set_license_key(SharedString::from(formatted.clone()));
        }
        w.set_license_valid(kit::license::is_valid(
            SALT,
            &formatted,
            &w.get_license_email(),
        ));
    });
    let (weak, s) = (w.as_weak(), settings.clone());
    w.on_license_save(move || {
        let Some(w) = weak.upgrade() else { return };
        let mut s = s.borrow_mut();
        s.license_email = w.get_license_email().trim().to_string();
        s.license_key = kit::license::normalize_key(&w.get_license_key());
        w.set_licensed(s.is_licensed());
        w.set_show_license(false);
    });
    let (weak, s) = (w.as_weak(), settings.clone());
    w.on_settings_save(move || {
        let Some(w) = weak.upgrade() else { return };
        let mut s = s.borrow_mut();
        s.theme = if w.get_settings_theme_index() == 1 {
            "Dark"
        } else {
            "Light"
        }
        .into();
        s.font_size = Settings::font_size_from_index(w.get_settings_font_index());
        w.set_show_settings(false);
    });
    Ok((w, settings))
}

fn main() -> Result<(), slint::PlatformError> {
    let (w, settings) = build_window(Settings::load())?;
    w.run()?;
    let _ = settings.borrow().save();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use i_slint_backend_testing::ElementHandle;

    fn window() -> (MainWindow, Rc<RefCell<Settings>>) {
        i_slint_backend_testing::init_no_event_loop();
        let (w, s) = build_window(Settings::default()).unwrap();
        w.show().unwrap();
        (w, s)
    }

    fn press(w: &MainWindow, label: &str) {
        ElementHandle::find_by_accessible_label(w, label)
            .next()
            .unwrap_or_else(|| panic!("no element labelled {label}"))
            .invoke_accessible_default_action();
    }

    fn shown(w: &MainWindow, label: &str) -> bool {
        ElementHandle::find_by_accessible_label(w, label)
            .next()
            .is_some()
    }

    #[test]
    fn about_shows_the_app_and_closes_with_ok() {
        let (w, _) = window();
        assert!(!shown(&w, "Report issues on GitHub"));
        press(&w, "About");
        assert!(w.get_show_about());
        assert!(shown(&w, &format!("Version {}", env!("CARGO_PKG_VERSION"))));
        assert!(shown(&w, "Report issues on GitHub"));
        assert!(!shown(
            &w,
            "Thank you for donating to\nGlowing Cat Software!"
        ));
        press(&w, "OK");
        assert!(!w.get_show_about());
    }

    #[test]
    fn the_splash_asks_for_a_donation_and_closes_with_ok() {
        let (w, _) = window();
        press(&w, "Show Splash");
        assert!(shown(&w, "Donate at Glowing Cat Software"));
        press(&w, "OK");
        assert!(!w.get_show_splash());
    }

    #[test]
    fn a_valid_license_key_is_formatted_saved_and_thanked_for() {
        let (w, s) = window();
        press(&w, "Enter License");
        let email = "user@example.com";
        w.set_license_email(email.into());
        // Typed without dashes and in lower case.
        w.set_license_key(
            kit::license::expected_key(SALT, email)
                .to_lowercase()
                .into(),
        );
        w.invoke_license_key_edited();
        assert!(w.get_license_valid());
        assert_eq!(
            w.get_license_key().len(),
            19,
            "shown as XXXX-XXXX-XXXX-XXXX"
        );
        w.invoke_license_save();
        assert!(!w.get_show_license());
        assert!(s.borrow().is_licensed());
        press(&w, "About");
        assert!(shown(
            &w,
            "Thank you for donating to\nGlowing Cat Software!"
        ));
    }

    #[test]
    fn a_wrong_key_keeps_save_disabled() {
        let (w, _) = window();
        press(&w, "Enter License");
        w.set_license_email("user@example.com".into());
        w.set_license_key("0000-0000-0000-0000".into());
        w.invoke_license_key_edited();
        assert!(!w.get_license_valid());
        press(&w, "Cancel");
        assert!(!w.get_show_license());
    }

    #[test]
    fn settings_show_the_app_rows_and_save_theme_and_font_size() {
        let (w, s) = window();
        w.set_settings_greeting("hello".into());
        press(&w, "Open Settings");
        assert!(shown(&w, "Greeting: hello"), "the app's own row is shown");
        w.set_settings_theme_index(0);
        w.set_settings_font_index(3);
        w.invoke_settings_save();
        assert!(!w.get_show_settings());
        let s = s.borrow();
        assert!(!s.theme_is_dark());
        assert_eq!(s.font_size, "Large");
    }

    #[test]
    fn the_theme_highlight_prefers_the_users_choice_over_the_os() {
        let (w, _) = window();
        let theme = w.global::<Theme>();
        let red = slint::Brush::SolidColor(slint::Color::from_rgb_u8(255, 0, 0));
        let blue = slint::Brush::SolidColor(slint::Color::from_rgb_u8(0, 0, 255));
        theme.set_has_sys_colors(true);
        theme.set_sys_highlight(red.clone());
        assert_eq!(theme.get_highlight(), red);
        theme.set_user_highlight(blue.clone());
        theme.set_has_user_highlight(true);
        assert_eq!(theme.get_highlight(), blue);
    }

    #[test]
    fn the_highlight_row_sets_the_theme_highlight_and_blank_follows_the_os() {
        let (w, s) = window();
        press(&w, "Open Settings");
        assert!(shown(&w, "Choose Highlight color"), "the swatch button");
        let theme = w.global::<Theme>();
        assert!(!theme.get_has_user_highlight());
        w.invoke_hl_edited("#FFFF00".into());
        assert!(theme.get_has_user_highlight());
        let yellow = slint::Brush::SolidColor(slint::Color::from_rgb_u8(255, 255, 0));
        let black = slint::Brush::SolidColor(slint::Color::from_rgb_u8(0, 0, 0));
        assert_eq!(theme.get_highlight(), yellow);
        assert_eq!(theme.get_highlight_text(), black, "readable text on yellow");
        assert_eq!(s.borrow().highlight.dark, "#FFFF00");
        assert_eq!(w.get_hl_hex(), "#FFFF00");
        w.invoke_hl_edited("not a color".into());
        assert_eq!(
            s.borrow().highlight.dark,
            "#FFFF00",
            "bad text changes nothing"
        );
        w.invoke_hl_edited("".into());
        assert!(
            !theme.get_has_user_highlight(),
            "blank goes back to the OS color"
        );
    }

    #[test]
    fn the_app_settings_live_in_the_kit_settings_file() {
        let home = tempfile::tempdir().unwrap();
        kit::paths::set_home_for_thread(Some(home.path().to_path_buf()));
        let mut s = Settings::load();
        s.greeting = "hello".into();
        s.theme = "Light".into();
        s.save().unwrap();
        let text = std::fs::read_to_string(Settings::path()).unwrap();
        assert!(text.contains("\"greeting\": \"hello\""), "{text}");
        assert!(!Settings::load().theme_is_dark());
        kit::paths::set_home_for_thread(None);
    }
}
