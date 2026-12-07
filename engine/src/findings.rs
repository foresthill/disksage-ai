//! Rendering of the findings list for the served Scan page, including the
//! delete-to-Trash form (a checkbox only for the whitelisted, path-is-the-target
//! patterns).

use std::collections::HashMap;

use crate::ai::Judgment;
use crate::lang::t;
use crate::scan::Finding;
use crate::trash;
use crate::util::esc;

/// Lay the finding cards out in a single column (one card per row). The Scan page
/// puts this list in the left column of a two-column workspace (findings | AI
/// assistant — see `page::SCAN_GRID_STYLE`), so the cards themselves stack. A
/// long path can't blow the width out thanks to `overflow-wrap:anywhere`.
const CARDS_STYLE: &str = "<style>\
.ds-cards{display:grid;grid-template-columns:1fr;gap:10px;align-items:start}\
.ds-cards>div{overflow-wrap:anywhere}</style>";

fn sev_rank(s: &str) -> u8 {
    match s {
        "high" => 0,
        "medium" => 1,
        "low" => 2,
        "info" => 3,
        "safe" => 4,
        _ => 5,
    }
}

fn sev_color(s: &str) -> &'static str {
    match s {
        "high" => "#d1242f",
        "medium" => "#bf8700",
        "low" => "#0969da",
        "safe" => "#1a7f37",
        _ => "#6e7781",
    }
}

/// Colour for an AI recommendation.
fn rec_color(r: &str) -> &'static str {
    match r {
        "safe_to_delete" => "#1a7f37",
        "archive_then_delete" => "#bf8700",
        "review_first" => "#0969da",
        "keep" => "#6e7781",
        _ => "#6e7781",
    }
}

/// The finding's path as a row that reveals it in the file manager on click.
/// The click is handled by a delegated listener in the page shell (it reads
/// `data-path` and POSTs to `/reveal`), so no path is interpolated into JS here.
fn path_cell(path: &str) -> String {
    let title = t("Reveal in Finder", "Finder で開く");
    format!(
        "<div style='margin-top:4px'><a href='#' class='dsrev' data-path='{p}' title='{title}' \
         style='color:#57606a;font-size:12px;text-decoration:none;cursor:pointer;\
         border-bottom:1px dotted #afb8c1'>📂 {p}</a></div>",
        p = esc(path),
    )
}

/// The pattern's deletion recipe (Layer-1 collective knowledge), if it has one:
/// why it's safe, a tool-native reclaim command (shown, never run), a caveat, and
/// a cited source. Collapsed by default so the dense 2-column grid stays readable.
/// Looked up by pattern id so the recipe lives once in the pattern, not per finding.
fn recipe_html(id: &str) -> String {
    let r = match crate::patterns::recipe_for(id) {
        Some(r) => r,
        None => return String::new(),
    };
    let mut parts = String::new();
    if !r.why_safe.is_empty() {
        parts.push_str(&format!(
            "<div>{} {}</div>",
            t("✅ Why it's safe:", "✅ 安全な理由:"),
            esc(&r.why_safe)
        ));
    }
    if let Some(cmd) = &r.reclaim {
        parts.push_str(&format!(
            "<div style='margin-top:3px'>{} <code style='background:#f6f8fa;border:1px solid \
             #d0d7de;border-radius:4px;padding:1px 5px'>{}</code></div>",
            t("↩︎ Reclaim with:", "↩︎ 回収コマンド:"),
            esc(cmd)
        ));
    }
    if let Some(cv) = &r.caveat {
        parts.push_str(&format!(
            "<div style='margin-top:3px'>{} {}</div>",
            t("⚠️ Note:", "⚠️ 注意:"),
            esc(cv)
        ));
    }
    if let Some(src) = &r.source {
        // External URL shown as text, not an <a>: in the Tauri webview a plain
        // anchor would navigate the UI away. The user can read/copy the source.
        parts.push_str(&format!(
            "<div style='margin-top:3px;color:#8c959f;overflow-wrap:anywhere'>{} {}</div>",
            t("📄 Source:", "📄 出典:"),
            esc(src)
        ));
    }
    if parts.is_empty() {
        return String::new();
    }
    format!(
        "<details style='margin-top:6px;font-size:12px;color:#57606a'>\
         <summary style='cursor:pointer;color:#0969da'>{}</summary>\
         <div style='margin-top:5px;line-height:1.5;padding-left:2px'>{parts}</div></details>",
        t("📘 Deletion guide", "📘 削除ガイド"),
    )
}

