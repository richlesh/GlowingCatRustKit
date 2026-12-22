//! Macros that connect the kit's Slint library to an app's window.
//!
//! Slint generates the `Kit` global and the window type inside each app, so
//! this crate can't name them. These macros expand in the app instead, where
//! those types exist. The app re-exports the global from its main `.slint`
//! file (`export { Kit } from "@glowingcat/kit.slint";`).

/// Fill in the kit's `Kit` global from an [`AppInfo`](crate::AppInfo) and
/// make its links open in the browser.
///
/// ```ignore
/// glowingcat_rust_kit::wire_kit!(window, Kit, APP_INFO);
/// ```
#[macro_export]
macro_rules! wire_kit {
    ($window:expr, $kit:ident, $info:expr) => {{
        use slint::ComponentHandle as _;
        let info: $crate::AppInfo = $info;
        let kit = $window.global::<$kit>();
        kit.set_app_name(info.name.into());
        kit.set_version(info.version.into());
        kit.set_website(info.website.into());
        kit.set_issues(info.issues.into());
        kit.on_open_url(|url| {
            if let Err(e) = $crate::browser::open(url.as_str()) {
                eprintln!("could not open {url}: {e}");
            }
        });
    }};
}
