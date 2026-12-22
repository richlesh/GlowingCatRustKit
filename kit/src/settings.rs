//! The settings file every Glowing Cat app keeps:
//! `~/.config/glowingcat/<slug>-settings.json`.
//!
//! [`Settings<T>`] holds the fields every app has (license, use counter,
//! theme, font size). `T` is the app's own fields; they are stored at the top
//! level of the same JSON object, so the file looks exactly as it did before
//! the kit, and older app versions can still read it.
//!
//! ```ignore
//! #[derive(Clone, Debug, Serialize, Deserialize)]
//! pub struct Prefs {
//!     #[serde(default)]
//!     pub show_network_shares: bool,
//! }
//!
//! impl kit::AppSettings for Prefs {
//!     const SLUG: &'static str = "spaceserval";
//!     const LICENSE_SALT: &'static str = crate::license::LICENSE_SALT;
//! }
//!
//! pub type Settings = kit::Settings<Prefs>;
//! let mut s = Settings::load();
//! s.show_network_shares = true; // the app's fields, through Deref
//! s.save()?;
//! ```

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;

use crate::license;
use crate::paths;

/// What the kit needs to know about an app's own settings.
///
/// Every field of the implementing type must have a serde default, so a
/// missing or older settings file still loads.
pub trait AppSettings: Serialize + DeserializeOwned + Clone {
    /// File-name stem: the file is `<SLUG>-settings.json`.
    const SLUG: &'static str;
    /// The app's secret license salt (from its git-ignored `license.rs`).
    const LICENSE_SALT: &'static str;
    /// Fix up values after loading (for example, fill in blank colors).
    fn sanitize(&mut self) {}

    /// Every field's serde default (as if the file were `{}`), sanitized.
    /// Lets apps write `Prefs { use_trash: false, ..Prefs::defaults() }`.
    fn defaults() -> Self
    where
        Self: Sized,
    {
        let mut s: Self = serde_json::from_str("{}")
            .expect("every AppSettings field needs a serde default, so `{}` must deserialize");
        s.sanitize();
        s
    }
}

/// Fixed font-size tiers, in logical pixels.
pub const SMALL_FONT_PX: f32 = 12.0;
pub const MEDIUM_FONT_PX: f32 = 15.0;
pub const LARGE_FONT_PX: f32 = 18.0;

/// The shared settings plus the app's own (`app`, also reachable directly
/// through `Deref`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: DeserializeOwned"))]
pub struct Settings<T> {
    /// Saved license key (no dashes, uppercase); empty if unlicensed.
    #[serde(default)]
    pub license_key: String,
    /// Email the license key was issued to.
    #[serde(default)]
    pub license_email: String,
    /// How many times the app's main action was used; drives the donation
    /// splash (see [`Settings::register_use`]). TagTiger stored this as
    /// `tag_count`, which is still read.
    #[serde(default, alias = "tag_count")]
    pub use_count: u64,
    /// "Light" or "Dark". Anything but "Light" counts as Dark, the original
    /// look, so older files without this field stay Dark.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// "System", "Small", "Medium" or "Large".
    #[serde(default = "default_font_size")]
    pub font_size: String,
    /// The app's own settings, stored at the top level of the file.
    #[serde(flatten)]
    pub app: T,
}

fn default_theme() -> String {
    "Dark".to_string()
}

fn default_font_size() -> String {
    "System".to_string()
}

impl<T: AppSettings> Default for Settings<T> {
    /// Every field's serde default (as if the file were `{}`), sanitized.
    fn default() -> Self {
        let mut s: Settings<T> = serde_json::from_str("{}")
            .expect("every AppSettings field needs a serde default, so `{}` must deserialize");
        s.app.sanitize();
        s
    }
}

impl<T> Deref for Settings<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.app
    }
}

impl<T> DerefMut for Settings<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.app
    }
}

impl<T: AppSettings> Settings<T> {
    /// `~/.config/glowingcat/<slug>-settings.json`. Creates the folder (0700
    /// on Unix) and moves an old `~/.<slug>-settings.json` there the first
    /// time.
    pub fn path() -> PathBuf {
        let name = format!("{}-settings.json", T::SLUG);
        let p = paths::config_dir().join(&name);
        paths::migrate_legacy(&paths::home().join(format!(".{name}")), &p);
        p
    }

