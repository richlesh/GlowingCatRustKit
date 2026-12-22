# Changelog

Each entry says what an app has to change to move to that version.

## 1.0.0 (2026-12-22)

First version: Phases 0–2 of `PLAN.md`.

- `sys_colors`: OS accent and selection colors and the OS font size
  (macOS, Windows, Linux), moved unchanged from the apps.
- `license`: license keys. The functions now take the app's salt as the first
  argument: `license::is_valid(SALT, key, email)`.
- `Settings<T>` and `AppSettings`: the shared settings file. The app's own
  fields go in `T`, stored at the top level of the same JSON file, and are
  reachable directly on the settings value. TagTiger's `tag_count` is read as
  `use_count`.
- `paths`: the `~/.config/glowingcat` folder, owner-only writes, legacy file
  migration, and `set_home_for_thread` for tests.
- `browser::open`: opens http(s) links only.
- Prototype of the Slint library (`@glowingcat/kit.slint`: `Kit` global,
  About dialog) and `wire_kit!`, used by `template/`.

To adopt: replace the app's `sys_colors.rs`, `*_theme.rs` and the shared part
of `license_mgr.rs` with the kit (see the template app).
