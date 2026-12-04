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
use crate::scan::Finding;
use crate::trash;
use crate::util::{home_dir, percent_decode};
use crate::walk::{dir_size, file_size};

/// Which folder we are triaging. Only safe, well-known user folders — never an
/// arbitrary client-supplied path (we never walk or trash outside these).
#[derive(Clone, Copy, PartialEq)]
pub enum Target {
    Downloads,
}

impl Target {
    pub fn parse(s: &str) -> Option<Target> {
        match s {
            "downloads" => Some(Target::Downloads),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Target::Downloads => "downloads",
        }
    }
    /// The finding id whose card links here.
    pub fn for_finding(id: &str) -> Option<Target> {
        match id {
            "downloads_folder" => Some(Target::Downloads),
            _ => None,
        }
    }
    fn dir(&self) -> Option<PathBuf> {
        match self {
            Target::Downloads => home_dir().map(|h| h.join("Downloads")),
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Target::Downloads => "~/Downloads",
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
fn ext_of(name: &str) -> String {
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
pub fn items(target: Target) -> Vec<Item> {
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
pub fn is_deletable(target: Target, path: &Path) -> bool {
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
        if is_deletable(target, &pb) {
            let _ = trash::to_trash(&pb);
        }
    }
    format!("/triage?target={}", target.as_str())
}

/// Build the AI payload for the triage items as synthetic `Finding`s, so the whole
/// existing AI pipeline (masking via `ai_preview::finding_items`, `/ai-preview`,
/// every backend, audit logging) is reused unchanged. PRIVACY: each synthetic
/// finding's `path` is the real item path — but `finding_items` masks it, and the
/// leaf (the filename) is a user-specific component, so it becomes `<dirN>` and the
/// real filename is NEVER sent. What the AI actually receives is metadata only: the
/// extension (non-personal), the size, the deterministic hint (`heuristic_severity`),
/// a type/ext/hint `description`, and the user's own note (pulled by path, masked).
/// Items keep their order so judgments line up with the rendered rows by index.
pub fn synthetic_findings(items: &[Item], lang_ja: bool) -> Vec<Finding> {
    items
        .iter()
        .map(|it| {
            let ext = if it.is_dir {
                String::new()
            } else {
                ext_of(&it.name)
            };
            Finding {
                id: "triage_item",
                path: it.path.to_string_lossy().into_owned(),
                size: it.size,
                severity: it.hint.as_key(),
                description: hint_desc(it.hint, &ext, it.is_dir, lang_ja),
                action: String::new(),
            }
        })
        .collect()
}

/// A non-personal, metadata-only description for a triaged item: its type and
/// extension plus the deterministic hint's meaning. Contains no filename.
fn hint_desc(hint: Hint, ext: &str, is_dir: bool, ja: bool) -> String {
    let kind = if is_dir {
        if ja {
            "フォルダ".to_string()
        } else {
            "a folder".to_string()
        }
    } else if ext.is_empty() {
        if ja {
            "拡張子なしのファイル".to_string()
        } else {
            "a file (no extension)".to_string()
        }
    } else if ja {
        format!(".{ext} ファイル")
    } else {
        format!("a .{ext} file")
    };
    let meaning = match hint {
        Hint::Keep => t(
            "deterministic hint: keep — media/recording/creative, likely irreplaceable; prefer archiving to external over deleting",
            "決定論ヒント: 保全 — メディア/録音/制作物で再取得不可の可能性。削除より外付けへ退避を",
        ),
        Hint::Duplicate => t(
            "deterministic hint: duplicate — an archive whose unpacked folder exists nearby (likely a redundant copy)",
            "決定論ヒント: 重複候補 — 展開済みフォルダが隣にある書庫（冗長コピーの可能性）",
        ),
        Hint::Redownloadable => t(
            "deterministic hint: re-downloadable — an installer or a cloud/transfer-service export",
            "決定論ヒント: 再取得可 — インストーラ、またはクラウド/転送サービスの書き出し",
        ),
        Hint::Review => t(
            "deterministic hint: review — open it to decide",
            "決定論ヒント: 要確認 — 中身を見て判断",
        ),
    };
    if ja {
        format!("{kind}。{meaning}")
    } else {
        format!("{kind}. {meaning}")
    }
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
    fn handle_post_without_target_is_a_noop_redirect() {
        // No `target` → nothing is trashed and it redirects to the Scan page.
        assert_eq!(handle_post("del=%2Ftmp%2Fx"), "/");
    }

    #[test]
    fn synthetic_findings_never_leak_the_filename_to_the_ai_payload() {
        // A real filename with a personal name must be masked away entirely; only
        // the (non-personal) extension + hint reach the AI. This guards the privacy
        // choice: filenames are NOT sent.
        let items = vec![Item {
            path: PathBuf::from("/Users/someone/Downloads/TsukadaSan_MTG20261116.m4a"),
            name: "TsukadaSan_MTG20261116.m4a".to_string(),
            size: 1024,
            is_dir: false,
            hint: Hint::Keep,
        }];
        let f = synthetic_findings(&items, false);
        assert_eq!(f[0].severity, "keep");
        assert!(
            f[0].description.contains(".m4a"),
            "extension should be sent"
        );
        assert!(
            !f[0].description.contains("Tsukada"),
            "filename must not be in the description"
        );
        // The actual masking source used to build the AI request.
        let sent = serde_json::to_string(&crate::ai_preview::finding_items(&f)).expect("serialize");
        assert!(
            !sent.contains("Tsukada"),
            "filename must NOT reach the AI payload: {sent}"
        );
        assert!(sent.contains(".m4a"), "extension survives in the payload");
    }
}
