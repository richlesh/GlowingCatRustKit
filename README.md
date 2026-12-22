# GlowingCatRustKit

Shared code for the Glowing Cat Rust + Slint desktop apps (CompareCaracal,
SpaceServal, TagTiger), so a fix is made once instead of once per app.

| Crate | Use |
|---|---|
| `glowingcat-rust-kit` | Settings file, license check and donation-splash counter, theme and font size, OS accent colors, links, Slint dialog glue |
| `glowingcat-rust-kit-build` | For an app's `build.rs`: compiles its Slint UI with the kit's Slint library (`@glowingcat/…`) |
| `glowingcat-template` | A minimal app using the kit, and the kit's UI test bed |

See [PLAN.md](PLAN.md) for the full plan and [CHANGELOG.md](CHANGELOG.md) for
what each version changes for the apps.

## Using it in an app

```toml
# Cargo.toml (workspace)
[workspace.dependencies]
glowingcat-rust-kit = { git = "https://github.com/richlesh/GlowingCatRustKit", tag = "1.0.0" }
glowingcat-rust-kit-build = { git = "https://github.com/richlesh/GlowingCatRustKit", tag = "1.0.0" }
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

To work on the kit and an app together, point the app at a local checkout
in an uncommitted `.cargo/config.toml` (see PLAN.md §5).

## Building and testing

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
