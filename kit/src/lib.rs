//! Shared building blocks for the Glowing Cat Rust + Slint apps
//! (CompareCaracal, SpaceServal, TagTiger, …): the settings file, the license
//! check and donation-splash counter, theme and font size, the user's OS
//! accent colors, and the glue for the kit's Slint dialogs.
//!
//! See `PLAN.md` in the repository for what moves here and in which order.

mod app_info;
pub mod browser;
pub mod license;
pub mod paths;
pub mod settings;
pub mod sys_colors;
mod ui_glue;

pub use app_info::AppInfo;
pub use settings::{AppSettings, Settings};
