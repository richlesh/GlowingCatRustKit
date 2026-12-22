# GlowingCatRustKit

Shared code for the Glowing Cat Rust + Slint desktop apps (CompareCaracal,
SpaceServal, TagTiger), so a fix is made once instead of once per app.

| Crate | Use |
|---|---|
| `glowingcat-rust-kit` | Settings file, license check and donation-splash counter, theme and font size, OS accent colors, the user's Highlight color, links, the macOS menu bar and launcher shim; plus the Slint theme, the About, Splash, License and Settings dialogs, and the color editor in `kit/ui` |
| `glowingcat-rust-kit-build` | For an app's `build.rs`: compiles its Slint UI with the kit's Slint library (`@glowingcat/…`), writes the license-salt file, and embeds the Windows icon and version info |
| `glowingcat-template` | A minimal app using the kit, and the kit's UI test bed |

See [PLAN.md](PLAN.md) for the full plan and [CHANGELOG.md](CHANGELOG.md) for
what each version changes for the apps.

## Using it in an app

```toml
# Cargo.toml (workspace)
[workspace.dependencies]
glowingcat-rust-kit = { git = "https://github.com/richlesh/GlowingCatRustKit", tag = "2.4.0" }
glowingcat-rust-kit-build = { git = "https://github.com/richlesh/GlowingCatRustKit", tag = "2.4.0" }
```

```rust
use glowingcat_rust_kit as kit;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub show_network_shares: bool,
}

impl kit::AppSettings for Prefs {
    const SLUG: &'static str = "spaceserval";
    const LICENSE_SALT: &'static str = crate::license::LICENSE_SALT;
}

pub type Settings = kit::Settings<Prefs>;
```

Every field of the app's settings type needs a serde default.

In `build.rs`:

```rust
glowingcat_rust_kit_build::compile_slint("ui/app.slint");
glowingcat_rust_kit_build::license_salt_file("src/license.rs");
glowingcat_rust_kit_build::windows_resources("SpaceServal", "src/resources/app_icon.ico");
```

In the app's Slint:

```slint
import { Theme, Hyperlink, DialogScrim, ClipField } from "@glowingcat/theme.slint";
import { AboutDialog, SplashDialog, LicenseDialog, SettingsDialog } from "@glowingcat/dialogs.slint";
export { Theme }
```

See `template/ui/app.slint` for the dialogs in use.

To work on the kit and an app together, use a `[patch]` override in a
`.cargo/config.toml` in the folder above the repos, never in an app repo
(see PLAN.md §5).

## Building and testing

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