/// The pattern's "why keep this" guide (Layer-1 knowledge) for `info`/keep
/// findings — the don't-touch counterpart of `recipe_html`. It explains what the
/// item is and what breaks if you delete it, with a cited source, so the card
/// carries the *reason* to leave it alone, not just a one-line action. Rendered
/// under its own "📘 Why keep this" header (never "Deletion guide"), so an
/// info/keep item is never mistaken for something safe to delete. A pattern has
/// at most one of recipe / keep_guide, so only one of these ever renders.
fn keep_guide_html(id: &str) -> String {
    let g = match crate::patterns::keep_guide_for(id) {
        Some(g) => g,
        None => return String::new(),
    };
    let mut parts = String::new();
    if !g.why_keep.is_empty() {
        parts.push_str(&format!(
            "<div>{} {}</div>",
            t("🛡 Keep it because:", "🛡 残す理由:"),
            esc(&g.why_keep)
        ));
    }
    if let Some(risk) = &g.risk {
        parts.push_str(&format!(
            "<div style='margin-top:3px'>{} {}</div>",
            t("⚠️ If you delete it:", "⚠️ 削除すると:"),
            esc(risk)
        ));
    }
    if let Some(src) = &g.source {
        // External URL shown as text, not an <a>: in the Tauri webview a plain
        // anchor would navigate the UI away. The user can read/copy the source.
        parts.push_str(&format!(
            "<div style='margin-top:3px;color:#8c959f;overflow-wrap:anywhere'>{} {}</div>",
            t("📄 Source:", "📄 出典:"),
            esc(src)
        ));
    }
    if parts.is_empty() {
        return String::new();
    }
    format!(
        "<details style='margin-top:6px;font-size:12px;color:#57606a'>\
         <summary style='cursor:pointer;color:#0969da'>{}</summary>\
         <div style='margin-top:5px;line-height:1.5;padding-left:2px'>{parts}</div></details>",
        t("📘 Why keep this", "📘 なぜ残すべきか"),
    )
}

/// The AI badge for one finding, if a judgment exists for it.
fn ai_badge(judgment: Option<&Judgment>) -> String {
    match judgment {
        None => String::new(),
        Some(j) => {
            let c = rec_color(&j.recommendation);
            format!(
                "<div style='margin-top:6px;font-size:13px'>\
                 <span style='background:{c};color:#fff;font-size:11px;padding:2px 8px;\
                 border-radius:10px'>🧠 {} · {}</span> {}</div>",
                esc(&j.recommendation),
                esc(&j.confidence),
                esc(&j.reasoning),
            )
        }
    }
}

