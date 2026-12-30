# GlowingCatRustKit

Shared code for the Glowing Cat Rust + Slint desktop apps (CompareCaracal,
SpaceServal, TagTiger), so a fix is made once instead of once per app.

| Crate | Use |
|---|---|
| `glowingcat-rust-kit` | Settings file, license check and donation-splash counter, theme and font size, OS accent colors, the user's Highlight color, links, the macOS menu bar and launcher shim; plus the Slint theme, the About, Splash, License and Settings dialogs, and the color editor in `kit/ui` |
| `glowingcat-rust-kit` feature `ai` | `AiSettings` and the model list of an AI endpoint, with the `AiEndpointRows` Settings rows (see below) |
| `glowingcat-rust-kit-build` | For an app's `build.rs`: compiles its Slint UI with the kit's Slint library (`@glowingcat/…`), writes the license-salt file, and embeds the Windows icon and version info |
| `glowingcat-template` | A minimal app using the kit, and the kit's UI test bed |
| `packaging/` | The macOS `.app` + `.dmg` script, default entitlements, and `meta.py`, which reads an app's packaging metadata |
| `.github/workflows/rust-app-*.yml` | Reusable CI and release workflows for the apps |

See [PLAN.md](PLAN.md) for the full plan and [CHANGELOG.md](CHANGELOG.md) for
what each version changes for the apps.

## Using it in an app

```toml
# Cargo.toml (workspace)
[workspace.dependencies]
glowingcat-rust-kit = { git = "https://github.com/richlesh/GlowingCatRustKit", tag = "2.12.0" }
glowingcat-rust-kit-build = { git = "https://github.com/richlesh/GlowingCatRustKit", tag = "2.12.0" }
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

## AI endpoint and model picker

Enable the feature in the app's `Cargo.toml`:

```toml
glowingcat-rust-kit = { git = "https://github.com/richlesh/GlowingCatRustKit", tag = "2.12.0", features = ["ai"] }
```

Store `kit::ai::AiSettings` in the app's settings (`#[serde(default)] pub ai: kit::ai::AiSettings`),
and put the rows inside the `SettingsDialog`:

```slint
import { AiEndpointRows } from "@glowingcat/ai.slint";
AiEndpointRows {
    endpoint <=> root.ai-endpoint;  api-key <=> root.ai-api-key;  model <=> root.ai-model;
    models: root.ai-models;  model-index <=> root.ai-model-index;
    loading: root.ai-loading;  status: root.ai-status;  status-is-error: root.ai-status-is-error;
    lookup => { root.ai-lookup(); }
}
```

The user types an endpoint (`http://localhost:11434` for Ollama,
`https://api.openai.com/v1`, …) and an API key (blank for a local server).
After a pause in typing the rows call `lookup()`; the app starts a
`kit::ai::ModelLookup` and, when it is done, shows the result with
`ModelChoices::from_result`. Model then becomes a popup of the models at the
endpoint; if the server has no model list, it stays a text field. See
`template/src/main.rs` (`start_ai_lookup`) for the ten lines of wiring.

The API key is stored in the settings file, which is readable by its owner
only. A key is never sent over plain `http` to another machine.

## Packaging and workflows

Each app describes itself once, in the crate that builds its GUI
(`gui/Cargo.toml`, or the root `Cargo.toml` for a single-crate app):

```toml
[package.metadata.glowingcat]
name = "CompareCaracal"            # .app, .dmg and release names
slug = "comparecaracal"            # file and package names
bundle_id = "com.comparecaracal.gui"
cli = "comparecaracal"             # optional command-line binary
```

The optional keys and their defaults are listed in `packaging/meta.py`.

The app's workflows then call the kit's, at the same tag as its kit
dependency:

```yaml
# .github/workflows/ci.yml
jobs:
  test:
    uses: richlesh/GlowingCatRustKit/.github/workflows/rust-app-ci.yml@2.12.0
    secrets: inherit

# .github/workflows/release.yml (dispatched with a version, or on a tag push)
jobs:
  release:
    permissions: { contents: write, id-token: write }
    uses: richlesh/GlowingCatRustKit/.github/workflows/rust-app-release.yml@2.12.0
    with:
      version: ${{ inputs.version }}
      dry-run: ${{ inputs.dry-run || false }}
    secrets: inherit
```

The release workflow takes the packaging scripts from the kit commit in the
app's `Cargo.lock`. A dry run builds, signs and packages everything but
commits, tags and publishes nothing. The Inno Setup script
(`packaging/windows/<slug>.iss`), the `.desktop` file and the `cargo deb` /
`cargo generate-rpm` tables stay in each app, since they differ between apps.

To build a `.dmg` locally, from the app's repository root:

```bash
cargo build --release --workspace --target aarch64-apple-darwin
../GlowingCatRustKit/packaging/macos_bundle.sh aarch64-apple-darwin dist
```

It signs when `GLOWINGCAT_SIGN_IDENTITY` (or `GLOWINGCAT_SIGN_IDENTITY_NAME`)
is set.

## Working on the kit and an app together

To work on the kit and an app together, use a `[patch]` override in a
`.cargo/config.toml` in the folder above the repos, never in an app repo
(see PLAN.md §5).

## Building and testing

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python3 -m unittest discover -s packaging
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
