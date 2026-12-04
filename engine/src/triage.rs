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

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::lang::t;
use crate::notes;
use crate::trash;
use crate::util::{esc, home_dir, human, percent_decode, percent_encode};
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
    fn label(&self) -> &'static str {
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
    fn chip(&self) -> (&'static str, &'static str) {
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
    fn deletable(&self) -> bool {
        matches!(self, Hint::Duplicate | Hint::Redownloadable)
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

/// Heading + intro + back link, shared by the loading and ready pages.
fn header(target: Target) -> String {
    let heading = t(
        "<h2 style='font-size:18px;margin:2px 0 4px'>🔎 Triage — ",
        "<h2 style='font-size:18px;margin:2px 0 4px'>🔎 精査 — ",
    );
    let intro = t(
        "Your files, with a quick hint per item. Media, recordings and creative files \
         are irreplaceable — archive them to an external drive rather than delete. \
         One-click Trash is offered only for duplicates and re-downloadable items.",
        "あなたのファイルに、項目ごとの目安を付けました。メディア・録音・制作物は二度と戻せません \
         — 削除せず外付けへ退避を。ワンクリック削除は重複・再取得可のものだけに出します。",
    );
    let back = t("← Back to Scan", "← スキャンに戻る");
    format!(
        "{heading}{}</h2>\
         <div style='color:#57606a;font-size:13px;margin-bottom:6px'>{intro}</div>\
         <div style='margin-bottom:14px'><a href='/' class='dsbusy'>{back}</a></div>",
        target.label(),
    )
}

/// The "computing…" page: sizing each child (a `du` per folder) is slow, so this is
/// shown instantly while the work runs on a background thread; the shell auto-
/// refreshes and swaps in [`ready_page`] once the sizes land.
pub fn loading_page(target: Target) -> String {
    let msg = t("Measuring each item's size…", "各項目のサイズを計測中…");
    format!(
        "{}<div style='display:flex;align-items:center;gap:12px;padding:16px 18px;\
         background:#ddf4ff;border:1px solid #b6e3ff;border-radius:8px;font-size:14px'>\
         <span class='dssp' style='width:20px;height:20px;border-width:3px;display:inline-block'></span>\
         <span>🔍 {msg}</span></div>",
        header(target),
    )
}

/// One item row (inside the delete form). Shows the type icon, name, size, the
/// deterministic hint chip, a "reveal in Finder" link, the user's pulled note (📝)
/// with an edit link that returns here, and — only for reclaimable hints — a
/// "move to Trash" checkbox.
fn row_html(target: Target, it: &Item, notes_map: &BTreeMap<String, String>) -> String {
    let (chip_label, chip_color) = it.hint.chip();
    let icon = if it.is_dir { "📁" } else { "📄" };
    let path_str = it.path.to_string_lossy();
    // Reclaimable items get a checkbox; irreplaceable/review items get a nudge.
    let checkbox = if it.hint.deletable() {
        format!(
            "<input type='checkbox' name='del' value='{}' style='width:16px;height:16px;flex:none'>",
            esc(&path_str),
        )
    } else {
        String::new()
    };
    // Reveal-in-Finder link (delegated listener in the shell POSTs to /reveal).
    let reveal = {
        let title = t("Reveal in Finder", "Finder で開く");
        format!(
            "<a href='#' class='dsrev' data-path='{p}' title='{title}' \
             style='color:#57606a;font-size:12px;text-decoration:none;cursor:pointer;\
             border-bottom:1px dotted #afb8c1'>📂 {title}</a>",
            p = esc(&path_str),
        )
    };
    // The pulled Layer-2 note (📝) + an edit link that comes back to this triage view.
    let note_href = format!(
        "/note?path={}&from=triage:{}",
        percent_encode(&path_str),
        target.as_str()
    );
    let note_block = match notes::for_path(notes_map, &path_str) {
        Some(note) => format!(
            "<div style='margin-top:6px;background:#f6f8fa;border:1px solid #d0d7de;border-radius:6px;\
             padding:6px 9px;font-size:13px;white-space:pre-wrap'>📝 {}\
             <div style='margin-top:3px'><a href='{note_href}' style='font-size:12px'>{}</a></div></div>",
            esc(note),
            t("Edit note", "メモを編集"),
        ),
        None => format!(
            "<div style='margin-top:6px'><a href='{note_href}' style='font-size:12px;color:#57606a'>{}</a></div>",
            t("📝 Add a note", "📝 メモを書く"),
        ),
    };
    // Media/review items: an explicit "archive to external" nudge instead of delete.
    let nudge = if matches!(it.hint, Hint::Keep) {
        format!(
            "<div style='margin-top:4px;font-size:12px;color:#1a7f37'>{}</div>",
            t("← archive to an external drive", "← 外付けへ退避を")
        )
    } else {
        String::new()
    };
    format!(
        "<div style='display:flex;justify-content:space-between;gap:12px;align-items:flex-start;\
         padding:9px 11px;border:1px solid #d0d7de;border-radius:8px;margin:6px 0;background:#fff'>\
         <div style='min-width:0'>\
         <div style='display:flex;align-items:center;gap:8px'>{checkbox}\
         <span style='overflow-wrap:anywhere'>{icon} {name}</span></div>\
         <div style='margin-top:5px'>\
         <span style='background:{chip_color};color:#fff;font-size:11px;padding:2px 8px;border-radius:10px'>{chip_label}</span> \
         {reveal}</div>{nudge}{note_block}</div>\
         <span style='color:#57606a;white-space:nowrap'>{size}</span></div>",
        name = esc(&it.name),
        size = human(it.size),
    )
}

/// The triage picker, rendered from already-computed items (no filesystem work).
pub fn ready_page(target: Target, items: &[Item]) -> String {
    let mut out = header(target);
    if items.is_empty() {
        out.push_str(&format!(
            "<p style='color:#57606a'>{}</p>",
            t("Nothing to show.", "表示する項目はありません。")
        ));
        return out;
    }
    let notes_map = notes::all();
    let any_deletable = items.iter().any(|i| i.hint.deletable());
    let confirm = t(
        "Move the selected items to the Trash? (recoverable)",
        "選択した項目をゴミ箱へ移動しますか？（復元可能）",
    );
    out.push_str(&format!(
        "<form method='post' action='/triage' onsubmit='return confirm(\"{confirm}\")'>\
         <input type='hidden' name='target' value='{}'>",
        target.as_str()
    ));
    for it in items {
        out.push_str(&row_html(target, it, &notes_map));
    }
    if any_deletable {
        let button = t("🗑 Move selected to Trash", "🗑 選択項目をゴミ箱へ");
        let note = t(
            "Only duplicates and re-downloadable items can be ticked. Checked items go to \
             the Trash (recoverable) — never deleted outright. Everything else: archive it, \
             or open it in Finder to decide.",
            "チェックできるのは重複候補・再取得可のみ。選んだ項目はゴミ箱へ（復元可）— 完全削除は \
             しません。それ以外は外付けへ退避するか、Finder で中身を確認してください。",
        );
        out.push_str(&format!(
            "<button type='submit' style='margin-top:10px;background:#cf222e;color:#fff;border:0;\
             border-radius:8px;padding:9px 18px;font-size:14px;cursor:pointer'>{button}</button>\
             <div style='color:#57606a;font-size:12px;margin-top:6px'>{note}</div>"
        ));
    } else {
        out.push_str(&format!(
            "<div style='color:#57606a;font-size:12px;margin-top:10px'>{}</div>",
            t(
                "Nothing here is a one-click delete candidate — archive what you want to keep, \
                 or open items in Finder to decide.",
                "ここにワンクリック削除候補はありません — 残すものは退避し、判断は Finder で中身を確認して。",
            )
        ));
    }
    out.push_str("</form>");
    out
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
}
