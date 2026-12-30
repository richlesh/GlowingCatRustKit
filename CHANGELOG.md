# Changelog

Each entry says what an app has to change to move to that version.

## 2.13.0 (2026-12-30)

- The release workflow puts the version in every package's file name, as
  cargo-deb already did for the `.deb`: `<Name>-<version>-<target>.dmg`,
  `<Name>-<version>-<arch>-Setup.exe`, `<slug>-<version>-<target>.rpm` and
  `<slug>-<version>-<target>.tar.gz`. A `dmg_name` from the app's metadata
  gets the version after it unless it already has it.

Nothing to change to upgrade, unless something downloads the packages by
their old names.

## 2.12.0 (2026-12-30)

- `sys_colors::system_font_size()` on Windows reads the UI font at 96 DPI
  (`SystemParametersInfoForDpi`), so it is in logical pixels like the rest
  of Slint. It used to be at the system DPI, and the display scale was then
  applied twice (a 9 pt font at 150% came out at 27 physical pixels).
- The "System" font size is kept between `SYSTEM_FONT_MIN_PX` (11) and
  `SYSTEM_FONT_MAX_PX` (14), so a very large desktop font doesn't overflow
  the layouts.

Nothing to change to upgrade.

## 2.11.0 (2026-12-29)

- `AboutDialog` and `SplashDialog` grow with the font size: the card is
  `max(280px, 22rem)` wide, the donation text wraps at `max(200px, 16rem)`
  and the icon is `max(96px, 7rem)`. At the old sizes larger or wider fonts
  (Linux) ran the "Donate at Glowing Cat Software" link past the card's edges.

Nothing to change to upgrade.

## 2.10.0 (2026-12-29)

- `AboutDialog`: for unlicensed users it now shows the splash's donation
  message ("If you enjoy using this product please consider donating…") and
  the "Donate at Glowing Cat Software" link to `website`. Licensed users still
  see the thank-you instead.

Nothing to change to upgrade.

## 2.9.0 (2026-12-23)

- `ai::endpoint_for_service(current, anthropic)`: for an app with its own
  Service list. Picking Anthropic fills the Endpoint field with
  `ai::ANTHROPIC_ENDPOINT` (`https://api.anthropic.com/v1`); an address the
  user typed is never overwritten. Also `ai::OPENAI_ENDPOINT`.
- The model list of an Anthropic endpoint asks for up to 1000 models whether
  or not the endpoint ends in `/v1` (it was 20 with `/v1`).

Nothing to change to upgrade.

## 2.8.0 (2026-12-23)

For PumaPDF's move onto the AI rows.

- Feature `ai`: HTTPS now uses rustls with the **ring** crypto provider (set
  explicitly) and bundled root certificates, instead of ureq's default
  aws-lc. aws-lc needs cmake and is hard to cross-compile for aarch64 Linux
  and Windows ARM64. Checked with a real handshake against api.openai.com and
  api.anthropic.com (`cargo test --lib --features ai -- --ignored`).
- `AiEndpointRows`: new `endpoint-placeholder`, `key-placeholder` and
  `model-placeholder` properties, and `lookup-when-empty` for an app where a
  blank endpoint means the service's own address (it then calls `lookup()` on
  opening and from Refresh even with no endpoint typed, and decides itself
  whether to ask anyone).

Nothing to change to upgrade.

## 2.7.0 (2026-12-23)

AI endpoint settings with a model picker.

- Slint: `AiEndpointRows` (`@glowingcat/ai.slint`) for a Settings dialog:
  Endpoint, API Key (hidden) and Model. Model is a text field until the
  models at the endpoint are known, then a popup menu of them. It asks the app
  for a lookup 0.7 s after the last edit of the endpoint or key, on Refresh,
  and when it opens with an endpoint already set.
- Rust, behind the new cargo feature `ai` (adds the `ureq` HTTP client; apps
  that don't enable it are unaffected): `ai::AiSettings` (endpoint, key, model;
  the key is hidden in `Debug`), `ai::list_models`, `ai::ModelLookup` (runs the
  lookup on a worker thread and drops the answer of a replaced lookup) and
  `ai::ModelChoices` (what to show: entries, selection, status line).
- Servers: OpenAI-compatible (`<endpoint>/models`, or `/v1/models` for a bare
  address), Ollama (`/v1/models`, then `/api/tags`) and Anthropic. A blank key
  sends no header. The key is only sent to the typed endpoint: redirects are
  not followed, and a key is not sent over plain `http` unless the server is
  on this machine.

Nothing to change to upgrade. To adopt: enable the `ai` feature, add
`ai: AiSettings` to the app's settings, put `AiEndpointRows` in the
`SettingsDialog`, and wire `lookup()` as in `template/src/main.rs`
(`start_ai_lookup`).

## 2.6.0 (2026-12-22)

Phase 8 of `PLAN.md` (the Glowing Cat Installer adopts the kit).

- `menu_macos::app_menu(app_name, quit, with_settings)`: just the app menu,
  for an app that builds the rest of its menu bar itself and may have no
  Settings (the installer). `standard` and `standard_parts` are unchanged.
