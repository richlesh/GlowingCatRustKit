# GlowingCatRustKit — shared Rust + Slint app kit

Plan for one shared library that holds what every Glowing Cat Rust/Slint app
repeats today, so a fix is made once and every app picks it up.

Consumers: **CompareCaracal**, **SpaceServal**, **TagTiger** (full), and later
**GlowingCatInstaller** (theme, system colors, menu, packaging only; it has no
license or nag). The Electron apps are out of scope.

---

## 1. What is duplicated today

Measured on 2026-12-21 (S = SpaceServal, T = TagTiger, C = CompareCaracal;
"diff" = changed lines between two copies).

| Piece | Where | Size | Drift between copies |
|---|---|---|---|
| OS accent / font reader | `gui/src/sys_colors.rs` | 87–91 lines | S = T; C adds 4 lines |
| Linux / macOS / Windows theme readers | `gui/src/{linux,macos,win}_theme.rs` | 148 / 63 / 86 | identical in all three |
| License check + settings file | `gui/src/license_mgr.rs` | S 364, T 365, C 651 | S↔T 31 (names, app fields); C has grown 300 lines (highlight colors, filters, recents, nag counter, hash-cache options) |
| About / Splash / License / Settings dialogs | `gui/ui/app.slint` | ~140 lines each | only the app name and two URLs differ |
| `Theme` global, `Hyperlink`, `DialogScrim`, `ClipField` | `app.slint` (S, T), `theme.slint` (C) | ~100–275 lines | C split it out and extended it |
| Dialog wiring in Rust | `gui/src/app.rs` | 8 functions in S/T, 13 in C | same names, drifting bodies |
| macOS menu bar (muda) | `menu_macos.rs` / `macos_menu.rs` | 168–311 | App/Edit/Help menus identical in shape |
| macOS launcher shim | `launch/src/main.rs` | 163–166 | only names differ |
| `gui/build.rs` (salt file, Windows resources, Slint compile) | | 92–101 | C has newer Slint options |
| `.app` + `.dmg` bundler | `packaging/macos_bundle.sh` | 209–255 | 69–113 changed lines |
| Inno Setup script, `.desktop`, entitlements | `packaging/` | small | names only |
| Release workflow | `.github/workflows/release.yml` | 468 lines | 34–41 lines, all names |
| CI workflow | `.github/workflows/ci.yml` | 64 lines | identical |

About 2,500 lines per app are shared, and drift is already costing fixes:
CompareCaracal's newer build options (embedded resources, debug info for UI
tests) and its highlight colors never reached the other two.

---

## 2. Goals and non-goals

**Goals**
- One copy of: settings file handling, license check, nag counter, theme and
  font size, OS accent colors, highlight colors, the four shared dialogs, the
  macOS menu skeleton, the macOS launcher, `build.rs` helpers, packaging
  scripts and the release/CI workflows.
- Existing users notice nothing: same settings file, same license keys, same
  installer names and bundle IDs.
- Each app keeps full control of its own UI and its own settings fields.
- A shared Slint version: upgrading Slint becomes one coordinated change.

**Non-goals**
- No app framework: the kit does not own the main window, event loop or app
  logic.
- No change to the license scheme or the salt handling (each app keeps its own
  secret salt).
- No crates.io publishing (see §7).

---

## 3. Repository layout

New public repo `github.com/richlesh/GlowingCatRustKit` (GPL-3.0-or-later):

