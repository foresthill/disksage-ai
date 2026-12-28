//! Drill-down for aggregate findings: instead of one un-deletable
//! "node_modules total / Caches total" line, show the actual sub-items with
//! sizes and per-item checkboxes, so you can pick exactly what to move to Trash.
//!
//! Two kinds:
//!   - NodeModules — every `node_modules` dir under ~/Development (not the copies
//!     nested inside another node_modules, to avoid double counting)
//!   - LibraryCaches — each app's subfolder directly under ~/Library/Caches
//!
//! Deletion is validated structurally (scope + shape + existence), never by
//! trusting the posted path, and always goes to the Trash.

use std::path::{Path, PathBuf};

use crate::lang::t;
use crate::trash;
use crate::util::{esc, home_dir, human, percent_decode};
use crate::walk::{dir_size, tildify};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    NodeModules,
    LibraryCaches,
    UserCache,
    CargoTarget,
}

/// How the picked items are removed. `Trash` (default) is recoverable; `DeleteNow`
/// is the charter's immediate-reclaim exception (§2) — permanent, but these kinds
/// are all regenerable. Only an explicit `mode=direct` selects `DeleteNow`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Trash,
    DeleteNow,
}

/// Which removal mode a POST asked for (pure). Defaults to `Trash`; only an
/// explicit `mode=direct` field opts into permanent immediate deletion.
fn parse_mode(body: &str) -> Mode {
    if body.split('&').any(|kv| kv == "mode=direct") {
        Mode::DeleteNow
    } else {
        Mode::Trash
    }
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "node_modules" => Some(Kind::NodeModules),
            "library_caches" => Some(Kind::LibraryCaches),
            "user_cache" => Some(Kind::UserCache),
            "cargo_target" => Some(Kind::CargoTarget),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::NodeModules => "node_modules",
            Kind::LibraryCaches => "library_caches",
            Kind::UserCache => "user_cache",
            Kind::CargoTarget => "cargo_target",
        }
    }
    /// The finding id this kind drills into (for the "expand" link in findings).
    pub fn for_finding(id: &str) -> Option<Kind> {
        match id {
            "node_modules_aggregate" => Some(Kind::NodeModules),
            "library_caches" => Some(Kind::LibraryCaches),
            "user_cache" => Some(Kind::UserCache),
            "cargo_target_aggregate" => Some(Kind::CargoTarget),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Item {
    pub path: PathBuf, // absolute
    pub size: u64,
}

fn development_dir() -> Option<PathBuf> {
    home_dir().map(|h| h.join("Development"))
}
fn caches_dir() -> Option<PathBuf> {
    home_dir().map(|h| h.join("Library/Caches"))
}
fn user_cache_dir() -> Option<PathBuf> {
    home_dir().map(|h| h.join(".cache"))
}
/// The container dir for a cache-style kind (its direct subdirs are the items).
fn container_for(kind: Kind) -> Option<PathBuf> {
    match kind {
        Kind::LibraryCaches => caches_dir(),
        Kind::UserCache => user_cache_dir(),
        Kind::NodeModules | Kind::CargoTarget => None,
    }
}

/// Direct sub-directories of `dir` (used by the cache-style kinds). Discovery
/// only — sizing is done afterwards, in parallel.
fn list_subdirs(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() {
                out.push(path);
            }
        }
    }
}