    /// Read a settings file's text; anything unreadable gives the defaults.
    pub fn from_json(text: &str) -> Self {
        match serde_json::from_str::<Settings<T>>(text) {
            Ok(mut s) => {
                s.app.sanitize();
                s
            }
            Err(_) => Self::default(),
        }
    }

    /// Load the settings, or the defaults if the file is missing or unreadable.
    pub fn load() -> Self {
        match std::fs::read_to_string(Self::path()) {
            Ok(text) => Self::from_json(&text),
            Err(_) => Self::default(),
        }
    }

    /// The settings as pretty-printed JSON.
    pub fn to_json(&self) -> std::io::Result<String> {
        serde_json::to_string_pretty(self).map_err(std::io::Error::other)
    }

    /// Write the settings (owner-only, 0600 on Unix).
    pub fn save(&self) -> std::io::Result<()> {
        paths::write_private(&Self::path(), self.to_json()?.as_bytes())
    }

    /// Whether the saved license is valid for this app.
    pub fn is_licensed(&self) -> bool {
        license::is_valid(T::LICENSE_SALT, &self.license_key, &self.license_email)
    }

    /// Count one use of the app's main action. True when the donation splash
    /// is due: every `every`th use, never for licensed users.
    pub fn register_use(&mut self, every: u64) -> bool {
        self.use_count = self.use_count.wrapping_add(1);
        every > 0 && self.use_count % every == 0 && !self.is_licensed()
    }

    /// Whether the theme is Dark (anything other than "Light").
    pub fn theme_is_dark(&self) -> bool {
        !self.theme.eq_ignore_ascii_case("Light")
    }

    /// The font size in pixels: the tiers are Small 12, Medium 15, Large 18;
    /// "System" (and anything unknown) uses `system_px`.
    pub fn font_size_px(&self, system_px: f32) -> f32 {
        match self.font_size.to_ascii_lowercase().as_str() {
            "small" => SMALL_FONT_PX,
            "medium" => MEDIUM_FONT_PX,
            "large" => LARGE_FONT_PX,
            _ => system_px,
        }
    }

    /// The Font Size combo index: 0 System, 1 Small, 2 Medium, 3 Large.
    pub fn font_size_index(&self) -> i32 {
        match self.font_size.to_ascii_lowercase().as_str() {
            "small" => 1,
            "medium" => 2,
            "large" => 3,
            _ => 0,
        }
    }