```
GlowingCatRustKit/
├── Cargo.toml                 # workspace
├── kit/                       # crate `glowingcat-rust-kit` (runtime library)
│   ├── src/
│   │   ├── lib.rs
│   │   ├── license.rs         # expected_key, is_valid, format/normalize
│   │   ├── settings.rs        # Settings<T>, path, load/save, migration, perms
│   │   ├── nag.rs             # use counter, "show splash every N"
│   │   ├── appearance.rs      # theme, font-size tiers, OS font size
│   │   ├── sys_colors/        # mod.rs + linux.rs, macos.rs, windows.rs
│   │   ├── highlight.rs       # HighlightColors, presets, sanitizing (from C)
│   │   ├── menu_macos.rs      # standard App / Edit / Window / Help menus
│   │   ├── launch.rs          # macOS launcher shim, as a library function
│   │   ├── browser.rs         # open a URL in the default browser
│   │   └── ui_glue.rs         # trait + macro that wires the Slint dialogs
│   ├── ui/                    # Slint library, imported as "@glowingcat"
│   │   ├── theme.slint        # Theme global, Hyperlink, DialogScrim, ClipField
│   │   ├── dialogs.slint      # AboutDialog, SplashDialog, LicenseDialog, SettingsDialog
│   │   └── highlight.slint    # HlRow, Swatch, HlCell (color editor rows)
│   └── tests/
├── kit-build/                 # crate `glowingcat-rust-kit-build` (for build.rs only)
│   └── src/lib.rs             # salt file, Windows version resource, Slint config
├── packaging/                 # filled in from app metadata
│   ├── meta.py                # reads [package.metadata.glowingcat]
│   ├── macos_bundle.sh
│   └── entitlements.plist     # default; an app may keep its own
├── .github/workflows/
│   ├── ci.yml                 # the kit's own CI
│   ├── rust-app-ci.yml        # reusable: fmt, clippy, tests on 3 OSes
│   └── rust-app-release.yml   # reusable: build, sign, package, publish
└── template/                  # a minimal app showing how to use the kit
```

Two crates keep build-only dependencies (`winres`, `slint-build`) out of the
app's runtime.

---

## 4. Design

### 4.1 App identity

Every kit API takes one value describing the app, filled in by the app:

```rust
pub struct AppInfo {
    pub name: &'static str,         // "CompareCaracal"
    pub slug: &'static str,         // "comparecaracal"  (file and package names)
    pub version: &'static str,      // env!("CARGO_PKG_VERSION")
    pub website: &'static str,      // https://glowingcat.com/CompareCaracal.html
    pub issues: &'static str,       // https://github.com/richlesh/CompareCaracal/issues
    pub license_salt: &'static str, // from the app's git-ignored license.rs
    pub nag_every: u64,             // 5
}
```

The salt stays in each app's git-ignored `license.rs`, written by the kit's
build helper from the `LICENSE_SALT` secret in CI. The kit never contains a
salt.

### 4.2 Settings

```rust
#[derive(Serialize, Deserialize)]
pub struct Settings<T> {
    pub license_key: String,
    pub license_email: String,
    #[serde(alias = "tag_count")]   // TagTiger's old name for the counter
    pub use_count: u64,
    pub theme: String,              // "Light" | "Dark", default Dark
    pub font_size: String,          // "System" | "Small" | "Medium" | "Large"
    pub highlight_light: HighlightColors,
    pub highlight_dark: HighlightColors,
    #[serde(flatten)]
    pub app: T,                     // the app's own fields, stored at the top level
}
```

- `#[serde(flatten)]` keeps every app's fields at the top level of the JSON,
  so existing settings files load unchanged and old app versions can still
  read files written by new ones.
