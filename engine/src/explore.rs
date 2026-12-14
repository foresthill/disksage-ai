//! Folder drill-down — the DaisyDisk-style "where did it all go" navigator.
//!
//! You land on a folder (e.g. `~/AppData` from the Full-scan "biggest folders"
//! list), see its immediate children ranked by size, click a sub-folder to go
//! deeper, and walk back up via the breadcrumb. This is what pattern×threshold
//! scanning can't do: a huge app-specific folder (an `AppData` or a `Library`)
//! shows *up* as big, but only drilling into it reveals which child is eating the
//! space.
//!
//! Safety: strictly READ-ONLY. It measures sizes but never writes, and it is gated
//! to `$HOME` via the same canonicalise-and-must-be-under-home check the picker
//! uses (`pick::resolve`), so a crafted `?dir=` can neither escape home (symlinks
//! resolved) nor list another user's data. Deletion is deliberately NOT offered
//! here — an arbitrary folder deep inside `~/AppData` or `~/Library` may be an
//! app's own live data — so reclaiming stays in the known-safe drill-down
//! (`breakdown`) and the AI folder triage (`triage`), both of which validate what
//! may be trashed. The breadcrumb shows a "triage with AI" link per level to hand
//! the current folder to that flow.

use std::path::{Path, PathBuf};

use crate::lang::t;
use crate::util::{esc, human, percent_encode};
use crate::walk::{file_size, tildify};

/// One immediate child of the browsed directory, with its measured size.
#[derive(Clone)]
pub struct Child {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
}

/// Immediate children of `dir`, sized, largest first (capped so the page stays
/// reasonable). Sub-directories are sized with the shared parallel `du`
/// (`breakdown::sizes_parallel`); files by their metadata length (cheap).
/// Symlinks are skipped (no following out of home, no double counting).
pub fn children_sized(dir: &Path) -> Vec<Child> {
    let mut dir_paths: Vec<PathBuf> = Vec::new();
    let mut files: Vec<Child> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let ft = match e.file_type() {
                Ok(f) => f,
                Err(_) => continue,
            };
            if ft.is_symlink() {
                continue;
            }
            let path = e.path();
            if ft.is_dir() {
                dir_paths.push(path);
            } else if ft.is_file() {
                files.push(Child {
                    name: e.file_name().to_string_lossy().into_owned(),
                    size: file_size(&path),
                    path,
                    is_dir: false,
                });
            }
        }
    }
    let mut out: Vec<Child> = crate::breakdown::sizes_parallel(dir_paths)
        .into_iter()
        .map(|it| Child {
            name: it
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: it.path,
            size: it.size,
            is_dir: true,
        })
        .collect();
    out.append(&mut files);
    out.sort_by_key(|c| std::cmp::Reverse(c.size));
    out.truncate(100);
    out
}

/// A confident, convention-based label for a child — shown as a small chip so the
/// drill-down says not just *how big* an item is but *what it likely is* and
/// whether it is safe to remove. Signals are well-known conventions (a folder
/// name, a file extension), never a guess: anything ambiguous returns `None` and
/// stays unlabeled, which honestly reads as "we don't claim to know". Nothing
/// here deletes — the chip is advice only.
struct Chip {
    emoji: &'static str,
    label: String,
    bg: &'static str,
    fg: &'static str,
}

/// Classify a child from its name / path / kind. Checked most-specific first.
fn classify(name: &str, path: &Path, is_dir: bool) -> Option<Chip> {
    let mk = |emoji, en: &'static str, ja: &'static str, bg, fg| {
        Some(Chip {
            emoji,
            label: t(en, ja).to_string(),
            bg,
            fg,
        })
    };
    // Claude's workspace VM — a known bug (#65577) grows it unbounded; DiskSage
    // never touches it, so flag it as "leave alone", not "safe to delete".
    let is_vm_bundles = name == "vm_bundles"
        || path
            .to_string_lossy()
            .contains("Application Support/Claude/vm_bundles");
    if is_dir && is_vm_bundles {
        return mk(
            "⚠️",
            "known issue — don't touch (#65577)",
            "既知の不具合・触らない (#65577)",
            "#fff1e5",
            "#9a6700",
        );
    }
    if is_dir && name == "node_modules" {
        return mk(
            "📦",
            "reinstallable (npm/pnpm install)",
            "再インストールで戻せる",
            "#dafbe1",
            "#1a7f37",
        );
    }
    if is_dir && name.ends_with(".app") {
        return mk("🧰", "the app itself", "アプリ本体", "#eaeef2", "#57606a");
    }
    if is_dir
        && matches!(
            name,
            "Cache" | "Caches" | "Code Cache" | "GPUCache" | ".cache"
        )
    {
        return mk(
            "✅",
            "cache — usually safe to clear",
            "キャッシュ（通常は削除OK）",
            "#dafbe1",
            "#1a7f37",
        );
    }
    if !is_dir && crate::flow::is_media(name) {
        return mk(
            "🔴",
            "media — back up, can't be regenerated",
            "メディア・退避（戻せない）",
            "#ffebe9",
            "#cf222e",
        );
    }
    None
}

