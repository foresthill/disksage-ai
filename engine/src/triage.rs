//! Deterministic folder triage — the read-only + annotate foundation the future
//! AI folder triage (pull-type) sits on top of.
//!
//! It lists a folder's immediate children with sizes and types, pulls the user's
//! per-path notes (Layer-2 personal knowledge) onto each row, and tags each item
//! with a deterministic hint (keep/archive · duplicate · re-downloadable · review)
//! from its name/extension. No AI, nothing sent — just "pull what you already told
//! us about this folder, and apply it."
//!
//! The entry point is `~/Downloads` (the real motivating case: a folder of genuine
//! user data where "archive to external" usually beats delete). Deletion reuses the
//! same safe mechanism as the drill-down picker — a checkbox form that moves the
//! selected *direct children* to the Trash (recoverable) — and is offered ONLY for
//! the clearly-reclaimable hints (duplicate / re-downloadable). Irreplaceable items
//! (media, recordings, creative files) get a "→ archive to external" nudge, never a
//! one-click delete. Every deletion is validated structurally on the POST side, so
//! a crafted path can neither escape the target folder nor trash a keep/review item.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::lang::t;
use crate::trash;
use crate::util::{home_dir, percent_decode, percent_encode};
use crate::walk::{dir_size, file_size, tildify};

/// Which folder we are triaging: a well-known shortcut (`Downloads`), or any folder
/// the user picked via the picker (`Custom`). A custom path is NEVER trusted as-is —
/// `dir()` canonicalises it and requires it to resolve to a directory *under the
/// user's home*, so we can neither walk nor trash outside `$HOME` (symlink escapes
/// included). Every consumer goes through `dir()`, so an out-of-home or bogus path
/// yields `None` → an empty listing and a rejected delete.
#[derive(Clone, PartialEq)]
pub enum Target {
    Downloads,
    /// A user-picked folder. The stored path is the raw (decoded) request value;
    /// it is validated/canonicalised in `dir()`, not here.
    Custom(PathBuf),
}

impl Target {
    /// Parse an already-percent-decoded `target` value. `"downloads"` is the known
    /// shortcut; any absolute path becomes a `Custom` (gated later by `dir()`).
    /// Anything else is rejected (the caller 404s).
    pub fn parse(s: &str) -> Option<Target> {
        match s {
            "downloads" => Some(Target::Downloads),
            p if p.starts_with('/') => Some(Target::Custom(PathBuf::from(p))),
            _ => None,
        }
    }
    /// The canonical, un-encoded `target` value (round-trips through `parse`).
    /// Percent-encode this before putting it in a URL.
    pub fn param(&self) -> String {
        match self {
            Target::Downloads => "downloads".to_string(),
            Target::Custom(p) => p.to_string_lossy().into_owned(),
        }
    }
    /// The finding id whose card links here.
    pub fn for_finding(id: &str) -> Option<Target> {
        match id {
            "downloads_folder" => Some(Target::Downloads),
            _ => None,
        }
    }
    /// The real folder to triage, or `None` if it isn't a readable directory under
    /// the user's home. This is the single security gate for custom targets.
    fn dir(&self) -> Option<PathBuf> {
        match self {
            Target::Downloads => home_dir().map(|h| h.join("Downloads")),
            Target::Custom(p) => {
                let home = std::fs::canonicalize(home_dir()?).ok()?;
                let canon = std::fs::canonicalize(p).ok()?;
                (canon.is_dir() && canon.starts_with(&home)).then_some(canon)
            }
        }
    }
    /// A short display label for the folder (tilde-relative for custom paths).
    pub fn label(&self) -> String {
        match self {
            Target::Downloads => "~/Downloads".to_string(),
            Target::Custom(p) => tildify(p),
        }
    }
}

/// A deterministic, name/extension-based hint for one item. It is advice, not a
/// verdict — the AI layer (later) refines it; here it just steers the eye toward
/// "archive this, it's irreplaceable" vs "this is safe to reclaim".
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hint {
    /// Irreplaceable: media, recordings, creative files → archive to external.
    Keep,
    /// An archive (.zip/.tar/…) that also exists unpacked as a sibling folder.
    Duplicate,
    /// Re-fetchable: Drive/transfer-service exports, installers.
    Redownloadable,
    /// Everything else — open it and decide.
    Review,
}

impl Hint {
    /// (label, colour) for the chip.
    pub fn chip(&self) -> (&'static str, &'static str) {
        match self {
            Hint::Keep => (
                t("keep · archive to external", "保全 · 外付けへ退避"),
                "#1a7f37",
            ),
            Hint::Duplicate => (t("duplicate?", "重複候補"), "#bf8700"),
            Hint::Redownloadable => (t("re-downloadable", "再取得可"), "#0969da"),
            Hint::Review => (t("review", "要確認"), "#6e7781"),
        }
    }
    /// Whether a one-click "move to Trash" checkbox is offered for this hint.
    /// Only the clearly-reclaimable hints — never irreplaceable or unreviewed data.
    pub fn deletable(&self) -> bool {
        matches!(self, Hint::Duplicate | Hint::Redownloadable)
    }
    /// A short, non-personal key for this hint — sent to the AI as the
    /// deterministic heuristic it should refine (never a filename).
    pub fn as_key(&self) -> &'static str {
        match self {
            Hint::Keep => "keep",
            Hint::Duplicate => "duplicate",
            Hint::Redownloadable => "redownloadable",
            Hint::Review => "review",
        }
    }
}

