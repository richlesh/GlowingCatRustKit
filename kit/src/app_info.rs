//! What the kit needs to know about an app to fill in shared dialogs.

/// An app's name, version and links, as shown in the About and Splash dialogs.
#[derive(Clone, Copy, Debug)]
pub struct AppInfo {
    /// Display name, e.g. "CompareCaracal".
    pub name: &'static str,
    /// Version, usually `env!("CARGO_PKG_VERSION")`.
    pub version: &'static str,
    /// Product page, e.g. "https://glowingcat.com/CompareCaracal.html".
    pub website: &'static str,
    /// Where to report problems, e.g. the GitHub issues page.
    pub issues: &'static str,
}
