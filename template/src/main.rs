//! A minimal Glowing Cat app built on GlowingCatRustKit. It shows how an app
//! uses the kit's settings, license check, theme and dialogs, and it is where
//! the kit's dialogs are tested.

use glowingcat_rust_kit as kit;
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::rc::Rc;
#[cfg(test)]
use std::sync::{Arc, Mutex};

slint::include_modules!();

/// The app's own settings, stored next to the kit's in one file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub greeting: String,
    /// The Highlight color per theme; blank follows the OS.
    #[serde(default)]
    pub highlight: kit::highlight::UserHighlight,
    /// The AI endpoint, API key and model.
    #[serde(default)]
    pub ai: kit::ai::AiSettings,
}

/// A real app uses the salt from its git-ignored license.rs.
const SALT: &str = "template-salt";

impl kit::AppSettings for Prefs {
    const SLUG: &'static str = "glowingcat-template";
    const LICENSE_SALT: &'static str = SALT;
    fn sanitize(&mut self) {
        self.highlight = std::mem::take(&mut self.highlight).sanitized();
        self.ai.sanitize();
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

/// Show the stored AI settings in the Settings rows, with no model list yet.
fn load_ai_rows(w: &MainWindow, ai: &kit::ai::AiSettings) {
    w.set_ai_endpoint(ai.endpoint.clone().into());
    w.set_ai_api_key(ai.api_key.clone().into());
    w.set_ai_model(ai.model.clone().into());
    show_model_choices(w, kit::ai::ModelChoices::from_result(Ok(vec![]), ""));
    w.set_ai_status("".into());
}

/// Fill the Model popup (or put the text field back) and the status line.
fn show_model_choices(w: &MainWindow, choices: kit::ai::ModelChoices) {
    w.set_ai_model_index(choices.index());
    let models: Vec<SharedString> = choices.models.iter().map(SharedString::from).collect();
    w.set_ai_models(slint::ModelRc::new(slint::VecModel::from(models)));
    w.set_ai_status(choices.status.into());
    w.set_ai_status_is_error(choices.is_error);
}

/// List the models at the endpoint typed in the Settings rows, off the UI
/// thread. A newer lookup replaces an older one that is still running.
fn start_ai_lookup(w: &MainWindow, lookup: &kit::ai::ModelLookup) {
    let endpoint = w.get_ai_endpoint().to_string();
    if endpoint.trim().is_empty() {
        lookup.cancel();
        w.set_ai_loading(false);
        load_ai_rows(w, &kit::ai::AiSettings::default());
        w.set_ai_endpoint(endpoint.into());
        return;
    }
    w.set_ai_loading(true);
    let weak = w.as_weak();
    lookup.start(&endpoint, &w.get_ai_api_key(), move |result| {
        let _ = weak.upgrade_in_event_loop(move |w| {
            // The model may have been typed or picked while the lookup ran.
            let current = w.get_ai_model();
            show_model_choices(&w, kit::ai::ModelChoices::from_result(result, &current));
            w.set_ai_loading(false);
        });
    });
}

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
        load_ai_rows(&w, &s.ai);
    }
    let lookup = kit::ai::ModelLookup::new();
    let weak = w.as_weak();
    let l = lookup.clone();
    w.on_ai_lookup(move || {
        if let Some(w) = weak.upgrade() {
            start_ai_lookup(&w, &l);
        }
    });
    let (weak, s) = (w.as_weak(), settings.clone());
    w.on_settings_cancel(move || {
        let Some(w) = weak.upgrade() else { return };
        lookup.cancel();
        w.set_ai_loading(false);
        load_ai_rows(&w, &s.borrow().ai);
    });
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
        s.ai = kit::ai::AiSettings {
            endpoint: w.get_ai_endpoint().to_string(),
            api_key: w.get_ai_api_key().to_string(),
            model: w.get_ai_model().to_string(),
        };
        s.ai.sanitize();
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
    use slint::Model;
    use std::io::{Read, Write};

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
        // Unlicensed: the splash's donation message and link.
        assert!(shown(&w, "Donate at Glowing Cat Software"));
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
        assert!(!shown(&w, "Donate at Glowing Cat Software"));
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

    // ---- the AI endpoint rows ---------------------------------------------