/// Find every `node_modules` dir under `dir` (not recursing into one, to avoid
/// double-counting nested copies). Discovery only — sizing comes later.
fn collect_node_modules(dir: &Path, out: &mut Vec<PathBuf>) {
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    for e in rd.flatten() {
        let path = e.path();
        let ft = match e.file_type() {
            Ok(f) => f,
            Err(_) => continue,
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name == "node_modules" {
            out.push(path); // don't recurse into it
        } else if name != ".git" {
            collect_node_modules(&path, out);
        }
    }
}

/// Find every cargo `target` dir under `dir` whose parent holds a `Cargo.toml`
/// (so an unrelated "target" folder is ignored). Don't recurse into a found
/// target, node_modules or .git. Discovery only — sizing comes later.
fn collect_cargo_targets(dir: &Path, out: &mut Vec<PathBuf>) {
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    let has_cargo = dir.join("Cargo.toml").is_file();
    for e in rd.flatten() {
        let path = e.path();
        let ft = match e.file_type() {
            Ok(f) => f,
            Err(_) => continue,
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name == "target" && has_cargo {
            out.push(path); // regenerable build output — don't recurse
        } else if name != "target" && name != "node_modules" && name != ".git" {
            collect_cargo_targets(&path, out);
        }
    }
}

/// Size each discovered path concurrently — the `du`-style walk per item is the
/// slow part (a big ~/Development took ~10s serially), so fan it out across a
/// bounded set of threads. Mirrors the parallel `du` used by the `top` view.
pub(crate) fn sizes_parallel(paths: Vec<PathBuf>) -> Vec<Item> {
    if paths.len() < 2 {
        return paths
            .into_iter()
            .map(|p| Item {
                size: dir_size(&p),
                path: p,
            })
            .collect();
    }
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 8)
        .min(paths.len());
    let mut chunks: Vec<Vec<PathBuf>> = (0..workers).map(|_| Vec::new()).collect();
    for (i, p) in paths.into_iter().enumerate() {
        chunks[i % workers].push(p);
    }
    let handles: Vec<_> = chunks
        .into_iter()
        .map(|chunk| {
            std::thread::spawn(move || {
                chunk
                    .into_iter()
                    .map(|p| Item {
                        size: dir_size(&p),
                        path: p,
                    })
                    .collect::<Vec<Item>>()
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

/// The sub-items for a kind, largest first (capped so the page stays reasonable).
pub fn items(kind: Kind) -> Vec<Item> {
    let mut paths = Vec::new();
    match kind {
        Kind::NodeModules => {
            if let Some(dev) = development_dir() {
                collect_node_modules(&dev, &mut paths);
            }
        }
        Kind::CargoTarget => {
            if let Some(dev) = development_dir() {
                collect_cargo_targets(&dev, &mut paths);
            }
        }
        Kind::LibraryCaches | Kind::UserCache => {
            if let Some(dir) = container_for(kind) {
                list_subdirs(&dir, &mut paths);
            }
        }
    }
    let mut out = sizes_parallel(paths);
    out.sort_by_key(|i| std::cmp::Reverse(i.size));
    out.truncate(100);
    out
}

/// Structural check that a posted path is a legitimate sub-item of the kind —
/// scope + shape + existence — so the client can't ask us to trash anything else.
pub fn is_deletable(kind: Kind, path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    match kind {
        Kind::NodeModules => {
            path.file_name()
                .map(|n| n == "node_modules")
                .unwrap_or(false)
                && development_dir()
                    .map(|d| path.starts_with(d))
                    .unwrap_or(false)
        }
        Kind::CargoTarget => {
            // name is `target`, under ~/Development, and its parent holds a
            // Cargo.toml — so only a genuine cargo build dir can pass.
            path.file_name().map(|n| n == "target").unwrap_or(false)
                && development_dir()
                    .map(|d| path.starts_with(d))
                    .unwrap_or(false)
                && path
                    .parent()
                    .map(|p| p.join("Cargo.toml").is_file())
                    .unwrap_or(false)
        }
        Kind::LibraryCaches | Kind::UserCache => container_for(kind)
            .map(|c| path.parent() == Some(c.as_path()))
            .unwrap_or(false),
    }
}

/// Handle a POST from the drill-down picker: parse `kind` + the checked `del`
/// paths, move each valid one to the Trash, and return the redirect location.
/// Paths are validated with `is_deletable`, so a crafted path is ignored.
pub fn handle_post(body: &str) -> String {
    let field = |key: &str| -> Option<String> {
        body.split('&').find_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k == key).then(|| percent_decode(v))
        })
    };
    let kind = match field("kind").as_deref().and_then(Kind::parse) {
        Some(k) => k,
        None => return "/".to_string(),
    };
    let mode = parse_mode(body);
    for p in body.split('&').filter_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == "del").then(|| percent_decode(v))
    }) {
        let pb = PathBuf::from(&p);
        // The structural scope check is the safety gate for BOTH modes: it can only
        // ever pass a regenerable sub-item (a node_modules under ~/Development, or a
        // direct child of a cache dir), so even direct removal can't hit an
        // arbitrary path.
        if is_deletable(kind, &pb) {
            let _ = match mode {
                Mode::Trash => trash::to_trash_logged(&pb),
                Mode::DeleteNow => trash::delete_now_logged(&pb),
            };
        }
    }
    format!("/breakdown?kind={}", kind.as_str())
}

