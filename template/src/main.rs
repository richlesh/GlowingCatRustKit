//! A minimal Glowing Cat app built on GlowingCatRustKit. It shows how an app
//! wires the kit in, and it is where the kit's UI is tested.

use glowingcat_rust_kit as kit;
use serde::{Deserialize, Serialize};
use slint::ComponentHandle;

slint::include_modules!();

const APP_INFO: kit::AppInfo = kit::AppInfo {
    name: "Template",
    version: env!("CARGO_PKG_VERSION"),
    website: "https://glowingcat.com",
    issues: "https://github.com/richlesh/GlowingCatRustKit/issues",
};

/// The app's own settings, stored next to the kit's in one file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub greeting: String,
}

impl kit::AppSettings for Prefs {
    const SLUG: &'static str = "glowingcat-template";
    // A real app uses the salt from its git-ignored license.rs.
    const LICENSE_SALT: &'static str = "template-salt";
}

pub type Settings = kit::Settings<Prefs>;

fn build_window() -> Result<MainWindow, slint::PlatformError> {
    let window = MainWindow::new()?;
    kit::wire_kit!(window, Kit, APP_INFO);
    Ok(window)
}

fn main() -> Result<(), slint::PlatformError> {
    let settings = Settings::load();
    let window = build_window()?;
    if !settings.greeting.is_empty() {
        println!("{}", settings.greeting);
    }
    window.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use i_slint_backend_testing::ElementHandle;

    fn window() -> MainWindow {
        i_slint_backend_testing::init_no_event_loop();
        let w = build_window().unwrap();
        w.show().unwrap();
        w
    }

    #[test]
    fn the_kit_about_dialog_opens_from_the_app_and_shows_the_app_info() {
        let w = window();
        let kit = w.global::<Kit>();
        assert_eq!(kit.get_app_name(), "Template");
        assert!(!kit.get_show_about());
        assert!(
            ElementHandle::find_by_accessible_label(&w, "Report a Problem")
                .next()
                .is_none()
        );
        let about = ElementHandle::find_by_accessible_label(&w, "About")
            .next()
            .expect("the app's About button");
        about.invoke_accessible_default_action();
        assert!(kit.get_show_about());
        let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
        assert!(ElementHandle::find_by_accessible_label(&w, &version)
            .next()
            .is_some());
        // OK, a kit button, closes the kit dialog.
        ElementHandle::find_by_accessible_label(&w, "OK")
            .next()
            .unwrap()
            .invoke_accessible_default_action();
        assert!(!kit.get_show_about());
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
