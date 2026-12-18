//! Deletion for the served UI — by default to the Trash, never `rm`, and only for
//! a whitelist of patterns whose finding path IS the thing to delete. This upholds
//! DiskSage's rules: never auto-delete, via the Trash (recoverable), never an
//! arbitrary path.
//!
//! The charter (docs/PRINCIPLES.md §2) carves out one exception: an explicit,
//! per-batch, clearly-labelled *immediate reclaim* of regenerable classes (caches,
//! `node_modules`) when direct removal is the only thing that frees space right
//! away. That path is [`delete_now_logged`] — opt-in, never the default, reached
//! only after the caller's structural scope check, and logged as `direct` (not
//! recoverable). It refuses symlinks so it can't delete through a link out of scope.

use std::path::{Path, PathBuf};

use crate::util::home_dir;
use crate::walk;

/// Patterns whose finding path is exactly the thing to move to Trash. Excludes,
/// on purpose: electron_cache (path is the app bundle), docker_raw (risky while
/// Docker runs), node_modules_aggregate (path is ~/Development), and the caches /
/// snapshots / swap patterns (need a tool-native clean, tmutil or a reboot).
pub const DELETABLE: &[&str] = &[
    "iphone_backup",
    "ollama_models",
    "xcode_derived_data",
    "coresimulator_caches",
    "coresimulator_devices",
    "ios_devicesupport",
];

pub fn is_deletable(id: &str) -> bool {
    DELETABLE.contains(&id)
}

/// Expand a leading `~/` (finding paths are tildified for display) to a real path.
pub fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(path)
}

/// Move a path to the Trash and record it in the deletion log. This is the single
/// choke point every UI delete path (findings, drill-down, folder triage) goes
/// through, so nothing gets removed without an entry. The size is measured here,
/// *before* the move, since afterwards the item is gone. A logging failure never
/// affects the deletion (the record is best-effort).
pub fn to_trash_logged(path: &Path) -> Result<(), String> {
    let size = if path.is_dir() {
        walk::dir_size(path)
    } else {
        walk::file_size(path)
    };
    let res = to_trash(path);
    crate::action_log::record(path, size, "trash", &res);
    res
}

/// Permanently delete a path (no Trash) and log it as `direct`. This is the
/// charter's regenerable-class exception (§2): it frees space *immediately*, which
/// the Trash can't do until emptied — the whole point when the disk is nearly full.
/// It is reached ONLY via an explicit, opt-in "Delete now" action AND only after
/// the caller's structural scope check (e.g. `breakdown::is_deletable`), so it can
/// only ever hit a regenerable sub-item (a `node_modules` under ~/Development, or a
/// direct child of a cache dir), never an arbitrary path. Size is measured before
/// removal; a logging failure never blocks the deletion (best-effort).
pub fn delete_now_logged(path: &Path) -> Result<(), String> {
    let size = if path.is_dir() {
        walk::dir_size(path)
    } else {
        walk::file_size(path)
    };
    let res = delete_now(path);
    crate::action_log::record(path, size, "direct", &res);
    res
}

/// Remove a real file/dir outright. Refuses a symlink (never follow a link out of
/// the scope the caller validated) by checking `symlink_metadata` first. Uses std
/// fs only — no subprocess, cross-platform.
fn delete_now(path: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() {
        return Err("refusing to delete a symlink".into());
    }
    if meta.is_dir() {
        std::fs::remove_dir_all(path).map_err(|e| e.to_string())
    } else {
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
}

/// Move a path to the Trash (never delete outright): macOS via Finder, Linux via
/// `gio trash` or `trash` (trash-cli). Other platforms are not supported yet.
pub fn to_trash(path: &Path) -> Result<(), String> {
    let p = path.to_string_lossy().to_string();
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "tell application \"Finder\" to delete POSIX file \"{}\"",
            p.replace('\\', "\\\\").replace('"', "\\\"")
        );
        let out = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
    #[cfg(target_os = "linux")]
    {
        let attempts: [(&str, &[&str]); 2] = [("gio", &["trash", &p]), ("trash", &[&p])];
        for (bin, args) in attempts {
            if let Ok(out) = std::process::Command::new(bin).args(args).output() {
                if out.status.success() {
                    return Ok(());
                }
            }
        }
        Err("no trash tool found (install trash-cli or gio)".into())
    }
    #[cfg(target_os = "windows")]
    {
        // Move to the Recycle Bin via VB.FileSystem (SendToRecycleBin) — the
        // Windows equivalent of the Trash, recoverable, no `rm`.
        let escaped = p.replace('\'', "''");
        let method = if path.is_dir() {
            "DeleteDirectory"
        } else {
            "DeleteFile"
        };
        let ps = format!(
            "Add-Type -AssemblyName Microsoft.VisualBasic; \
             [Microsoft.VisualBasic.FileIO.FileSystem]::{method}('{escaped}',\
             'OnlyErrorDialogs','SendToRecycleBin')"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = p;
        Err("trash is not supported on this platform yet".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unique scratch dir under the OS temp dir (hermetic — no $DISKSAGE_HOME, no
    /// real user paths), cleaned up by the caller.
    fn scratch(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        p.push(format!("disksage-trash-test-{tag}-{nanos}"));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn delete_now_removes_a_real_directory_tree() {
        let root = scratch("dir");
        let target = root.join("node_modules");
        std::fs::create_dir_all(target.join("pkg")).unwrap();
        std::fs::write(target.join("pkg/index.js"), b"x").unwrap();
        assert!(target.is_dir());
        let res = delete_now(&target);
        assert!(res.is_ok(), "deletes a real dir: {res:?}");
        assert!(!target.exists(), "the tree is gone");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn delete_now_refuses_a_symlink_and_leaves_the_target_intact() {
        use std::os::unix::fs::symlink;
        let root = scratch("link");
        // A real dir with a file, and a symlink pointing at it.
        let real = root.join("real_dir");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join("keep.txt"), b"keep").unwrap();
        let link = root.join("link_to_dir");
        symlink(&real, &link).unwrap();
        // Refused — and the thing it points at must survive untouched.
        let res = delete_now(&link);
        assert!(res.is_err(), "a symlink is refused");
        assert!(real.join("keep.txt").exists(), "target is left intact");
        let _ = std::fs::remove_dir_all(&root);
    }
}