fn intro(kind: Kind) -> &'static str {
    match kind {
        Kind::NodeModules => t(
            "Each project's node_modules. Safe to delete per-project — reinstall anytime with your package manager.",
            "プロジェクトごとの node_modules。個別に削除して安全（パッケージマネージャでいつでも再インストール可）。",
        ),
        Kind::LibraryCaches => t(
            "Each app's cache folder. Quit the app first; caches are regenerated on demand.",
            "アプリごとのキャッシュ。該当アプリを終了してから。キャッシュは必要時に再生成されます。",
        ),
        Kind::UserCache => t(
            "Each dev-tool's cache under ~/.cache (uv, huggingface, …). Re-downloaded on demand.",
            "~/.cache 配下の開発ツールのキャッシュ（uv, huggingface 等）。必要時に再取得されます。",
        ),
        Kind::CargoTarget => t(
            "Each Rust project's target/ build output. Safe to delete per-project — rebuilt by 'cargo build' anytime.",
            "Rust プロジェクトごとの target/（ビルド出力）。個別に削除して安全（'cargo build' でいつでも再生成）。",
        ),
    }
}

/// The page heading for a kind.
fn heading(kind: Kind) -> &'static str {
    match kind {
        Kind::NodeModules => t(
            "<h2 style='font-size:18px;margin:2px 0 4px'>📦 node_modules — pick what to delete</h2>",
            "<h2 style='font-size:18px;margin:2px 0 4px'>📦 node_modules — 削除するものを選ぶ</h2>",
        ),
        Kind::LibraryCaches => t(
            "<h2 style='font-size:18px;margin:2px 0 4px'>🗂 ~/Library/Caches — pick what to delete</h2>",
            "<h2 style='font-size:18px;margin:2px 0 4px'>🗂 ~/Library/Caches — 削除するものを選ぶ</h2>",
        ),
        Kind::UserCache => t(
            "<h2 style='font-size:18px;margin:2px 0 4px'>🗂 ~/.cache — pick what to delete</h2>",
            "<h2 style='font-size:18px;margin:2px 0 4px'>🗂 ~/.cache — 削除するものを選ぶ</h2>",
        ),
        Kind::CargoTarget => t(
            "<h2 style='font-size:18px;margin:2px 0 4px'>🦀 cargo target/ — pick what to delete</h2>",
            "<h2 style='font-size:18px;margin:2px 0 4px'>🦀 cargo target/ — 削除するものを選ぶ</h2>",
        ),
    }
}

/// Heading + intro + "back to Scan" link — shared by the loading and ready pages.
fn header(kind: Kind) -> String {
    let back = t("← Back to Scan", "← スキャンに戻る");
    format!(
        "{}<div style='color:#57606a;font-size:13px;margin-bottom:6px'>{}</div>\
         <div style='margin-bottom:14px'><a href='/' class='dsbusy'>{back}</a></div>",
        heading(kind),
        intro(kind),
    )
}

/// The drill-down "computing…" page: sizing each sub-item (`du` per item) is slow,
/// so this is shown instantly while the work runs on a background thread; the shell
/// auto-refreshes and swaps in [`ready_page`] once the sizes land.
pub fn loading_page(kind: Kind) -> String {
    let msg = t("Measuring each item's size…", "各項目のサイズを計測中…");
    format!(
        "{}<div style='display:flex;align-items:center;gap:12px;padding:16px 18px;\
         background:#ddf4ff;border:1px solid #b6e3ff;border-radius:8px;font-size:14px'>\
         <span class='dssp' style='width:20px;height:20px;border-width:3px;display:inline-block'></span>\
         <span>🔍 {msg}</span></div>",
        header(kind),
    )
}

