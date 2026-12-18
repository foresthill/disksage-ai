//! Deletion log — an append-only record of everything DiskSage removes.
//!
//! Every deletion the served UI performs goes through `trash::to_trash_logged`,
//! which calls `record` here. One line per item is appended to
//! `$DISKSAGE_HOME/action-log.tsv`:
//!
//!   `<timestamp> \t <method> \t <result> \t <size_bytes> \t <path> \t <detail>`
//!
//! `path` and `detail` are percent-encoded so a path with a tab/newline can't
//! blur the columns (reversed on read). The file is LOCAL-only — it records real
//! paths, so it is never shared — and append-only, so the history can't be
//! silently rewritten. This is the accountability backstop for agent-assisted
//! cleanup: whatever gets deleted, you can always see afterwards what, when, how
//! much, and how (Trash = recoverable, direct = not).
//!
//! The format/parse helpers are pure (no env, no IO) so they unit-test without
//! touching the real log or racing other tests on `$DISKSAGE_HOME`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Local;

use crate::lang::t;
use crate::util::{esc, home_dir, human, percent_decode, percent_encode};
use crate::walk::tildify;

/// `$DISKSAGE_HOME/action-log.tsv` (default `~/.disksage/action-log.tsv`).
fn log_path() -> PathBuf {
    let home = std::env::var_os("DISKSAGE_HOME")
        .map(PathBuf::from)
        .or_else(|| home_dir().map(|h| h.join(".disksage")))
        .unwrap_or_default();
    home.join("action-log.tsv")
}

/// One recorded deletion.
pub struct Entry {
    pub ts: String,
    /// "trash" (recoverable) or "direct" (not). Kept as a string — the log is a
    /// record, and new methods shouldn't need a code change to read back.
    pub method: String,
    pub ok: bool,
    pub size: u64,
    pub path: String,
    /// Error detail for a failed deletion ("" on success).
    pub detail: String,
}

/// Format one TSV line (pure). `path`/`detail` are percent-encoded so tabs and
/// newlines in a path can't break the columns.
fn format_line(ts: &str, method: &str, ok: bool, size: u64, path: &str, detail: &str) -> String {
    format!(
        "{ts}\t{method}\t{}\t{size}\t{}\t{}\n",
        if ok { "ok" } else { "error" },
        percent_encode(path),
        percent_encode(detail),
    )
}

/// Parse one TSV line (pure). Returns `None` for a blank or malformed line so a
/// corrupted row never poisons the whole view.
fn parse_line(line: &str) -> Option<Entry> {
    let parts: Vec<&str> = line.split('\t').collect();
    if parts.len() < 5 {
        return None;
    }
    Some(Entry {
        ts: parts[0].to_string(),
        method: parts[1].to_string(),
        ok: parts[2] == "ok",
        size: parts[3].parse().unwrap_or(0),
        path: percent_decode(parts[4]),
        detail: parts.get(5).map(|s| percent_decode(s)).unwrap_or_default(),
    })
}

/// Parse a whole log body, newest first (the file is appended oldest-first).
fn entries_from(contents: &str) -> Vec<Entry> {
    let mut v: Vec<Entry> = contents.lines().filter_map(parse_line).collect();
    v.reverse();
    v
}

