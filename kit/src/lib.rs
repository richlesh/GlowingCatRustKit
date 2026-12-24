//! Shared building blocks for the Glowing Cat Rust + Slint apps
//! (CompareCaracal, SpaceServal, TagTiger, …): the settings file, the license
//! check and donation-splash counter, theme and font size, the user's OS
//! accent colors, the user's Highlight color, links, the macOS menu bar and
//! the macOS launcher shim, and (feature `ai`) the model list of an AI
//! endpoint. The shared Slint theme and dialogs are in the
//! `ui/` folder, compiled into each app by `glowingcat-rust-kit-build`.
//!
//! See `PLAN.md` in the repository for what moves here and in which order.

#[cfg(feature = "ai")]
pub mod ai;
pub mod browser;
pub mod highlight;
pub mod launch;
pub mod license;
#[cfg(target_os = "macos")]
pub mod menu_macos;
pub mod paths;
pub mod settings;
pub mod sys_colors;

pub use settings::{AppSettings, Settings};