- Path `~/.config/glowingcat/<slug>-settings.json`, directory 0700 and file
  0600 on Unix, legacy `~/.<slug>-settings.json` migration, and a test-only
  home override (CompareCaracal's `TEST_HOME`) all move into the kit.
- `TagTiger` writes `use_count` from then on; the alias reads old files.

### 4.3 License and nag

`license::{expected_key, is_valid, format_key, normalize_key}` move as they
are; the existing tests come with them, plus a fixed-salt test vector that
must match `generate_license_key.py`. `nag::register_use(&mut settings,
info.nag_every) -> bool` replaces the three hand-written counters.

### 4.4 Appearance and highlight colors

- Theme, font-size tiers (12 / 15 / 18 px) and the OS readers move as they are
  (the three platform files are already identical).
- CompareCaracal's highlight colors (`colors.rs`, 307 lines) become the kit's
  `highlight` module. SpaceServal and TagTiger gain the Highlight row in
  Settings for free; with default colors, nothing looks different.

### 4.5 Slint library

`kit-build` registers the kit's `ui/` folder as a Slint library, so an app
writes:

```slint
import { Theme, Hyperlink, DialogScrim, ClipField } from "@glowingcat/theme.slint";
import { KitDialogs } from "@glowingcat/dialogs.slint";
```

`KitDialogs` holds the About, Splash, License and Settings dialogs, driven by a
`Kit` global (app name, version, URLs, icon, licensed flag, which dialog is
open, theme index, font index, highlight rows). The app places `KitDialogs {}`
as the last child of its main window, so the dialogs draw on top.

The Settings dialog keeps the shared rows (theme, font size, highlight colors)
and shows the app's own rows through `@children`, so CompareCaracal keeps its
cache and menu-key settings and SpaceServal its network-shares box.

### 4.6 Rust glue for the dialogs

Slint generates a separate `MainWindow` and `Kit` type in each app, which the
kit crate cannot name. So:

- All logic lives in the kit as plain Rust that works on `Settings<T>` and
  returns what to show.
- A `glowingcat_rust_kit::wire_dialogs!(MainWindow, Kit)` macro, expanded in the
  app, connects the callbacks (save license, save settings, theme changed,
  open URL…) to that logic. It replaces about 300 lines per app with one line,
  plus a small trait for app-specific settings rows.

Phase 0 prototypes this, since it decides how much code really leaves the apps.

### 4.7 macOS menu and launcher

- `menu_macos::standard(info)` builds the App (About, Settings, Hide, Quit),
  Edit and Help menus with muda, and returns them so the app inserts its own
  File and View menus.
- `launch::run(gui_binary_name)` is the whole launcher shim. Each app's
  `launch/src/main.rs` becomes three lines.

### 4.8 build.rs helper

```rust
fn main() {
    glowingcat_rust_kit_build::App::from_cargo_metadata()   // reads [package.metadata.glowingcat]
        .license_salt_file("src/license.rs")           // writes it from LICENSE_SALT if missing
        .windows_resources("src/resources/app_icon.ico")
        .slint("ui/app.slint")                         // registers @glowingcat, embeds resources,
        .build();                                      // debug info in debug builds (UI tests)
}
```

### 4.9 Packaging and workflows

- Each app's `gui/Cargo.toml` gets one table that everything else reads:

  ```toml
  [package.metadata.glowingcat]
  name = "CompareCaracal"
  slug = "comparecaracal"
  bundle_id = "com.comparecaracal.gui"          # current ID, kept as is
  windows_app_id = "{E7C0620A-FC2B-4CEC-B664-578A1C24824C}"   # never changes
  cli = "comparecaracal"                                      # optional extra binary
  ```

- `macos_bundle.sh` and the entitlements move into the kit and read that
  table. The `.iss`, `.desktop` and `cargo deb` / `generate-rpm` tables stay
  in each app: they differ in substance (TagTiger's installer has GUI/CLI
  components and file associations; the `.desktop` files have their own
  categories and MIME types), and the workflow only needs their paths.
- Each app's `release.yml` shrinks from 468 lines to about 20, calling the
  reusable workflow with `secrets: inherit`:

  ```yaml
  jobs:
    release:
      uses: richlesh/GlowingCatRustKit/.github/workflows/rust-app-release.yml@2.6.0
      with: { version: ${{ inputs.version }} }
      secrets: inherit
  ```

  `ci.yml` does the same with `rust-app-ci.yml`. Fixes such as this session's
  Linux and Windows CI repairs are then made once.

---

## 5. How apps depend on the kit

```toml
[workspace.dependencies]
glowingcat-rust-kit       = { git = "https://github.com/richlesh/GlowingCatRustKit", tag = "2.6.0" }
glowingcat-rust-kit-build = { git = "https://github.com/richlesh/GlowingCatRustKit", tag = "2.6.0" }
```

- A git tag pins each app to a known kit version; apps upgrade when ready.
- For working on the kit and an app together, a local override in the folder
  that holds the repos (Cargo reads `.cargo/config.toml` from parent folders).
  Not in the app repos: they already track a `.cargo/config.toml` (static
  MSVC runtime on Windows), and the override must never be committed.

  ```toml
  # "Glowing Cat Projects/.cargo/config.toml" (outside every repo)
  [patch."https://github.com/richlesh/GlowingCatRustKit"]
  glowingcat-rust-kit = { path = "GlowingCatRustKit/kit" }
  glowingcat-rust-kit-build = { path = "GlowingCatRustKit/kit-build" }
  ```

  While it exists, every app builds against the local kit, and `Cargo.lock`
  records a path instead of the tag; remove it before committing an app.

- The kit pins the Slint family (`slint`, `slint-build`,
  `i-slint-backend-winit`, `i-slint-backend-testing`) and re-exports `slint`,
  so all apps use one version.

---

## 6. Migration plan

Each phase ends with every migrated app green in CI on all three platforms and
a released build checked by hand. CompareCaracal goes first in each phase,
since it has the most tests (155 GUI tests) and the newest code; SpaceServal
and TagTiger follow.

| Phase | Work | Check |
|---|---|---|
| 0. Repo and prototype | Create the repo, workspace, CI; prototype `KitDialogs` + `wire_dialogs!` in `template/` | The template app opens all four dialogs on macOS, Windows and Linux |
| 1. Identical code | Move `sys_colors` and the three theme readers | Byte-for-byte the same code; apps build and CI passes |
| 2. License, settings, nag | `license`, `Settings<T>`, `nag`; TagTiger counter alias | Each app loads a copy of a real settings file and re-saves it unchanged except for new defaults; old keys still validate; the test vector matches `generate_license_key.py` |
| 3. Slint library | `theme.slint`, `KitDialogs`, `wire_dialogs!` | Each app's dialog tests pass; screenshots of the four dialogs match before and after |
| 4. Highlight colors | Move C's `colors.rs`; S and T gain the Highlight row | S and T look identical with default colors |
| 5. Menu, launcher, browser | `menu_macos`, `launch`, `browser` | Open With, drag onto Dock icon, and menu items work in a built `.app` |
| 6. build.rs helper | `glowingcat-rust-kit-build` | Clean clone builds with and without `LICENSE_SALT` set; Windows file properties show the app name and version |
| 7. Packaging and workflows | Templates + reusable workflows | One release of each app; installers, `.deb`, `.rpm` and `.dmg` names and IDs unchanged; GlowingCatInstaller still finds and installs each app |
| 8. Installer | GlowingCatInstaller adopts theme, colors, menu and packaging | Installer CI and a self-update |

Phases 1–2 alone remove the most fix-twice risk for the least effort;
phases 3 and 7 save the most lines.

---

## 7. Versioning and releases of the kit

- Semantic versions with git tags without a `v` (`1.0.0`, like the apps'
  release tags). A change that apps must adapt to bumps the major version.
- A `CHANGELOG.md` saying, for each release, what each app must change.
- The reusable workflows are tagged with the kit (`@2.6.0`), so a workflow
  change can't break an app's release by surprise. An app calls them at the
  same tag as its kit dependency.
- Not published to crates.io: the crates are only useful to these apps, and a
  git dependency keeps releases simple.

---

## 8. Testing

- Kit unit tests: license test vector, settings round-trip and migration
  (including a fixture file from each app), permission bits, highlight
  sanitizing, nag counter.
- Kit UI tests with the Slint testing backend against `template/`: each dialog
  opens, saves and cancels; license field formatting; theme switching.
- Apps keep their own tests; the dialog tests that move into the kit are
  removed from the apps only after the kit has equivalents.
- Kit CI runs the template app's tests on macOS, Windows and Linux with the
  same Rust version the apps use, so new clippy lints are caught in one place.

---

## 9. Risks

| Risk | Mitigation |
|---|---|
| A kit change breaks all apps at once | Apps pin a tag; upgrade one app at a time; template app tests in kit CI |
| Settings files read wrong after migration | `flatten` keeps the JSON shape; fixture tests from each real app; old versions can still read new files |
| The Slint glue doesn't fit (generated types are per app) | Prototype in Phase 0 before moving anything; fallback is to share Slint files and plain-Rust logic, and keep ~50 lines of glue per app |
| Slint upgrades become harder | One coordinated bump, tested in the template first; today it is three separate bumps |
| Reusable workflow needs a per-app secret or step | Optional inputs and per-app hook steps; `secrets: inherit` passes all secrets |
| Windows installer IDs or bundle IDs change by accident | They live in each app's metadata and are checked in Phase 7 against the current values |

---

## 10. Decisions (made 2026-12-21)

1. **Name**: `GlowingCatRustKit`; crates `glowingcat-rust-kit` and
   `glowingcat-rust-kit-build` (apps write `use glowingcat_rust_kit as kit;`).
2. **Bundle IDs**: keep the current ones (`com.comparecaracal.gui`,
   `com.spaceserval.gui`, `com.tagtiger.gui`).
3. **Highlight colors**: added to SpaceServal and TagTiger in Phase 4.
4. **Release workflow**: moves into the kit as a reusable workflow (Phase 7).
5. **Start**: Phases 0–2 first, then review before the dialog work (Phase 3).

---

## 11. Progress

**Phases 0–2 done locally (2026-12-22), not yet committed or published.**

- Kit: `sys_colors` (moved unchanged), `license` (salt passed in),
  `Settings<T>` / `AppSettings` (app fields flattened to the top level,
  `tag_count` read as `use_count`, `defaults()` for struct literals), `paths`
  (config folder, owner-only writes, legacy migration, per-thread test home),
  `browser::open` (http/https only), `AppInfo`, and a Phase 0 Slint prototype
  (`@glowingcat/kit.slint` with a `Kit` global and About dialog, wired by
  `wire_kit!`, exercised by `template/`).
- `kit-build`: `compile_slint()` registers the `@glowingcat` library, embeds
  resources, and keeps debug info in debug builds.
- All three apps use the kit for OS colors, the license check and the shared
  settings fields; their own `sys_colors.rs` and three `*_theme.rs` files are
  gone, and so are their direct `hmac`/`sha2` dependencies.
- Checked: kit 17 + template 2 tests; CompareCaracal, SpaceServal and TagTiger
  test suites pass; clippy clean on Rust 1.100 (the kit also for Windows and
  Linux targets); each app starts; real settings files from all three apps
  round-trip (CompareCaracal and SpaceServal unchanged, TagTiger's
  `tag_count` becomes `use_count` with the same value).
- Before the apps' changes can be pushed, the kit must be on GitHub: the apps
  currently depend on it by local path (`../GlowingCatRustKit/kit`), which CI
  can't see. Next: create the repo, tag `1.0.0`, switch the apps to the git
  dependency (§5).

**Phase 3 done (2026-12-22), released as 2.0.0.**

- Decision: the dialogs are shared as Slint components with properties
  (`AboutDialog`, `SplashDialog`, `LicenseDialog`, `SettingsDialog`) instead of
  a `Kit` global and a `wire_dialogs!` macro (§4.5–4.6). The three apps
  already used the same property and callback names, so each app keeps its
  short Rust wiring unchanged and only the markup moved. That avoids hiding
  the wiring in a macro and needed no Rust changes in SpaceServal or TagTiger.
- `Theme` moved into the kit with an optional user highlight;
  CompareCaracal's comparison colors moved to its own `CompareColors` global.
- Removed from each app: the four dialog blocks and the local `Theme`,
  `Hyperlink`, `DialogScrim` and (CompareCaracal, SpaceServal) `ClipField`.
  TagTiger's license fields now use the kit's `ClipField` instead of
  `LineEdit`.
- Checked: template tests for every dialog; all app tests (CompareCaracal 150
  UI tests); clippy on Rust 1.100; side-by-side screenshots of the Settings and
  About dialogs in CompareCaracal, the Splash, About and Settings dialogs in
  SpaceServal, and About and Settings in TagTiger look as before. TagTiger's
  License dialog was only covered by the template tests (it is not reachable
  from the menu bar), and SpaceServal's dialog buttons are not exposed to
  accessibility (also true before the kit).

**Phase 4 done (2026-12-22), released as 2.1.0.**

- The general part of CompareCaracal's `colors.rs` (hex parsing, contrast
  text, palette presets) and its color-editor row (`HlCell`) moved into the
  kit. CompareCaracal's seven compare colors stay in the app.
