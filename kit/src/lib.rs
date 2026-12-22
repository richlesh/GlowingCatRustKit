//! Shared building blocks for the Glowing Cat Rust + Slint apps
//! (CompareCaracal, SpaceServal, TagTiger, …): the settings file, the license
//! check and donation-splash counter, theme and font size, the user's OS
//! accent colors, the user's Highlight color, and links. The shared Slint theme and dialogs are in the
//! `ui/` folder, compiled into each app by `glowingcat-rust-kit-build`.
//!
//! See `PLAN.md` in the repository for what moves here and in which order.

pub mod browser;
pub mod highlight;
pub mod license;
pub mod paths;
pub mod settings;
pub mod sys_colors;

pub use settings::{AppSettings, Settings};