/// The drill-down picker, rendered from already-computed items (no filesystem work).
pub fn ready_page(kind: Kind, items: &[Item]) -> String {
    let mut out = header(kind);
    if items.is_empty() {
        out.push_str(&format!(
            "<p style='color:#57606a'>{}</p>",
            t("Nothing to show.", "表示する項目はありません。")
        ));
        return out;
    }
    let trash_confirm = t(
        "Move the selected items to the Trash? (recoverable)",
        "選択した項目をゴミ箱へ移動しますか？（復元可能）",
    );
    let direct_confirm = t(
        "Permanently delete the selected items? They will NOT go to the Trash and cannot be recovered — but these are regenerable (caches / node_modules / build output) and come back on reinstall, rebuild, or on demand. This frees space immediately.",
        "選択した項目を完全に削除しますか？ ゴミ箱には入らず復元できません — ただし再生成可能（キャッシュ / node_modules / ビルド出力）で、再インストールや再ビルド、必要時に戻ります。空き容量はすぐに回復します。",
    );
    let trash_button = t("🗑 Move selected to Trash", "🗑 選択項目をゴミ箱へ");
    let direct_button = t(
        "⚡ Delete now (frees space immediately)",
        "⚡ 今すぐ削除（空き容量を即回復）",
    );
    let note = t(
        "🗑 Trash = recoverable from the Trash. ⚡ Delete now = frees space immediately and is NOT recoverable from the Trash (but these items are regenerable / reinstallable). Use ⚡ only when the disk is too full for the Trash to help.",
        "🗑 ゴミ箱＝ゴミ箱から復元できます。⚡ 今すぐ削除＝空き容量をすぐ回復しますが、ゴミ箱からは復元できません（ただし再生成・再インストール可能な項目です）。⚡ は、ゴミ箱では空きが戻らないほどディスクが逼迫しているときだけ使ってください。",
    );
    out.push_str(&format!(
        "<form method='post' action='/breakdown'>\
         <input type='hidden' name='kind' value='{}'>",
        kind.as_str()
    ));
    for it in items {
        out.push_str(&format!(
            "<label style='display:flex;justify-content:space-between;gap:12px;align-items:center;\
             padding:8px 10px;border:1px solid #d0d7de;border-radius:8px;margin:6px 0;background:#fff'>\
             <span><input type='checkbox' name='del' value='{}' style='margin-right:8px'>{}</span>\
             <span style='color:#57606a;white-space:nowrap'>{}</span></label>",
            esc(&it.path.to_string_lossy()),
            esc(&tildify(&it.path)),
            human(it.size),
        ));
    }
    out.push_str(&format!(
        "<div style='display:flex;flex-wrap:wrap;gap:10px;margin-top:10px'>\
         <button type='submit' name='mode' value='trash' onclick=\"return confirm('{trash_confirm}')\" \
          style='background:#cf222e;color:#fff;border:0;border-radius:8px;padding:9px 18px;font-size:14px;cursor:pointer'>{trash_button}</button>\
         <button type='submit' name='mode' value='direct' onclick=\"return confirm('{direct_confirm}')\" \
          style='background:#9a6700;color:#fff;border:0;border-radius:8px;padding:9px 18px;font-size:14px;cursor:pointer'>{direct_button}</button>\
         </div>\
         <div style='color:#57606a;font-size:12px;margin-top:8px;line-height:1.5'>{note}</div></form>"
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mode_defaults_to_trash_and_only_direct_opts_in() {
        // No mode field, or the explicit trash button → the safe default.
        assert_eq!(parse_mode("kind=node_modules&del=~%2Fx"), Mode::Trash);
        assert_eq!(
            parse_mode("kind=node_modules&mode=trash&del=~%2Fx"),
            Mode::Trash
        );
        // Only an explicit mode=direct selects permanent immediate deletion.
        assert_eq!(
            parse_mode("kind=node_modules&mode=direct&del=~%2Fx"),
            Mode::DeleteNow
        );
        // A lookalike value must NOT be read as direct.
        assert_eq!(parse_mode("kind=node_modules&mode=directish"), Mode::Trash);
    }

    #[test]
    fn collect_cargo_targets_matches_only_targets_beside_a_cargo_toml() {
        use std::fs;
        let base = std::env::temp_dir().join(format!("ds_cargo_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        // A genuine cargo project: Cargo.toml + target/ → must be found.
        let proj = base.join("proj");
        fs::create_dir_all(proj.join("target/debug")).unwrap();
        fs::write(proj.join("Cargo.toml"), "[package]").unwrap();
        fs::write(proj.join("target/debug/bin"), b"x").unwrap();
        // A decoy "target" dir with no Cargo.toml beside it → must be ignored.
        fs::create_dir_all(base.join("decoy/target")).unwrap();
        // A target nested inside node_modules → pruned, never descended into.
        fs::create_dir_all(base.join("nm/node_modules/target")).unwrap();

        let mut out = Vec::new();
        collect_cargo_targets(&base, &mut out);

        assert_eq!(out.len(), 1, "only the genuine cargo target is collected");
        assert_eq!(out[0], proj.join("target"));

        let _ = fs::remove_dir_all(&base);
    }
}