- SpaceServal and TagTiger gained Settings > Highlight: a color per theme,
  previewed live, reverted on Cancel, with "Use System Color". Blank (the
  default) keeps following the OS selection color, so nothing changes until a
  user picks a color, and the field is not written to the settings file until
  then.
- SpaceServal's disk-usage window takes the chosen highlight when it opens.
- Checked: kit 21 + template 8 tests (including the Highlight row); all app
  tests; clippy on Rust 1.100; on screen, the Highlight row in both apps
  loads a stored `#FF8800`. Typing and picking in the row was only tested in
  the template, since the apps' dialog buttons are not reachable through
  accessibility.

**Phase 5 done (2026-12-22), released as 2.2.0.**

- `menu_macos::standard` builds the App, Edit and Help menus;
  CompareCaracal (its own Quit, so it can refuse during an operation) and
  SpaceServal (system Quit) insert their own File menus and map clicks with
  `standard_item`.
- `launch::run` replaces all three apps' launcher shims (each is now three
  lines); `browser::open` replaces their link openers.
- TagTiger's menu is not on the kit yet: it patches Slint's own menu bar
  through Objective-C (which is also why it reads "About tagtiger-gui")
  instead of building it with muda, so moving it means rebuilding how its
  menu bar is made. Left as a separate step.