    /// The stored name for a Font Size combo index.
    pub fn font_size_from_index(index: i32) -> String {
        match index {
            1 => "Small",
            2 => "Medium",
            3 => "Large",
            _ => "System",
        }
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SALT: &str = "GlowingCat-Test-Salt";

    /// Shaped like SpaceServal's own fields.
    #[derive(Clone, Debug, Serialize, Deserialize)]
    struct Servalish {
        #[serde(default)]
        show_network_shares: bool,
    }
    impl AppSettings for Servalish {
        const SLUG: &'static str = "kit-test-serval";
        const LICENSE_SALT: &'static str = SALT;
    }

    /// Shaped like TagTiger's own fields.
    #[derive(Clone, Debug, Serialize, Deserialize)]
    struct Tigerish {
        #[serde(default)]
        tmdb_bearer_token: String,
    }
    impl AppSettings for Tigerish {
        const SLUG: &'static str = "kit-test-tiger";
        const LICENSE_SALT: &'static str = SALT;
    }

    /// Shaped like part of CompareCaracal's, with a sanitize step.
    #[derive(Clone, Debug, Serialize, Deserialize)]
    struct Caracalish {
        #[serde(default = "five")]
        hash_cache_max: usize,
        #[serde(default)]
        recent: Vec<(String, String)>,
        #[serde(default)]
        accent: String,
    }
    fn five() -> usize {
        5
    }
    impl AppSettings for Caracalish {
        const SLUG: &'static str = "kit-test-caracal";
        const LICENSE_SALT: &'static str = SALT;
        fn sanitize(&mut self) {
            if self.accent.is_empty() {
                self.accent = "#0000FF".into();
            }
        }
    }

    fn value(json: &str) -> serde_json::Value {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn an_existing_spaceserval_file_loads_and_saves_unchanged() {
        let old = r#"{
            "license_key": "ABCD", "license_email": "a@b.com", "use_count": 7,
            "theme": "Light", "font_size": "Large", "show_network_shares": true
        }"#;
        let s = Settings::<Servalish>::from_json(old);
        assert_eq!(s.use_count, 7);
        assert!(!s.theme_is_dark());
        assert!(s.show_network_shares, "app fields read through Deref");
        assert_eq!(value(&s.to_json().unwrap()), value(old));
    }

    #[test]
    fn tagtiger_tag_count_is_read_as_the_use_counter() {
        let old = r#"{"tag_count": 12, "tmdb_bearer_token": "tok", "theme": "Dark"}"#;
        let s = Settings::<Tigerish>::from_json(old);
        assert_eq!(s.use_count, 12);
        assert_eq!(s.tmdb_bearer_token, "tok");
        let saved = value(&s.to_json().unwrap());
        assert_eq!(saved["use_count"], 12);
        assert_eq!(saved["tmdb_bearer_token"], "tok");
    }

    #[test]
    fn app_fields_sit_at_the_top_level_and_sanitize_runs() {
        let s = Settings::<Caracalish>::from_json(r#"{"recent": [["/l", "/r"]]}"#);
        assert_eq!(s.hash_cache_max, 5, "serde defaults apply");
        assert_eq!(s.accent, "#0000FF", "sanitize ran");
        let saved = value(&s.to_json().unwrap());
        assert_eq!(saved["recent"][0][1], "/r");
        assert!(saved.get("app").is_none(), "no nested `app` object");
    }

    #[test]
    fn missing_or_broken_files_give_defaults() {
        for text in ["{}", "not json", ""] {
            let s = Settings::<Caracalish>::from_json(text);
            assert_eq!(s.theme, "Dark");
            assert_eq!(s.font_size, "System");
            assert_eq!(s.use_count, 0);
            assert_eq!(s.accent, "#0000FF");
        }
        assert!(Settings::<Servalish>::default().theme_is_dark());
        assert_eq!(Caracalish::defaults().accent, "#0000FF");
        assert_eq!(Caracalish::defaults().hash_cache_max, 5);
    }

    #[test]
    fn font_sizes_map_to_pixels_and_indexes_round_trip() {
        let mut s = Settings::<Servalish>::default();
        assert_eq!(s.font_size_px(17.0), 17.0);
        for (name, idx, px) in [("Small", 1, 12.0), ("Medium", 2, 15.0), ("Large", 3, 18.0)] {
            s.font_size = name.into();
            assert_eq!(s.font_size_index(), idx);
            assert_eq!(s.font_size_px(17.0), px);
        }
        for i in 0..=3 {
            s.font_size = Settings::<Servalish>::font_size_from_index(i);
            assert_eq!(s.font_size_index(), i);
        }
    }

    #[test]
    fn license_and_donation_splash_counter() {
        let mut s = Settings::<Servalish>::default();
        assert!(!s.is_licensed());
        let due: Vec<bool> = (0..10).map(|_| s.register_use(5)).collect();
        assert_eq!(due.iter().filter(|d| **d).count(), 2);
        assert!(due[4] && due[9]);
        s.license_email = "user@example.com".into();
        s.license_key =
            crate::license::format_key(&crate::license::expected_key(SALT, "user@example.com"));
        assert!(s.is_licensed());
        assert!(
            (0..10).all(|_| !s.register_use(5)),
            "never for licensed users"
        );
        // Zero turns the splash off.
        assert!(!Settings::<Servalish>::default().register_use(0));
    }

    #[test]
    fn load_and_save_use_the_glowingcat_config_folder() {
        let home = tempfile::tempdir().unwrap();
        paths::set_home_for_thread(Some(home.path().to_path_buf()));
        // An old ~/.<slug>-settings.json is moved into ~/.config/glowingcat.
        std::fs::write(
            home.path().join(".kit-test-serval-settings.json"),
            r#"{"show_network_shares": true}"#,
        )
        .unwrap();
        let mut s = Settings::<Servalish>::load();
        assert!(s.show_network_shares);
        let path = Settings::<Servalish>::path();
        assert_eq!(
            path,
            home.path()
                .join(".config/glowingcat/kit-test-serval-settings.json")
        );
        s.theme = "Light".into();
        s.save().unwrap();
        assert!(!Settings::<Servalish>::load().theme_is_dark());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        paths::set_home_for_thread(None);
    }
}
