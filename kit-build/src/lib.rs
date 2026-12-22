//! Helpers for an app's `build.rs`.
//!
//! For now this only registers the kit's Slint library, so app `.slint` files
//! can `import { … } from "@glowingcat/…";`. Phase 6 of `PLAN.md` adds the
//! license-salt file and Windows resources.

use std::collections::HashMap;
use std::path::PathBuf;

/// Name apps use in Slint imports: `"@glowingcat/theme.slint"`.
pub const SLINT_LIBRARY: &str = "glowingcat";

/// The kit's Slint library folder. Both crates live in the same repository,
/// so this works for path and git dependencies alike.
pub fn slint_library_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("kit")
        .join("ui")
}

/// A Slint compiler configuration with the kit library registered. Debug
/// builds keep element debug info so UI tests can find elements by label.
pub fn slint_config() -> slint_build::CompilerConfiguration {
    let debug_build = std::env::var("PROFILE").is_ok_and(|p| p == "debug");
    slint_build::CompilerConfiguration::new()
        .with_library_paths(HashMap::from([(
            SLINT_LIBRARY.to_string(),
            slint_library_dir(),
        )]))
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles)
        .with_debug_info(debug_build)
}

/// Compile an app's main `.slint` file with [`slint_config`], and rebuild
/// when the app's or the kit's Slint files change.
pub fn compile_slint(path: &str) {
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-changed={}", slint_library_dir().display());
    slint_build::compile_with_config(path, slint_config())
        .unwrap_or_else(|e| panic!("compile {path}: {e}"));
}