- Checked: all tests and clippy; in a built CompareCaracal `.app`, opening
  two folders with `open -a` (Open With) went through the new launcher and
  the app compared them. In the debug builds, the CompareCaracal and
  SpaceServal menu bars have the expected items, and About, Settings… and
  License Key… open their dialogs. The bundled app's menu bar couldn't be
  read through accessibility, but neither could the installed 1.0.0's, so
  that predates the kit. TagTiger's launcher wasn't tried in a bundle.

**Phase 6 done (2026-12-22), released as 2.3.0.**

- `license_salt_file` and `windows_resources` join `compile_slint` in the
  build crate; each app's `build.rs` is now three calls instead of ~100 lines,
  and the apps no longer depend on `embed-resource` themselves.
- `windows_resources` checks the target OS (`CARGO_CFG_TARGET_OS`) rather
  than the host, and reads the app's own version and package name at build
  time.
- Checked: unit tests for the salt file (written once, never overwritten,
  quotes escaped, placeholder) and for the version resource text; a copy of
  CompareCaracal without `license.rs` builds with and without `LICENSE_SALT`
  and gets the right salt file. The Windows icon and version info are only
  exercised by the Windows CI builds; I did not look at a built `.exe`'s
  properties.

**TagTiger's menu bar moved to the kit (2026-12-22), with kit 2.4.0.**

