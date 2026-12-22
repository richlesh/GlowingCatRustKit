//! The standard macOS menu bar of a Glowing Cat app, built with [`muda`].
//!
//! Slint 1.18's declarative `MenuBar` always makes its own Application menu
//! and gives no way to put *About…* and *Settings…* in it, so the apps build
//! the menu bar themselves with muda and turn Slint's off. [`standard`] makes
//! the menus every app has (the app menu, Edit and Help); the app inserts its
//! own menus, installs the bar with `init_for_nsapp`, and maps clicks with
//! [`standard_item`].
//!
//! ```ignore
//! use glowingcat_rust_kit::menu_macos::{self, StandardItem};
//! let menu = menu_macos::standard("SpaceServal", menu_macos::Quit::System);
//! menu.insert(&file_menu, 1).unwrap(); // after the app menu
//! menu.init_for_nsapp();
//! // in the muda event handler:
//! match menu_macos::standard_item(event.id.as_ref()) {
//!     Some(StandardItem::About) => window.invoke_open_about(),
//!     // …
//!     None => { /* the app's own items */ }
//! }
//! ```
//!
//! The apps pin muda to the version Slint's winit backend uses (`=0.19.3`),
//! so there is one muda in the build and its global `MenuEvent` channel is
//! shared.

use muda::{
    accelerator::{Accelerator, Code, Modifiers},
    Menu, MenuItem, PredefinedMenuItem, Submenu,
};

const ID_ABOUT: &str = "kit.about";
const ID_SETTINGS: &str = "kit.settings";
const ID_LICENSE: &str = "kit.license";
const ID_QUIT: &str = "kit.quit";
// Cut, Copy, Paste and Select All are custom items: the predefined ones use
// the AppKit responder chain, which never reaches Slint's text fields. The app
// routes them to its own edit callbacks (see the kit's ClipField).
const ID_CUT: &str = "kit.cut";
const ID_COPY: &str = "kit.copy";
const ID_PASTE: &str = "kit.paste";
const ID_SELECT_ALL: &str = "kit.select_all";

/// Which Quit item the app menu gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quit {
    /// The system's Quit, which ends the app at once.
    System,
    /// A Quit item reported as [`StandardItem::Quit`], so the app can refuse
    /// (for example while files are being copied).
    App,
}

/// A standard menu item the user chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardItem {
    About,
    Settings,
    License,
    Quit,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

/// Map a menu event id to the standard item it belongs to; `None` for the
/// app's own items.
pub fn standard_item(id: &str) -> Option<StandardItem> {
    Some(match id {
        ID_ABOUT => StandardItem::About,
        ID_SETTINGS => StandardItem::Settings,
        ID_LICENSE => StandardItem::License,
        ID_QUIT => StandardItem::Quit,
        ID_CUT => StandardItem::Cut,
        ID_COPY => StandardItem::Copy,
        ID_PASTE => StandardItem::Paste,
        ID_SELECT_ALL => StandardItem::SelectAll,
        _ => return None,
    })
}

fn cmd(code: Code) -> Option<Accelerator> {
    Some(Accelerator::new(Some(Modifiers::META), code))
}

/// A menu bar with the app menu (About, Settings…, Services, Hide, Quit), Edit
/// and Help (License Key…). Insert the app's own menus between the app menu
/// (position 0) and Edit, then call `init_for_nsapp` and keep the returned
/// menu alive for the life of the app.
pub fn standard(app_name: &str, quit: Quit) -> Menu {
    standard_parts(app_name, quit, true).menu
}

/// The standard menus, with handles for apps that add to them.
pub struct StandardMenu {
    /// The menu bar. Keep it alive for the life of the app.
    pub menu: Menu,
    /// The Help menu (License Key…), for the app's own Help items.
    pub help: Submenu,
}

/// Like [`standard`], but returns the Help menu too, and leaves out Edit when
/// `with_edit` is false (for an app whose Edit items act on its own content
/// rather than text fields). Without Edit the bar is the app menu then Help,
/// so the app's menus go in from position 1.
pub fn standard_parts(app_name: &str, quit: Quit, with_edit: bool) -> StandardMenu {
    let menu = Menu::new();
    menu.append(&app_menu(app_name, quit, true))
        .expect("add the app menu");

    // ---- Edit: Undo and Redo stay predefined.
    if with_edit {
        add_edit_menu(&menu);
    }

    // ---- Help
    let help_menu = Submenu::new("Help", true);
    help_menu
        .append(&MenuItem::with_id(ID_LICENSE, "License Key…", true, None))
        .expect("build the Help menu");
    menu.append(&help_menu).expect("add the Help menu");

    StandardMenu {
        menu,
        help: help_menu,
    }
}

/// Just the app menu (About, optionally Settings…, Services, Hide, Quit), for
/// an app with no settings or license (the Glowing Cat Installer) that builds
/// the rest of its menu bar itself. Its items map back with [`standard_item`].
pub fn app_menu(app_name: &str, quit: Quit, with_settings: bool) -> Submenu {
    // macOS order: About, Settings, then the standard Services / Hide / Quit
    // block.
    let app_menu = Submenu::new(app_name, true);
    let about = MenuItem::with_id(ID_ABOUT, format!("About {app_name}"), true, None);
    let settings = MenuItem::with_id(ID_SETTINGS, "Settings…", true, cmd(Code::Comma));
    let app_quit = MenuItem::with_id(ID_QUIT, format!("Quit {app_name}"), true, cmd(Code::KeyQ));
    let system_quit = PredefinedMenuItem::quit(None);
    let quit_item: &dyn muda::IsMenuItem = match quit {
        Quit::App => &app_quit,
        Quit::System => &system_quit,
    };
    app_menu
        .append_items(&[&about, &PredefinedMenuItem::separator()])
        .expect("build the app menu");
    if with_settings {
        app_menu
            .append_items(&[&settings, &PredefinedMenuItem::separator()])
            .expect("build the app menu");
    }
    app_menu
        .append_items(&[
            &PredefinedMenuItem::services(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(None),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::separator(),
            quit_item,
        ])
        .expect("build the app menu");
    app_menu
}

fn add_edit_menu(menu: &Menu) {
    let edit_menu = Submenu::new("Edit", true);
    edit_menu
        .append_items(&[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(ID_CUT, "Cut", true, cmd(Code::KeyX)),
            &MenuItem::with_id(ID_COPY, "Copy", true, cmd(Code::KeyC)),
            &MenuItem::with_id(ID_PASTE, "Paste", true, cmd(Code::KeyV)),
            &MenuItem::with_id(ID_SELECT_ALL, "Select All", true, cmd(Code::KeyA)),
        ])
        .expect("build the Edit menu");
    menu.append(&edit_menu).expect("add the Edit menu");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_standard_id_maps_back_and_app_ids_do_not() {
        for (id, item) in [
            (ID_ABOUT, StandardItem::About),
            (ID_SETTINGS, StandardItem::Settings),
            (ID_LICENSE, StandardItem::License),
            (ID_QUIT, StandardItem::Quit),
            (ID_CUT, StandardItem::Cut),
            (ID_COPY, StandardItem::Copy),
            (ID_PASTE, StandardItem::Paste),
            (ID_SELECT_ALL, StandardItem::SelectAll),
        ] {
            assert_eq!(standard_item(id), Some(item), "{id}");
        }
        assert_eq!(standard_item("file.compare"), None);
        assert_eq!(standard_item("recent.3"), None);
    }
}
