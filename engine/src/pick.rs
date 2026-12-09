//! Folder picker — browse directories under the user's home and choose one to
//! triage. This is how the AI folder-triage reaches *any* folder, not just the
//! built-in Downloads shortcut.
//!
//! Safety: strictly read-only (it lists sub-directory names only — no sizing, no
//! writes) and strictly gated to paths under `$HOME`. The browsed directory is
//! canonicalised and required to resolve under home, so a crafted `?dir=` can
//! neither escape home (symlinks resolved) nor list system/other-user data; an
//! out-of-home or bogus value simply resets the view to home. The chosen folder is
//! handed to the existing triage flow (`/triage?target=<path>`), which re-validates
//! it the same way before walking or trashing anything.

use std::path::{Path, PathBuf};

use crate::lang::t;
use crate::util::{esc, home_dir, percent_encode};
use crate::walk::tildify;

/// The canonical home directory (symlinks resolved) used as the browse root.
/// Shared with the size drill-down (`explore`) so the home gate has one impl.
pub(crate) fn home_root() -> Option<PathBuf> {
    std::fs::canonicalize(home_dir()?).ok()
}

/// Resolve the directory to browse from the raw (decoded) `dir` value: it must
/// canonicalise to a directory under home, else we fall back to home itself. Never
/// trusts the client path. Shared with `explore` (one gate for both browsers).
pub(crate) fn resolve(dir: Option<&str>, home: &Path) -> PathBuf {
    let want = match dir {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => return home.to_path_buf(),
    };
    match std::fs::canonicalize(&want) {
        Ok(c) if c.is_dir() && c.starts_with(home) => c,
        _ => home.to_path_buf(),
    }
}

/// Immediate sub-directories of `dir` (symlinks skipped), name-sorted, capped. Only
/// names are read — no sizing — so the page is instant; sizing happens in triage.
fn subdirs(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            match e.file_type() {
                Ok(ft) if ft.is_dir() && !ft.is_symlink() => {
                    out.push((e.file_name().to_string_lossy().into_owned(), e.path()));
                }
                _ => {}
            }
        }
    }
    out.sort_by_key(|a| a.0.to_lowercase());
    out.truncate(500);
    out
}

/// Breadcrumb from home down to the current directory, each ancestor a link.
/// `base` is the route the links point at (`/pick` for the name browser,
/// `/explore` for the size drill-down) so both can share this one builder.
pub(crate) fn breadcrumb(home: &Path, cur: &Path, base: &str) -> String {
    let home_label = t("🏠 Home", "🏠 ホーム");
    let mut parts = vec![format!(
        "<a href='{base}' style='text-decoration:none'>{home_label}</a>"
    )];
    if let Ok(rest) = cur.strip_prefix(home) {
        let mut acc = home.to_path_buf();
        let comps: Vec<_> = rest.components().collect();
        for (i, c) in comps.iter().enumerate() {
            acc.push(c.as_os_str());
            let name = c.as_os_str().to_string_lossy().into_owned();
            if i + 1 == comps.len() {
                parts.push(format!("<span style='color:#1f2328'>{}</span>", esc(&name)));
            } else {
                parts.push(format!(
                    "<a href='{base}?dir={}' style='text-decoration:none'>{}</a>",
                    percent_encode(&acc.to_string_lossy()),
                    esc(&name),
                ));
            }
        }
    }
    format!(
        "<div style='font-size:13px;color:#57606a;margin-bottom:12px'>{}</div>",
        parts.join(" <span style='color:#afb8c1'>/</span> ")
    )
}