- On macOS TagTiger now builds its menu bar with muda like the other apps:
  the kit's App and Help menus (via `standard_parts`, without the kit's Edit
  menu) plus its own File and Edit menus and Install Command-Line Tool…. The
  Objective-C patching of Slint's menu is gone, and the app menu now reads
  "About TagTiger" instead of "About tagtiger-gui".
- Each native item is enabled exactly like its Slint counterpart. The window
  reports any change through one `changed` handler, so the native items
  switch at the same moment the Slint ones would. In particular Cut, Copy
  and Paste stay disabled unless a poster is selected, so Cmd-X/C/V still
  reach a focused text field.
- Windows and Linux keep the declarative Slint menu bar.
- Checked: tests and clippy; in the running app the menus have the expected
  items, the enabled states match with no file and after opening one (Write
  Tags and Search TMDB switch on), and About and Settings open. Not checked:
  keyboard shortcuts in text fields (not tested by hand), and the Windows
  and Linux menu bars (only built and tested in CI).

**Phase 7 done (2026-12-22), released as 2.5.0.**

- `[package.metadata.glowingcat]` in each app's `gui/Cargo.toml` names the
  app once; `packaging/meta.py` reads it (with tomllib, or a small reader on
  macOS's Python 3.9).
- `packaging/macos_bundle.sh` and the default entitlements replace the three
  apps' scripts; TagTiger's document types come from its
  `packaging/Info-extra.plist`, and its CLI keeps its `MacOS/tagtiger-cli`
  path through `macos_cli`.
- `rust-app-ci.yml` and `rust-app-release.yml` replace the apps' workflows
  (64 and 468 lines each, now 13 and 34). The release workflow takes the
  packaging scripts from the kit commit in the app's `Cargo.lock`, and has a
  dry-run mode (build, sign, package; no commit, tag or release).
- The `.iss`, `.desktop` and deb/rpm tables stay in the apps (see §4.9).
- Checked: with stand-in binaries, the old and new scripts produce
  byte-identical `.app` bundles for all three apps; a dry-run release of each
  app at its current version passed on all five targets, and its package
  names equal the latest published release's asset names exactly. SpaceServal
  and TagTiger were signed and notarized through `secrets: inherit`.
  CompareCaracal's repository has no secrets, so its builds (including the
  published 1.1.0) are unsigned and use the placeholder license salt; that
  predates the kit. No real release was published.