    /// Serve `body` as JSON to every request on a free local port. Returns the
    /// address and the request heads received.
    fn fake_ai_server(body: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 1024];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => buf.extend_from_slice(&chunk[..n]),
                    }
                }
                log.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&buf).to_string());
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (base, seen)
    }

    /// A window for the model lookup tests, which need an event loop to deliver
    /// the answer. The testing backend with an event loop can be set up once
    /// per process, so these tests run one after the other in
    /// `the_model_lookup_fills_the_popup`.
    fn window_with_event_loop() -> (MainWindow, Rc<RefCell<Settings>>) {
        let (w, s) = build_window(Settings::default()).unwrap();
        w.show().unwrap();
        (w, s)
    }

    /// Run the event loop until the running lookup has delivered (at most 10 s).
    fn wait_for_lookup(w: &MainWindow) {
        let weak = w.as_weak();
        let poll = slint::Timer::default();
        poll.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(10),
            move || {
                if !weak.unwrap().get_ai_loading() {
                    slint::quit_event_loop().unwrap();
                }
            },
        );
        let give_up = slint::Timer::default();
        give_up.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_secs(10),
            || slint::quit_event_loop().unwrap(),
        );
        slint::run_event_loop().unwrap();
        assert!(!w.get_ai_loading(), "the lookup did not finish");
    }

    fn popups(w: &MainWindow) -> usize {
        ElementHandle::find_by_element_type_name(w, "ComboBox").count()
    }

    fn model_list(w: &MainWindow) -> Vec<String> {
        w.get_ai_models().iter().map(|m| m.to_string()).collect()
    }

    #[test]
    fn the_model_lookup_fills_the_popup() {
        i_slint_backend_testing::init_integration_test_with_system_time();
        the_model_becomes_a_popup_of_the_models_at_the_endpoint();
        a_local_server_needs_no_key();
        an_unreachable_endpoint_keeps_the_text_field_and_says_why();
    }

    #[test]
    fn the_model_is_a_text_field_until_the_models_are_known() {
        let (w, _) = window();
        press(&w, "Open Settings");
        for label in ["AI endpoint", "AI API key", "AI model name", "Refresh"] {
            assert!(shown(&w, label), "{label}");
        }
        assert_eq!(popups(&w), 2, "only Theme and Font Size are popups");
        assert!(w.get_ai_models().row_count() == 0);
    }

    fn the_model_becomes_a_popup_of_the_models_at_the_endpoint() {
        let (base, seen) =
            fake_ai_server(r#"{"data":[{"id":"mistral:7b"},{"id":"llama3:latest"}]}"#);
        let (w, s) = window_with_event_loop();
        press(&w, "Open Settings");
        w.set_ai_endpoint(base.into());
        w.set_ai_api_key("sk-test".into());
        w.set_ai_model("mistral:7b".into());
        press(&w, "Refresh");
        assert!(w.get_ai_loading(), "the lookup runs in the background");
        wait_for_lookup(&w);

        assert_eq!(model_list(&w), ["llama3:latest", "mistral:7b"]);
        assert_eq!(w.get_ai_model_index(), 1, "the saved model is selected");
        assert_eq!(w.get_ai_status(), "2 models found.");
        assert!(!w.get_ai_status_is_error());
        assert_eq!(popups(&w), 3, "Model is now a popup");
        assert!(!shown(&w, "AI model name"), "the text field is gone");
        let head = seen.lock().unwrap()[0].to_lowercase();
        assert!(head.starts_with("get /v1/models "), "{head}");
        assert!(head.contains("authorization: bearer sk-test"), "{head}");

        w.invoke_settings_save();
        let s = s.borrow();
        assert_eq!(s.ai.model, "mistral:7b");
        assert_eq!(s.ai.api_key, "sk-test");
        assert!(s.ai.is_configured());
    }

    fn a_local_server_needs_no_key() {
        let (base, seen) = fake_ai_server(r#"{"models":[{"name":"llama3:latest"}]}"#);
        let (w, _) = window_with_event_loop();
        press(&w, "Open Settings");
        w.set_ai_endpoint(base.into());
        press(&w, "Refresh");
        wait_for_lookup(&w);
        // The server answered Ollama's own list; "v1/models" gave the same body.
        assert_eq!(model_list(&w), ["llama3:latest"]);
        assert_eq!(w.get_ai_model_index(), -1, "no model chosen yet");
        let head = seen.lock().unwrap()[0].to_lowercase();
        assert!(!head.contains("authorization"), "{head}");
    }

    fn an_unreachable_endpoint_keeps_the_text_field_and_says_why() {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let (w, _) = window_with_event_loop();
        press(&w, "Open Settings");
        w.set_ai_endpoint(format!("http://127.0.0.1:{port}").into());
        w.set_ai_model("my-model".into());
        press(&w, "Refresh");
        wait_for_lookup(&w);
        assert!(model_list(&w).is_empty());
        assert!(w.get_ai_status_is_error());
        assert!(
            w.get_ai_status().starts_with("Can't reach 127.0.0.1:"),
            "{}",
            w.get_ai_status()
        );
        assert!(shown(&w, "AI model name"), "the model can still be typed");
        assert_eq!(w.get_ai_model(), "my-model", "the typed model is kept");
    }

    #[test]
    fn cancel_puts_the_saved_ai_settings_back() {
        let (w, s) = window();
        s.borrow_mut().ai = kit::ai::AiSettings {
            endpoint: "http://localhost:11434".into(),
            api_key: "".into(),
            model: "llama3".into(),
        };
        w.invoke_settings_cancel();
        assert_eq!(w.get_ai_endpoint(), "http://localhost:11434");
        press(&w, "Open Settings");
        w.set_ai_endpoint("http://elsewhere".into());
        w.set_ai_api_key("typed".into());
        press(&w, "Cancel");
        assert_eq!(w.get_ai_endpoint(), "http://localhost:11434");
        assert_eq!(w.get_ai_api_key(), "");
        assert_eq!(w.get_ai_model(), "llama3");
    }

    #[test]
    fn an_empty_endpoint_clears_the_list_without_asking_anyone() {
        let (w, _) = window();
        w.set_ai_models(slint::ModelRc::new(slint::VecModel::from(vec![
            SharedString::from("old"),
        ])));
        w.set_ai_endpoint("  ".into());
        w.invoke_ai_lookup();
        assert!(!w.get_ai_loading());
        assert!(model_list(&w).is_empty());
        assert_eq!(w.get_ai_status(), "");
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