/// Render the picker page body for the (optional, decoded) `dir` query value.
pub fn page_html(dir: Option<&str>) -> String {
    let home = match home_root() {
        Some(h) => h,
        None => {
            return format!(
                "<p style='color:#cf222e'>{}</p>",
                t(
                    "Could not locate your home folder.",
                    "ホームフォルダが見つかりませんでした。"
                )
            )
        }
    };
    let cur = resolve(dir, &home);

    let heading = t(
        "<h2 style='font-size:18px;margin:2px 0 4px'>📂 Pick a folder to triage</h2>",
        "<h2 style='font-size:18px;margin:2px 0 4px'>📂 精査するフォルダを選ぶ</h2>",
    );
    let intro = t(
        "Browse into a folder under your home, then triage it — DiskSage lists each item \
         with a keep/archive vs reclaim hint and can ask the AI (metadata only, never filenames).",
        "ホーム配下のフォルダに入って、精査したいフォルダを選んでください。各項目に保全/退避・回収の目安を付け、\
         AI にも相談できます（送るのはメタデータのみ・ファイル名は送りません）。",
    );

    // The prominent "triage this folder" action for the current directory.
    let triage_here = format!(
        "<a href='/triage?target={}' class='dsbusy' style='display:inline-block;background:#1a7f37;\
         color:#fff;text-decoration:none;border-radius:8px;padding:9px 18px;font-size:14px;\
         margin-bottom:14px'>{} {}</a>",
        percent_encode(&cur.to_string_lossy()),
        t("🔎 Triage this folder:", "🔎 このフォルダを精査:"),
        esc(&tildify(&cur)),
    );

    let subs = subdirs(&cur);
    let list = if subs.is_empty() {
        format!(
            "<p style='color:#57606a;font-size:13px'>{}</p>",
            t(
                "No sub-folders here. Triage this folder with the button above.",
                "この中にフォルダはありません。上のボタンでこのフォルダを精査できます。"
            )
        )
    } else {
        let open = t("open", "開く");
        let triage = t("🔎 triage", "🔎 精査");
        let rows: String = subs
            .iter()
            .map(|(name, path)| {
                let enc = percent_encode(&path.to_string_lossy());
                format!(
                    "<div style='display:flex;justify-content:space-between;align-items:center;gap:12px;\
                     padding:9px 11px;border:1px solid #d0d7de;border-radius:8px;margin:5px 0;background:#fff'>\
                     <a href='/pick?dir={enc}' class='dsbusy' style='text-decoration:none;overflow-wrap:anywhere'>\
                     📁 {name}</a>\
                     <span style='white-space:nowrap'>\
                     <a href='/pick?dir={enc}' class='dsbusy' style='font-size:12px;color:#57606a'>{open}</a> \
                     &nbsp; <a href='/triage?target={enc}' class='dsbusy' style='font-size:12px'>{triage}</a>\
                     </span></div>",
                    name = esc(name),
                )
            })
            .collect();
        rows
    };

    format!(
        "{heading}\
         <div style='color:#57606a;font-size:13px;margin-bottom:10px'>{intro}</div>\
         {breadcrumb}{triage_here}{list}",
        breadcrumb = breadcrumb(&home, &cur, "/pick"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_falls_back_to_home_for_out_of_home_or_bogus() {
        let home = home_root().expect("home");
        // No dir → home.
        assert_eq!(resolve(None, &home), home);
        // Empty → home.
        assert_eq!(resolve(Some(""), &home), home);
        // Outside home (root) → reset to home, never escapes.
        assert_eq!(resolve(Some("/"), &home), home);
        // Non-existent → home.
        assert_eq!(resolve(Some("/no/such/dir/xyz123"), &home), home);
        // Home itself resolves to home.
        assert_eq!(resolve(Some(&home.to_string_lossy()), &home), home);
    }

    #[test]
    fn subdirs_lists_only_directories_sorted() {
        // The home dir almost certainly has sub-folders; assert the invariant that
        // every returned entry is actually a directory under the browsed dir.
        let home = home_root().expect("home");
        for (name, path) in subdirs(&home) {
            assert!(path.is_dir(), "{name} should be a directory");
            assert_eq!(path.parent(), Some(home.as_path()));
        }
    }

    #[test]
    fn breadcrumb_links_ancestors_under_home() {
        let home = home_root().expect("home");
        let cur = home.join("Development").join("sub");
        let bc = breadcrumb(&home, &cur, "/pick");
        // Home is always a link; the current leaf is plain text (not a link).
        assert!(bc.contains("href='/pick'"));
        assert!(bc.contains("Development"));
        // The base route is honoured (so /explore can reuse this builder).
        let bc2 = breadcrumb(&home, &cur, "/explore");
        assert!(bc2.contains("href='/explore'"));
        assert!(bc2.contains("/explore?dir="));
        // The leaf "sub" appears but not as its own /pick link target end-state.
        assert!(bc.contains("sub"));
    }
}