/// Append one deletion to the log. Best-effort: a logging failure never blocks or
/// changes the deletion itself (the caller already acted). `result` is the outcome
/// of the deletion; `size` is measured by the caller *before* removing the item.
pub fn record(path: &Path, size: u64, method: &str, result: &Result<(), String>) {
    let ts = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let (ok, detail) = match result {
        Ok(()) => (true, String::new()),
        Err(e) => (false, e.clone()),
    };
    let line = format_line(&ts, method, ok, size, &tildify(path), &detail);
    let p = log_path();
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(mut f) = OpenOptions::new().append(true).create(true).open(&p) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// The recorded deletions, newest first (empty when the log is missing).
pub fn entries() -> Vec<Entry> {
    entries_from(&fs::read_to_string(log_path()).unwrap_or_default())
}

/// A method badge for the table: Trash is recoverable, direct is not.
fn method_badge(method: &str) -> String {
    match method {
        "trash" => t(
            "<span style='color:#1a7f37'>🗑 Trash</span>",
            "<span style='color:#1a7f37'>🗑 ゴミ箱</span>",
        )
        .to_string(),
        "direct" => t(
            "<span style='color:#9a6700'>⚠️ Direct</span>",
            "<span style='color:#9a6700'>⚠️ 直接削除</span>",
        )
        .to_string(),
        other => esc(other),
    }
}

/// The Deletion-log page body (sits inside the served shell).
pub fn log_html() -> String {
    let heading = t(
        "<h2 style='font-size:18px;margin:2px 0 4px'>🧾 Deletion log</h2>",
        "<h2 style='font-size:18px;margin:2px 0 4px'>🧾 削除ログ</h2>",
    );
    let intro = t(
        "A record of everything DiskSage removed — append-only, stored locally. \
         So you can always see, after the fact, what was removed, when, how much, \
         and how. 🗑 Trash items are recoverable from the Trash; ⚠️ Direct ones are not.",
        "DiskSage が削除した項目の記録です（追記型・ローカル保存）。\
         最悪でも「いつ・何を・どれだけ・どの方法で」消したかを後から確認できます。\
         🗑 ゴミ箱の項目はゴミ箱から復元でき、⚠️ 直接削除は復元できません。",
    );
    let file_note = format!(
        "<div style='color:#57606a;font-size:12px;margin:8px 0 16px;word-break:break-all'>📄 {} <code>{}</code></div>",
        t("Stored at (local only, never shared):", "記録先（ローカルのみ・共有されません）:"),
        esc(&log_path().display().to_string()),
    );
    let entries = entries();
    if entries.is_empty() {
        let empty = t(
            "No deletions recorded yet. When you move items to the Trash from a finding, \
             the drill-down, or folder triage, they'll be logged here.",
            "まだ削除の記録はありません。検出結果・内訳・フォルダ精査からゴミ箱へ移動すると、\
             ここに記録されます。",
        );
        return format!(
            "{heading}<div style='color:#57606a;font-size:13px;margin-bottom:6px'>{intro}</div>\
             {file_note}<div style='padding:14px 16px;background:#ddf4ff;border:1px solid #b6e3ff;\
             border-radius:8px;font-size:14px'>{empty}</div>"
        );
    }
    let (c_time, c_method, c_result, c_size, c_path) = (
        t("Time", "日時"),
        t("Method", "方法"),
        t("Result", "結果"),
        t("Size", "サイズ"),
        t("Path", "パス"),
    );
    let th = "text-align:left;padding:6px 10px;border-bottom:2px solid #d0d7de;font-size:12px;color:#57606a";
    let td = "padding:6px 10px;border-bottom:1px solid #eaeef2;font-size:13px;vertical-align:top";
    let mut rows = String::new();
    // Cap the rendered rows so a long-lived log can't build a giant page; the file
    // keeps the full history regardless.
    for e in entries.iter().take(500) {
        let result = if e.ok {
            "<span style='color:#1a7f37'>✅</span>".to_string()
        } else {
            format!(
                "<span style='color:#cf222e' title='{}'>⚠️ {}</span>",
                esc(&e.detail),
                t("failed", "失敗"),
            )
        };
        rows.push_str(&format!(
            "<tr><td style='{td};white-space:nowrap'>{ts}</td>\
             <td style='{td};white-space:nowrap'>{method}</td>\
             <td style='{td}'>{result}</td>\
             <td style='{td};white-space:nowrap'>{size}</td>\
             <td style='{td};word-break:break-all'>{path}</td></tr>",
            ts = esc(&e.ts),
            method = method_badge(&e.method),
            size = human(e.size),
            path = esc(&e.path),
        ));
    }
    format!(
        "{heading}<div style='color:#57606a;font-size:13px;margin-bottom:6px'>{intro}</div>\
         {file_note}<table style='border-collapse:collapse;width:100%;table-layout:auto'>\
         <thead><tr><th style='{th}'>{c_time}</th><th style='{th}'>{c_method}</th>\
         <th style='{th}'>{c_result}</th><th style='{th}'>{c_size}</th>\
         <th style='{th}'>{c_path}</th></tr></thead><tbody>{rows}</tbody></table>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_then_parse_roundtrips_fields() {
        // A path with a space and non-ASCII survives the percent-encode roundtrip,
        // and every field comes back as written.
        let line = format_line(
            "2026-12-18 14:30:00",
            "trash",
            true,
            5368709120,
            "~/Development/my project/node_modules",
            "",
        );
        let e = parse_line(line.trim_end()).expect("parses");
        assert_eq!(e.ts, "2026-12-18 14:30:00");
        assert_eq!(e.method, "trash");
        assert!(e.ok);
        assert_eq!(e.size, 5368709120);
        assert_eq!(e.path, "~/Development/my project/node_modules");
        assert_eq!(e.detail, "");
    }

    #[test]
    fn error_detail_is_preserved_and_tabs_cannot_break_columns() {
        // A detail message containing a tab must not spill into another column.
        let line = format_line(
            "2026-12-18 14:31:00",
            "trash",
            false,
            1024,
            "~/x",
            "osascript\tboom",
        );
        assert_eq!(line.matches('\t').count(), 5, "exactly 5 field separators");
        let e = parse_line(line.trim_end()).expect("parses");
        assert!(!e.ok);
        assert_eq!(e.detail, "osascript\tboom");
    }

    #[test]
    fn entries_from_is_newest_first_and_skips_malformed() {
        let body = format!(
            "{}{}{}",
            format_line("2026-12-18 10:00:00", "trash", true, 1, "~/a", ""),
            "garbage line with no tabs\n",
            format_line("2026-12-18 11:00:00", "direct", true, 2, "~/b", ""),
        );
        let v = entries_from(&body);
        assert_eq!(v.len(), 2, "the malformed line is dropped");
        assert_eq!(v[0].path, "~/b", "newest first");
        assert_eq!(v[1].path, "~/a");
    }
}