/// Media / recording / creative extensions — irreplaceable user data (archive it).
const MEDIA_EXT: &[&str] = &[
    "mov", "mp4", "m4v", "avi", "mkv", "webm", "heic", "heif", "jpg", "jpeg", "png", "gif", "tiff",
    "raw", "dng", "cr2", "arw", "wav", "aif", "aiff", "m4a", "mp3", "flac", "logicx", "als", "flp",
    "psd", "ai", "sketch", "fig", "prproj", "aep",
];
/// Installer extensions — re-downloadable from the vendor.
const INSTALLER_EXT: &[&str] = &["dmg", "pkg", "exe", "msi", "deb", "appimage"];
/// Archive extensions — a candidate "duplicate" when an unpacked sibling exists.
const ARCHIVE_EXT: &[&str] = &["zip", "tar", "gz", "tgz", "bz2", "rar", "7z"];

/// Lowercased final extension of a file name (empty if none).
pub(crate) fn ext_of(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Classify one item. `dir_names` is the set of lowercased names of the sibling
/// *directories*, used to spot an archive that is also unpacked next to it.
/// Pure (no filesystem access) so it is unit-testable and cheap.
pub fn classify(name: &str, is_dir: bool, dir_names: &HashSet<String>) -> Hint {
    if is_dir {
        return Hint::Review;
    }
    let lower = name.to_ascii_lowercase();
    let ext = ext_of(&lower);
    // Archive whose unpacked sibling folder exists → likely a redundant copy.
    if ARCHIVE_EXT.contains(&ext.as_str()) {
        if let Some(stem) = lower.strip_suffix(&format!(".{ext}")) {
            if dir_names.contains(stem) {
                return Hint::Duplicate;
            }
        }
    }
    // Re-fetchable: installers, and the characteristic names of cloud/transfer dumps.
    if INSTALLER_EXT.contains(&ext.as_str())
        || lower.starts_with("drive-download-")
        || lower.contains("gigafile")
    {
        return Hint::Redownloadable;
    }
    // Irreplaceable media / recordings / creative files → keep & archive.
    if MEDIA_EXT.contains(&ext.as_str()) {
        return Hint::Keep;
    }
    Hint::Review
}

/// One triaged item.
#[derive(Clone)]
pub struct Item {
    pub path: PathBuf, // absolute
    pub name: String,  // display name (final path component)
    pub size: u64,
    pub is_dir: bool,
    pub hint: Hint,
}

/// Size a batch of (path, is_dir) entries concurrently — a directory's recursive
/// `du` is the slow part, so fan it out across a bounded thread pool (mirrors the
/// drill-down picker). Files are a cheap stat.
fn sizes_parallel(entries: Vec<(PathBuf, bool)>) -> Vec<(PathBuf, bool, u64)> {
    let size_one = |p: &Path, is_dir: bool| -> u64 {
        if is_dir {
            dir_size(p)
        } else {
            file_size(p)
        }
    };
    if entries.len() < 2 {
        return entries
            .into_iter()
            .map(|(p, d)| {
                let s = size_one(&p, d);
                (p, d, s)
            })
            .collect();
    }
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 8)
        .min(entries.len());
    let mut chunks: Vec<Vec<(PathBuf, bool)>> = (0..workers).map(|_| Vec::new()).collect();
    for (i, e) in entries.into_iter().enumerate() {
        chunks[i % workers].push(e);
    }
    let handles: Vec<_> = chunks
        .into_iter()
        .map(|chunk| {
            std::thread::spawn(move || {
                chunk
                    .into_iter()
                    .map(|(p, d)| {
                        let s = size_one(&p, d);
                        (p, d, s)
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let mut out = Vec::new();
    for h in handles {
        if let Ok(mut v) = h.join() {
            out.append(&mut v);
        }
    }
    out
}

/// The immediate children of the target folder, largest first (capped so the page
/// stays reasonable), each sized, typed and classified.
pub fn items(target: &Target) -> Vec<Item> {
    let dir = match target.dir() {
        Some(d) => d,
        None => return Vec::new(),
    };
    let mut entries: Vec<(PathBuf, bool)> = Vec::new();
    let mut dir_names: HashSet<String> = HashSet::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let ft = match e.file_type() {
                Ok(f) => f,
                Err(_) => continue,
            };
            if ft.is_symlink() {
                continue; // don't follow / size through symlinks
            }
            let is_dir = ft.is_dir();
            if is_dir {
                dir_names.insert(e.file_name().to_string_lossy().to_ascii_lowercase());
            }
            entries.push((e.path(), is_dir));
        }
    }
    let sized = sizes_parallel(entries);
    let mut out: Vec<Item> = sized
        .into_iter()
        .map(|(path, is_dir, size)| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let hint = classify(&name, is_dir, &dir_names);
            Item {
                path,
                name,
                size,
                is_dir,
                hint,
            }
        })
        .collect();
    out.sort_by_key(|i| std::cmp::Reverse(i.size));
    out.truncate(200);
    out
}

/// Structural check that a posted path may be trashed from this target: it must be
/// a direct child of the target folder, still exist, and classify as a reclaimable
/// hint (duplicate / re-downloadable). Re-derived from disk, never trusting the
/// client — so a crafted path can neither escape the folder nor trash kept data.
pub fn is_deletable(target: &Target, path: &Path) -> bool {
    let dir = match target.dir() {
        Some(d) => d,
        None => return false,
    };
    if !path.exists() || path.parent() != Some(dir.as_path()) {
        return false;
    }
    // Rebuild the sibling-directory set so classify() can spot duplicates exactly
    // as the page did.
    let mut dir_names: HashSet<String> = HashSet::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if e.file_type().map(|f| f.is_dir()).unwrap_or(false) {
                dir_names.insert(e.file_name().to_string_lossy().to_ascii_lowercase());
            }
        }
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let is_dir = path.is_dir();
    classify(&name, is_dir, &dir_names).deletable()
}

/// Handle a POST from the triage picker: trash each selected path that passes
/// `is_deletable`, then redirect back to the triage page.
pub fn handle_post(body: &str) -> String {
    let field = |key: &str| -> Option<String> {
        body.split('&').find_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k == key).then(|| percent_decode(v))
        })
    };
    let target = match field("target").as_deref().and_then(Target::parse) {
        Some(x) => x,
        None => return "/".to_string(),
    };
    for p in body.split('&').filter_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == "del").then(|| percent_decode(v))
    }) {
        let pb = PathBuf::from(&p);
        if is_deletable(&target, &pb) {
            let _ = trash::to_trash_logged(&pb);
        }
    }
    format!("/triage?target={}", percent_encode(&target.param()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(names: &[&str]) -> HashSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn media_is_keep() {
        let d = dirs(&[]);
        assert_eq!(classify("20261124_meeting.m4a", false, &d), Hint::Keep);
        assert_eq!(classify("photo.HEIC", false, &d), Hint::Keep);
        assert_eq!(classify("edit.logicx", false, &d), Hint::Keep);
    }

    #[test]
    fn installers_and_drive_dumps_are_redownloadable() {
        let d = dirs(&[]);
        assert_eq!(classify("Xcode.dmg", false, &d), Hint::Redownloadable);
        assert_eq!(
            classify("drive-download-20260713T090813Z-2-001.zip", false, &d),
            Hint::Redownloadable
        );
    }

    #[test]
    fn archive_with_unpacked_sibling_is_duplicate() {
        // A `.zip` whose unpacked folder sits next to it = redundant copy.
        let d = dirs(&["project_x"]);
        assert_eq!(classify("Project_X.zip", false, &d), Hint::Duplicate);
        // Same archive, but no sibling folder → not a duplicate (plain archive).
        let d2 = dirs(&["something_else"]);
        assert_eq!(classify("Project_X.zip", false, &d2), Hint::Review);
    }

    #[test]
    fn directories_and_unknowns_are_review() {
        let d = dirs(&[]);
        assert_eq!(classify("再撮影", true, &d), Hint::Review);
        assert_eq!(classify("notes.txt", false, &d), Hint::Review);
    }

    #[test]
    fn only_reclaimable_hints_offer_delete() {
        assert!(Hint::Duplicate.deletable());
        assert!(Hint::Redownloadable.deletable());
        assert!(!Hint::Keep.deletable());
        assert!(!Hint::Review.deletable());
    }

    #[test]
    fn parse_and_param_round_trip() {
        assert!(matches!(
            Target::parse("downloads"),
            Some(Target::Downloads)
        ));
        assert_eq!(Target::parse("downloads").unwrap().param(), "downloads");
        // Any absolute path becomes a Custom target, round-tripping its param.
        let t = Target::parse("/Users/x/My Folder").unwrap();
        assert!(matches!(t, Target::Custom(_)));
        assert_eq!(t.param(), "/Users/x/My Folder");
        // Non-path, non-shortcut strings are rejected (the route 404s).
        assert!(Target::parse("evil").is_none());
        assert!(Target::parse("").is_none());
    }

    #[test]
    fn custom_target_is_gated_to_home() {
        // A directory outside the user's home resolves to None, so it is never
        // walked or trashed (the single security gate for custom targets).
        assert!(Target::Custom(PathBuf::from("/")).dir().is_none());
        // The home directory itself (hence anything under it) is accepted.
        if let Some(home) = crate::util::home_dir() {
            assert!(Target::Custom(home).dir().is_some());
        }
    }

    #[test]
    fn handle_post_without_target_is_a_noop_redirect() {
        // No `target` → nothing is trashed and it redirects to the Scan page.
        assert_eq!(handle_post("del=%2Ftmp%2Fx"), "/");
    }
}