/// Render the findings list. When `ai` is given, each finding shows its AI
/// judgment (matched by its original index).
pub fn findings_html(findings: &[Finding], ai: Option<&[Judgment]>) -> String {
    if findings.is_empty() {
        // "Nothing over the threshold" is only reassuring when the disk is
        // actually healthy. On a nearly-full disk the quick scan can still find
        // nothing — because it only looks inside the user profile, and the big
        // files live outside it (Program Files, games, pagefile, WSL/Docker disks,
        // app data folders we don't pattern). Showing a green "✅ All clear" there
        // is misleading, so switch to a warning that routes to a deeper scan.
        if let Some(pct) = crate::df::home_disk_fill_percent().filter(|p| *p >= 85) {
            let ja = crate::lang::is_ja();
            // Windows: the whole-drive ($MFT) scan reaches outside the profile.
            let deep = if crate::drivescan::supported() {
                if ja {
                    "下の「フルドライブスキャン」（管理者として実行）"
                } else {
                    "the whole-drive scan below (run as administrator)"
                }
            } else if ja {
                "下の「じっくりスキャン」"
            } else {
                "the deep scan below"
            };
            let msg = if ja {
                format!(
                    "⚠️ クイックスキャンではしきい値を超える項目は見つかりませんでしたが、\
                     このディスクは {pct}% 使用中です。大きいファイルはユーザーフォルダの外\
                     （Program Files・ゲーム・pagefile・VM/Docker のディスク等）にある可能性が\
                     高いです。{deep}で探してください。"
                )
            } else {
                format!(
                    "⚠️ The quick scan found nothing over the threshold, but this disk is \
                     {pct}% full. The big files are likely outside your user folder \
                     (Program Files, games, pagefile, VM/Docker disks). Run {deep} to find them."
                )
            };
            return format!("<p style='color:#9a6700'>{}</p>", esc(&msg));
        }
        // Disk is healthy → the reassuring message is correct.
        let base = t(
            "<p style='color:#57606a'>✅ All clear — nothing is over the size threshold.",
            "<p style='color:#57606a'>✅ 問題なし — サイズがしきい値を超える項目はありませんでした。",
        );
        let hint = if crate::drivescan::supported() {
            t(
                " If the disk is still full, try the whole-drive scan below.</p>",
                " ディスクがまだ一杯なら、下の「フルドライブスキャン」を試してください。</p>",
            )
        } else {
            "</p>"
        };
        return format!("{base}{hint}");
    }
    let ai_by_index: HashMap<usize, &Judgment> =
        ai.into_iter().flatten().map(|j| (j.index, j)).collect();
    // Keep original indices so AI judgments line up after sorting.
    let mut ordered: Vec<(usize, &Finding)> = findings.iter().enumerate().collect();
    ordered.sort_by(|a, b| {
        sev_rank(a.1.severity)
            .cmp(&sev_rank(b.1.severity))
            .then(b.1.size.cmp(&a.1.size))
    });
    // Load the user's notes + standing keep decisions once (not once per card).
    let notes = crate::notes::all();
    let keeps = crate::keep::all();
    let mut out = String::new();
    let mut any_deletable = false;
    for (idx, f) in ordered {
        let c = sev_color(f.severity);
        // A labelled checkbox only for patterns whose path IS the thing to delete.
        let checkbox = if trash::is_deletable(f.id) {
            any_deletable = true;
            format!(
                "<label style='display:flex;align-items:center;gap:8px;font-size:13px;\
                 color:#1f2328;cursor:pointer;background:#fff8c5;border:1px solid #eac54f;\
                 border-radius:6px;padding:7px 10px;margin-bottom:10px;font-weight:600'>\
                 <input type='checkbox' name='del' value='{}' style='width:16px;height:16px;\
                 flex:none'>{}</label>",
                esc(&f.path),
                t(
                    "☑️ Select this item to delete",
                    "☑️ この項目を削除対象にする"
                ),
            )
        } else {
            String::new()
        };
        // Aggregate findings (node_modules total, Caches total) aren't safe to
        // delete whole, but can be drilled into to pick sub-items.
        let drill = match crate::breakdown::Kind::for_finding(f.id) {
            Some(k) => format!(
                "<div style='margin-top:6px'><a href='/breakdown?kind={}' class='{}' \
                 style='font-size:13px'>{}</a></div>",
                k.as_str(),
                crate::page::BUSY_LINK_CLASS,
                t("🔍 Pick items to delete →", "🔍 内訳を見て選ぶ →"),
            ),
            None => String::new(),
        };
        // Folder findings (e.g. Downloads) that hold genuine user data: open a
        // deterministic triage that pulls your notes onto each item and hints
        // keep/archive vs duplicate/re-downloadable (never a whole-folder delete).
        let triage = match crate::triage::Target::for_finding(f.id) {
            Some(x) => format!(
                "<div style='margin-top:6px'><a href='/triage?target={}' class='{}' \
                 style='font-size:13px'>{}</a></div>",
                crate::util::percent_encode(&x.param()),
                crate::page::BUSY_LINK_CLASS,
                t("🔎 Triage contents →", "🔎 中身を精査する →"),
            ),
            None => String::new(),
        };
        out.push_str(&format!(
            "<div style='border-left:4px solid {c};background:#fff;border:1px solid #d0d7de;\
             border-radius:8px;padding:12px 14px;margin:0'>\
             <div>{checkbox}<span style='background:{c};color:#fff;font-size:11px;padding:2px 8px;\
             border-radius:10px'>{}</span>{}</div>\
             <div style='margin-top:6px'>{}</div>\
             {}\
             <div style='font-size:13px;margin-top:4px'>💡 {}</div>{}{}{}{}{}{}{}</div>",
            esc(&f.severity.to_uppercase()),
            crate::provenance::detection_badge(f.id),
            esc(&f.description),
            path_cell(&f.path),
            esc(&f.action),
            recipe_html(f.id),
            keep_guide_html(f.id),
            drill,
            triage,
            ai_badge(ai_by_index.get(&idx).copied()),
            crate::keep::card_html(&keeps, f.id),
            crate::notes::card_html(&notes, &f.path),
        ));
    }
    if any_deletable {
        let confirm = t(
            "Move the selected items to the Trash? (recoverable)",
            "選択した項目をゴミ箱へ移動しますか？（復元可能）",
        );
        let button = t("🗑 Move selected to Trash", "🗑 選択項目をゴミ箱へ");
        let note = t(
            "Tick the yellow \"select to delete\" box on an item above to enable this button. Checked items go to the Trash (recoverable) — never deleted outright.",
            "上の黄色い「削除対象にする」欄にチェックを入れると、このボタンが押せます。選んだ項目はゴミ箱へ（復元可）— 完全削除はしません。",
        );
        // The button stays disabled (greyed, no confirm) until at least one item
        // is ticked, and shows the live count — so it never looks "armed" with
        // nothing selected, and an empty click can't happen.
        let script = "(function(){var f=document.currentScript.closest('form');\
             var b=f.querySelector('.dsdelbtn');var n=b.querySelector('.dsdeln');\
             function u(){var c=f.querySelectorAll(\"input[name='del']:checked\").length;\
             n.textContent=c;b.disabled=c===0;b.style.opacity=c===0?'.5':'1';\
             b.style.cursor=c===0?'not-allowed':'pointer';}\
             f.addEventListener('change',u);u();})();";
        format!(
            "{CARDS_STYLE}\
             <form method='post' action='/delete' onsubmit='return confirm(\"{confirm}\")'>\
             <div class='ds-cards'>{out}</div>\
             <button type='submit' class='dsdelbtn' disabled style='margin-top:12px;\
             background:#cf222e;color:#fff;border:0;border-radius:8px;padding:9px 18px;font-size:14px;\
             cursor:not-allowed;opacity:.5'>{button} (<span class='dsdeln'>0</span>)</button>\
             <div style='color:#57606a;font-size:12px;margin-top:6px'>{note}</div>\
             <script>{script}</script></form>"
        )
    } else {
        format!("{CARDS_STYLE}<div class='ds-cards'>{out}</div>")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_guide_renders_for_a_dont_touch_pattern() {
        // claude_vm is an info/keep pattern: it must render the "why keep this"
        // guide (with its cited source) and NEVER the "deletion guide" header,
        // so a don't-touch item is never shown as safe to delete.
        let html = keep_guide_html("claude_vm");
        assert!(html.contains("Why keep this"), "keep-guide header missing");
        assert!(html.contains("65577"), "cited source missing");
        assert!(html.contains("If you delete it"), "risk line missing");
        assert!(
            !html.contains("Deletion guide"),
            "a keep item must not render the deletion-guide header"
        );
    }

    #[test]
    fn delete_recipe_patterns_have_no_keep_guide() {
        // npm_cache is a safe-to-delete recipe pattern, so no keep guide renders.
        assert!(keep_guide_html("npm_cache").is_empty());
    }
}