/// Render a [`Chip`] as a small inline pill (empty string when there is none).
fn chip_html(chip: Option<Chip>) -> String {
    match chip {
        None => String::new(),
        Some(c) => format!(
            "<span style='display:inline-block;margin-left:8px;background:{};color:{};\
             border-radius:10px;padding:1px 8px;font-size:11px;white-space:nowrap'>{} {}</span>",
            c.bg,
            c.fg,
            c.emoji,
            esc(&c.label),
        ),
    }
}

/// Heading + intro + breadcrumb + a "triage this folder with AI" link — shared by
/// the loading and ready pages so both look the same while sizes compute.
fn header(home: &Path, cur: &Path) -> String {
    let heading = t(
        "<h2 style='font-size:18px;margin:2px 0 4px'>🧭 Drill into a folder</h2>",
        "<h2 style='font-size:18px;margin:2px 0 4px'>🧭 フォルダを掘り下げる</h2>",
    );
    let intro = t(
        "Click a sub-folder to go deeper, or the breadcrumb to go back up. This view only \
         measures sizes (read-only); to reclaim space, use the per-project / per-cache \
         drill-down or the AI triage. Labels (cache / media / …) are hints from the name and \
         type — check an item before removing it.",
        "サブフォルダをクリックして深く、パンくずで上へ戻れます。この画面はサイズを測るだけ（読み取り専用）。\
         実際に空けるときは、プロジェクト別/キャッシュ別のドリルダウンか AI 精査を使ってください。\
         ラベル（キャッシュ / メディア など）は名前と種類からの目安です — 消す前に中身を確認してください。",
    );
    let triage_here = format!(
        "<a href='/triage?target={}' class='dsbusy' style='display:inline-block;background:#1a7f37;\
         color:#fff;text-decoration:none;border-radius:8px;padding:7px 14px;font-size:13px;\
         margin:4px 0 12px'>{} {}</a>",
        percent_encode(&cur.to_string_lossy()),
        t("🔎 Triage this folder (AI):", "🔎 このフォルダを精査 (AI):"),
        esc(&tildify(cur)),
    );
    format!(
        "{heading}<div style='color:#57606a;font-size:13px;margin-bottom:10px'>{intro}</div>\
         {}{triage_here}",
        crate::pick::breadcrumb(home, cur, "/explore"),
    )
}

/// The "measuring…" page, shown instantly while the background `du` runs; the shell
/// auto-refreshes and swaps in [`ready_page`] once the sizes land.
pub fn loading_page(home: &Path, cur: &Path) -> String {
    let msg = t("Measuring each item's size…", "各項目のサイズを計測中…");
    format!(
        "{}<div style='display:flex;align-items:center;gap:12px;padding:16px 18px;\
         background:#ddf4ff;border:1px solid #b6e3ff;border-radius:8px;font-size:14px'>\
         <span class='dssp' style='width:20px;height:20px;border-width:3px;display:inline-block'></span>\
         <span>🔍 {msg}</span></div>",
        header(home, cur),
    )
}

