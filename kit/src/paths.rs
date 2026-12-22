//! Where Glowing Cat apps keep their files.
//!
//! Settings live in `~/.config/glowingcat/`, the same folder on every
//! platform. Tests can point a thread at a temporary home folder with
//! [`set_home_for_thread`], so they never touch the real settings.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    static HOME_OVERRIDE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Use `home` instead of the real home folder for kit paths on this thread
/// (`None` goes back to the real one). Meant for tests.
pub fn set_home_for_thread(home: Option<PathBuf>) {
    HOME_OVERRIDE.with(|h| *h.borrow_mut() = home);
}

/// The home folder set with [`set_home_for_thread`] on this thread, if any.
pub fn home_override() -> Option<PathBuf> {
    HOME_OVERRIDE.with(|h| h.borrow().clone())
}

/// The home folder (or the override), falling back to the current folder if
/// it can't be found.
pub fn home() -> PathBuf {
    home_override()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `~/.config/glowingcat`, created if missing and limited to the owner (0700
/// on Unix).
pub fn config_dir() -> PathBuf {
    let dir = home().join(".config").join("glowingcat");
    ensure_private_dir(&dir);
    dir
}

/// Create `dir` (and parents) and restrict it to the owner (0700 on Unix).
/// Best effort: failures show up later as load or save errors.
pub fn ensure_private_dir(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
}

/// Write `data` to `path`, creating it owner-only (0600 on Unix).
pub fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = f.set_permissions(std::fs::Permissions::from_mode(0o600));
    }
    f.write_all(data)
}

/// One-time move of an old settings file: if `new` doesn't exist but `legacy`
/// does, move it there (rename, or copy and remove) and make it owner-only.
pub fn migrate_legacy(legacy: &Path, new: &Path) {
    if new.exists() || !legacy.is_file() {
        return;
    }
    if std::fs::rename(legacy, new).is_err() {
        if std::fs::copy(legacy, new).is_err() {
            return;
        }
        let _ = std::fs::remove_file(legacy);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(new, std::fs::Permissions::from_mode(0o600));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_override_is_per_thread() {
        let d = tempfile::tempdir().unwrap();
        set_home_for_thread(Some(d.path().to_path_buf()));
        assert_eq!(home(), d.path());
        let other = std::thread::spawn(home).join().unwrap();
        assert_ne!(other, d.path(), "other threads use the real home");
        set_home_for_thread(None);
        assert_ne!(home(), d.path());
    }

    #[cfg(unix)]
    #[test]
    fn legacy_settings_migrate_with_private_perms() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let legacy = root.join(".app-settings.json");
        std::fs::write(&legacy, b"{\"theme\":\"Light\"}").unwrap();
        std::fs::set_permissions(&legacy, std::fs::Permissions::from_mode(0o644)).unwrap();

        let dir = root.join(".config").join("glowingcat");
        ensure_private_dir(&dir);
        let new = dir.join("app-settings.json");
        migrate_legacy(&legacy, &new);

        assert!(!legacy.exists());
        assert_eq!(std::fs::read(&new).unwrap(), b"{\"theme\":\"Light\"}");
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&new), 0o600);

        // An existing new file is never overwritten by a legacy one.
        std::fs::write(&legacy, b"old").unwrap();
        migrate_legacy(&legacy, &new);
        assert_eq!(std::fs::read(&new).unwrap(), b"{\"theme\":\"Light\"}");

        write_private(&new, b"{}").unwrap();
        assert_eq!(mode(&new), 0o600);
    }
}