- `browser::open` on Windows no longer flashes a console window
  (`CREATE_NO_WINDOW`), and refuses addresses containing `cmd` operators
  (`& | < > ^ % "`), which `cmd /C start` would otherwise act on. None of the
  apps' links contain them.

Nothing to change to upgrade.

## 2.5.0 (2026-12-22)

Phase 7 of `PLAN.md`: packaging and workflows.

- `[package.metadata.glowingcat]` in the app's GUI crate names the app once
  (`name`, `slug`, `bundle_id`, optional `cli` and others; see
  `packaging/meta.py`).
- `packaging/macos_bundle.sh` builds the `.app` and `.dmg` from that table,
  with the app's `packaging/entitlements.plist` or the kit's default.
  Signing reads `GLOWINGCAT_SIGN_IDENTITY`, `GLOWINGCAT_SIGN_IDENTITY_NAME`
  and `GLOWINGCAT_KEYCHAIN` (the apps' scripts used `<APP>_…` names).
- Reusable workflows: `rust-app-ci.yml` (fmt, clippy, tests on three OSes)
  and `rust-app-release.yml` (version bump, five builds, signing,
  notarization, packages, GitHub release; plus a dry-run mode).

Nothing to change to upgrade. To adopt: add the metadata table, replace
`ci.yml` and `release.yml` with calls to the kit's workflows at the same tag
as the kit dependency, and delete `packaging/macos_bundle.sh` (and
`entitlements.plist`, if it matches the kit's).

## 2.4.0 (2026-12-22)

- `menu_macos::standard_parts(app_name, quit, with_edit)`: the standard menus
  plus the Help menu's handle, optionally without Edit, for apps whose Edit
  items act on their own content (TagTiger). `standard` is unchanged.

Nothing to change to upgrade.

## 2.3.0 (2026-12-22)

Phase 6 of `PLAN.md`: the `build.rs` helpers.

- `license_salt_file(path)`: writes the git-ignored license-salt file from
  `LICENSE_SALT` (or a placeholder) when it is missing; never overwrites one.
- `windows_resources(product_name, icon)`: on Windows builds, embeds the icon
  and version info (name, version, `<package>.exe`) in the executable. It
  checks the target, not the host, and does nothing elsewhere.

Nothing to change to upgrade. To adopt: an app's `build.rs` becomes three
calls (`compile_slint`, `license_salt_file`, `windows_resources`), and its
`embed-resource` build dependency can go.

## 2.2.0 (2026-12-22)

Phase 5 of `PLAN.md`: the macOS menu bar and launcher.

- `menu_macos` (macOS only): `standard(app_name, Quit::System | Quit::App)`
  builds the App menu (About, Settings…, Services, Hide, Quit), Edit (with
  Cut/Copy/Paste/Select All items the app routes to its text fields) and Help
  (License Key…). The app inserts its own menus and maps clicks with
  `standard_item`. Uses muda `=0.19.3`, as Slint 1.18 does.
- `launch::run(gui_binary)`: the whole macOS launcher shim (collects Open
  With / Dock files, then execs the GUI). Off macOS it runs the GUI with the
  same arguments.

Nothing to change to upgrade. To adopt: an app's `launch/src/main.rs` becomes
`glowingcat_rust_kit::launch::run("<slug>-gui")`, and its menu code calls
`menu_macos::standard` instead of building the App, Edit and Help menus.

## 2.1.0 (2026-12-22)

Phase 4 of `PLAN.md`: the Highlight color.

- `highlight`: `parse_hex`, `to_hex`, `contrast_color`, `PRESETS`, and
  `UserHighlight` (a color per theme; blank follows the OS). `is_unset` lets
  an app leave the field out of its settings file until a color is chosen.
- `ui/highlight.slint` (`@glowingcat/highlight.slint`): `HlRow`, `Swatch`
  and `HlCell`, the color row with a hex field and a palette popup. `HlCell`
  has a `placeholder` for a blank field (such as "System").

Nothing to change to upgrade. To add the Highlight setting, see the
template app.

## 2.0.0 (2026-12-22)

Phase 3 of `PLAN.md`: the shared Slint theme and dialogs.

- `ui/theme.slint` (`@glowingcat/theme.slint`): the `Theme` global,
  `Hyperlink`, `DialogScrim` and `ClipField`. `Theme.highlight` follows the OS
  colors (`has-sys-colors`, `sys-highlight`, …) unless the app sets
  `has-user-highlight` with `user-highlight` and `user-highlight-text`.
- `ui/dialogs.slint` (`@glowingcat/dialogs.slint`): `AboutDialog`,
  `SplashDialog`, `LicenseDialog` and `SettingsDialog`. The app passes its
  name, links, icon and version; the Settings dialog shows the app's own rows
  as its children.
- `glowingcat-rust-kit-build::compile_slint` registers the library.
- Removed the Phase 0 prototype (`Kit` global, `KitDialogs`, `wire_kit!`,
  `AppInfo`); no app used them.

To adopt: replace the app's `Theme`, `Hyperlink`, `DialogScrim` and
`ClipField` with an import of `@glowingcat/theme.slint` plus
`export { Theme }`, replace its four dialog blocks with the kit's
components, and compile with `glowingcat_rust_kit_build::compile_slint`.
App-specific theme colors belong in a global of the app's own (CompareCaracal
uses `CompareColors`).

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