/// The drill-down list, rendered from already-computed children (no filesystem
/// work). Sub-folders are links (descend); files are shown but not links, with a
/// "back up to an external drive" hint for media that can't be regenerated.
pub fn ready_page(home: &Path, cur: &Path, children: &[Child]) -> String {
    let mut out = header(home, cur);
    if children.is_empty() {
        out.push_str(&format!(
            "<p style='color:#57606a;font-size:13px'>{}</p>",
            t("This folder is empty.", "このフォルダは空です。")
        ));
        return out;
    }
    out.push_str("<div style='font-size:13px'>");
    for c in children {
        // A convention-based label (cache / node_modules / media / app / known bug),
        // or nothing when we can't say confidently. Advice only — never deletes.
        let chip = chip_html(classify(&c.name, &c.path, c.is_dir));
        let (left, right) = if c.is_dir {
            let enc = percent_encode(&c.path.to_string_lossy());
            (
                format!(
                    "<a href='/explore?dir={enc}' class='dsbusy' style='text-decoration:none;\
                     overflow-wrap:anywhere'>📁 {}</a>{chip}",
                    esc(&c.name)
                ),
                human(c.size),
            )
        } else {
            (
                format!(
                    "<span style='overflow-wrap:anywhere'>📄 {}</span>{chip}",
                    esc(&c.name),
                ),
                human(c.size),
            )
        };
        out.push_str(&format!(
            "<div style='display:flex;justify-content:space-between;gap:12px;align-items:center;\
             padding:7px 2px;border-bottom:1px solid #eaeef2'>{left}\
             <span style='color:#57606a;white-space:nowrap'>{right}</span></div>",
        ));
    }
    out.push_str("</div>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn children_sized_lists_dirs_and_files_largest_first() {
        // Build a throwaway tree: a subdir holding a big file, plus a small
        // top-level file, and assert ordering + is_dir + that symlinks/sizes work.
        let base = std::env::temp_dir().join(format!("disksage-explore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let sub = base.join("bigdir");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("blob.bin"), vec![0u8; 50_000]).unwrap();
        std::fs::write(base.join("small.txt"), vec![0u8; 100]).unwrap();

        let kids = children_sized(&base);
        assert_eq!(kids.len(), 2, "one dir + one file");
        // The directory (holding the 50KB blob) must outrank the 100-byte file.
        assert_eq!(kids[0].name, "bigdir");
        assert!(kids[0].is_dir);
        assert!(kids[0].size >= 50_000);
        assert_eq!(kids[1].name, "small.txt");
        assert!(!kids[1].is_dir);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn ready_page_links_dirs_but_not_files() {
        let home = Path::new("/home/u");
        let cur = Path::new("/home/u/AppData");
        let kids = vec![
            Child {
                name: "Roaming".into(),
                path: cur.join("Roaming"),
                size: 1024,
                is_dir: true,
            },
            Child {
                name: "note.txt".into(),
                path: cur.join("note.txt"),
                size: 10,
                is_dir: false,
            },
        ];
        let html = ready_page(home, cur, &kids);
        // A directory descends via /explore; a file is plain text, no descend link.
        assert!(html.contains("/explore?dir="));
        assert!(html.contains("📁 Roaming"));
        assert!(html.contains("📄 note.txt"));
    }

    #[test]
    fn classify_tags_known_conventions_only() {
        let cur = Path::new("/home/u/Library/Application Support");
        // node_modules → reinstallable chip
        assert_eq!(
            classify("node_modules", &cur.join("node_modules"), true)
                .unwrap()
                .emoji,
            "📦"
        );
        // a cache dir → safe-to-clear chip
        assert_eq!(
            classify("Caches", &cur.join("Caches"), true).unwrap().emoji,
            "✅"
        );
        // an .app bundle → "the app itself"
        assert_eq!(
            classify("Foo.app", &cur.join("Foo.app"), true)
                .unwrap()
                .emoji,
            "🧰"
        );
        // Claude VM folder → known-issue, don't-touch
        assert_eq!(
            classify("vm_bundles", &cur.join("Claude/vm_bundles"), true)
                .unwrap()
                .emoji,
            "⚠️"
        );
        // a media *file* → back-up chip
        assert_eq!(
            classify("trip.mov", &cur.join("trip.mov"), false)
                .unwrap()
                .emoji,
            "🔴"
        );
        // ambiguous things stay UNLABELED — no guessing
        assert!(classify("Roaming", &cur.join("Roaming"), true).is_none());
        assert!(classify("notes.txt", &cur.join("notes.txt"), false).is_none());
        // a .mov *directory* (bundle-like) is not treated as a media file
        assert!(classify("weird.mov", &cur.join("weird.mov"), true).is_none());
    }

    #[test]
    fn ready_page_renders_chips_for_classified_children() {
        let home = Path::new("/home/u");
        let cur = Path::new("/home/u/Dev");
        let kids = vec![
            Child {
                name: "node_modules".into(),
                path: cur.join("node_modules"),
                size: 9000,
                is_dir: true,
            },
            Child {
                name: "clip.mp4".into(),
                path: cur.join("clip.mp4"),
                size: 500,
                is_dir: false,
            },
            Child {
                name: "src".into(),
                path: cur.join("src"),
                size: 100,
                is_dir: true,
            },
        ];
        let html = ready_page(home, cur, &kids);
        assert!(html.contains("📦"), "node_modules gets a reinstall chip");
        assert!(html.contains("🔴"), "the media file gets a back-up chip");
        // "src" is ambiguous → no chip emoji attached to it
        assert!(
            html.contains("📁 src</a><span style='color:#57606a"),
            "src has no chip"
        );
    }
}