**Phase 8 done (2026-12-22), released as 2.6.0.**

- The installer uses the kit's `Theme` (dark flag, links, scrim), `Hyperlink`
  and `DialogScrim`; its own colors moved to an `InstallerTheme` global with
  unchanged values. Its app menu comes from the new
  `menu_macos::app_menu` (no Settings); File and Edit stay its own. Links go
  through `browser::open`; `build.rs` is `compile_slint` plus
  `windows_resources` (it now also gets Windows version info).
- `browser::open` on Windows now hides the console window and refuses
  addresses with `cmd` operators.
- CI uses `rust-app-ci.yml` behind its 10-minute quiet delay (so the
  installer is now format-checked; `cargo fmt` reformatted it once). Its own
  release workflow stays (glibc 2.35 zigbuild, Intel Mac build, versioned
  asset names its self-update relies on), but builds the `.app`/`.dmg` with
  the kit's script and gained a dry-run option.
- The OS accent colors are not used: the installer has its own palette and
  no selection highlight.
- Checked: tests and clippy; the running app looks as before and its About
  item opens the About dialog; old and new bundle scripts give the same file
  tree and Info.plist (the `.dmg` now also has a volume icon); a dry-run build
  passed on all eight jobs with the same asset names as release 1.2.0, and
  the arm64 `.dmg` is notarized and accepted by Gatekeeper. Not checked: a
  self-update, which needs a newer published installer release.

**AI endpoint settings and model picker (2026-12-23), released as 2.7.0.**

- New cargo feature `ai` with `ai::{AiSettings, list_models, ModelLookup,
  ModelChoices}` and the Slint `AiEndpointRows`, shown in the template app's
  Settings. No app uses it yet.
- Checked: 22 unit tests that run the real HTTP client against a local test
  server (headers, fallbacks, 401, redirect not followed, connection refused,
  stale lookups dropped); template tests that open Settings, look up a fake
  server through the event loop, and check the Model field turns into a popup
  and back; and the template run against the Ollama on this Mac (52 models
  listed, the saved model selected, a missing model warned about). Not
  checked: the popup's open list on screen (accessibility presses don't open
  Slint's popup, and clicks are not synthesized), an OpenAI or Anthropic
  endpoint with a real key, and Windows and Linux beyond CI.

**Kit 2.8.0 (2026-12-23):** the `ai` feature uses ring instead of aws-lc, and
`AiEndpointRows` takes placeholders and `lookup-when-empty` (PumaPDF).
