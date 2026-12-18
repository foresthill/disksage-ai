//! Cleanup plan — the actionable summary of the current findings once the AI has
//! judged them. Slice 3 of the agentic-cleanup vision: it groups findings by the
//! AI's recommendation and lets you batch-approve the safe ones in ONE reviewed
//! step (checkboxes + confirm), then execute through the same `/delete` gate
//! (which validates against the current deletable findings and logs every removal).
//!
//! Charter-faithful (docs/PRINCIPLES.md §1): this is NOT a "clean everything"
//! button. The safe group is an **unchecked** checklist you review and submit —
//! nothing is pre-selected or auto-deleted, so every removal is still "a checkbox +
//! your click". Only `safe_to_delete` findings that are ALSO one-click-deletable
//! get a batch checkbox; aggregates (node_modules / caches) link to their
//! drill-down instead (their path is a container, not the thing to delete);
//! `archive_then_delete` / `review_first` / `keep` are listed, never acted on.

use crate::ai::Judgment;
use crate::breakdown::Kind;
use crate::lang::t;
use crate::scan::Finding;
use crate::trash;
use crate::util::{esc, human};

/// Human label for a recommendation (the plan's section headings).
fn rec_label(rec: &str) -> &'static str {
    match rec {
        "safe_to_delete" => t("Safe to delete", "削除して安全"),
        "archive_then_delete" => t("Archive first, then delete", "退避してから削除"),
        "review_first" => t("Review first", "まず確認"),
        "keep" => t("Keep", "残す"),
        _ => t("Unclassified", "未分類"),
    }
}

/// Colour for a recommendation (matches the per-finding 🧠 badge palette).
fn rec_color(rec: &str) -> &'static str {
    match rec {
        "safe_to_delete" => "#1a7f37",
        "archive_then_delete" => "#bf8700",
        "review_first" => "#0969da",
        _ => "#6e7781",
    }
}

/// A finding paired with the AI's reasoning, for one plan row.
struct Judged<'a> {
    f: &'a Finding,
    reasoning: &'a str,
}

/// The cleanup-plan section. Empty string when there are no judgments to show
/// (so the caller can unconditionally append it only when the AI has run).
pub fn plan_html(found: &[Finding], judgments: &[Judgment]) -> String {
    // Pair each judgment with its finding (guard an out-of-range index), then
    // bucket by recommendation. safe_to_delete splits into one-click-deletable
    // (gets a batch checkbox) vs aggregate/other (links to its drill-down).
    let (mut safe_del, mut safe_agg) = (Vec::new(), Vec::new());
    let (mut archive, mut review, mut keep) = (Vec::new(), Vec::new(), Vec::new());
    for j in judgments {
        let f = match found.get(j.index) {
            Some(f) => f,
            None => continue,
        };
        let jd = Judged {
            f,
            reasoning: &j.reasoning,
        };
        match j.recommendation.as_str() {
            "safe_to_delete" if trash::is_deletable(f.id) => safe_del.push(jd),
            "safe_to_delete" => safe_agg.push(jd),
            "archive_then_delete" => archive.push(jd),
            "keep" => keep.push(jd),
            // review_first and any unknown value are treated conservatively.
            _ => review.push(jd),
        }
    }
    if safe_del.is_empty()
        && safe_agg.is_empty()
        && archive.is_empty()
        && review.is_empty()
        && keep.is_empty()
    {
        return String::new();
    }

    let reclaim: u64 = safe_del.iter().map(|j| j.f.size).sum();
    let heading = t(
        "<h2 style='font-size:16px;margin:26px 0 6px'>🧹 Cleanup plan</h2>",
        "<h2 style='font-size:16px;margin:26px 0 6px'>🧹 片付けプラン</h2>",
    );
    let intro = t(
        "DiskSage grouped the findings by the AI's recommendation. Review the safe \
         group below and move what you want to the Trash in one step — nothing is \
         pre-selected, and nothing is deleted without your click.",
        "AI の推奨で検出結果をまとめました。下の「削除して安全」を確認し、消したいものだけを\
         1ステップでゴミ箱へ。初期選択はなく、あなたのクリックなしには何も削除しません。",
    );
    let mut out = format!(
        "{heading}<div style='color:#57606a;font-size:13px;margin-bottom:12px;line-height:1.6'>{intro}</div>"
    );

    // ── Safe to delete (one-click-deletable): the batch-approve form ───────────
    if !safe_del.is_empty() {
        let hdr = format!(
            "<div style='display:flex;align-items:center;gap:8px;margin:14px 0 6px'>\
             <span style='display:inline-block;width:10px;height:10px;border-radius:50%;background:{}'></span>\
             <strong style='font-size:14px'>{} · {}</strong>\
             <span style='color:#57606a;font-size:13px'>{} {}</span></div>",
            rec_color("safe_to_delete"),
            rec_label("safe_to_delete"),
            safe_del.len(),
            t("reclaimable:", "回収可能:"),
            human(reclaim),
        );
        out.push_str(&hdr);
        let confirm = t(
            "Move the selected items to the Trash? (recoverable)",
            "選択した項目をゴミ箱へ移動しますか？（復元可能）",
        );
        let button = t("🗑 Move selected to Trash", "🗑 選択項目をゴミ箱へ");
        let note = t(
            "Checked items go to the Trash (recoverable). For immediate reclaim when the \
             disk is too full for the Trash to help, use the per-item drill-down.",
            "チェックした項目はゴミ箱へ（復元可）。ゴミ箱では空きが戻らないほど逼迫している\
             ときの即時回収は、各項目の内訳（ドリルダウン）から行えます。",
        );
        out.push_str(&format!(
            "<form method='post' action='/delete' onsubmit=\"return confirm('{confirm}')\">"
        ));
        for j in &safe_del {
            out.push_str(&plan_checkbox_row(j));
        }
        out.push_str(&format!(
            "<button type='submit' style='margin-top:10px;background:#1a7f37;color:#fff;border:0;\
             border-radius:8px;padding:9px 18px;font-size:14px;cursor:pointer'>{button}</button>\
             <div style='color:#57606a;font-size:12px;margin-top:6px;line-height:1.5'>{note}</div></form>"
        ));
    }

    // ── Safe to delete but aggregate: send to the drill-down to pick items ─────
    if !safe_agg.is_empty() {
        out.push_str(&group_header("safe_to_delete", safe_agg.len(), true));
        for j in &safe_agg {
            let link = Kind::for_finding(j.f.id).map(|k| {
                format!(
                    " — <a href='/breakdown?kind={}' style='color:#0969da'>{}</a>",
                    k.as_str(),
                    t("open drill-down", "内訳を開く")
                )
            });
            out.push_str(&plan_info_row(j, link.as_deref()));
        }
    }

    // ── Archive first (needs an external copy before removal — not a batch delete)
    if !archive.is_empty() {
        out.push_str(&group_header("archive_then_delete", archive.len(), false));
        let hint = t(
            "Copy these to an external drive / NAS first — they can't be regenerated.",
            "これらは先に外付け / NAS へコピーを（再生成できません）。",
        );
        out.push_str(&format!(
            "<div style='color:#57606a;font-size:12px;margin:-2px 0 6px'>{hint}</div>"
        ));
        for j in &archive {
            out.push_str(&plan_info_row(j, None));
        }
    }

    // ── Review first / Keep: shown for context, never acted on here ────────────
    if !review.is_empty() {
        out.push_str(&group_header("review_first", review.len(), false));
        for j in &review {
            out.push_str(&plan_info_row(j, None));
        }
    }
    if !keep.is_empty() {
        out.push_str(&group_header("keep", keep.len(), false));
        for j in &keep {
            out.push_str(&plan_info_row(j, None));
        }
    }

    out
}

/// A coloured group header "● Label · N".
fn group_header(rec: &str, n: usize, aggregate: bool) -> String {
    let suffix = if aggregate {
        t(" (aggregate)", "（集計）")
    } else {
        ""
    };
    format!(
        "<div style='display:flex;align-items:center;gap:8px;margin:16px 0 6px'>\
         <span style='display:inline-block;width:10px;height:10px;border-radius:50%;background:{}'></span>\
         <strong style='font-size:14px'>{}{} · {}</strong></div>",
        rec_color(rec),
        rec_label(rec),
        suffix,
        n,
    )
}

/// One selectable row in the safe-delete form: checkbox + path + size + reasoning.
/// Unchecked by default (the user actively selects). The value is the finding's
/// stored path, so it matches the `/delete` handler's deletable-findings gate.
fn plan_checkbox_row(j: &Judged) -> String {
    format!(
        "<label style='display:flex;gap:10px;align-items:flex-start;padding:8px 10px;\
         border:1px solid #d0d7de;border-radius:8px;margin:6px 0;background:#fff'>\
         <input type='checkbox' name='del' value='{val}' style='margin-top:3px'>\
         <span style='flex:1'><span style='font-family:ui-monospace,monospace;font-size:13px'>{path}</span>\
         {reason}</span>\
         <span style='color:#57606a;white-space:nowrap;font-size:13px'>{size}</span></label>",
        val = esc(&j.f.path),
        path = esc(&j.f.path),
        reason = reasoning_line(j.reasoning),
        size = human(j.f.size),
    )
}

/// A non-actionable info row (aggregate / archive / review / keep): path + size +
/// reasoning, with an optional trailing link (e.g. to a drill-down).
fn plan_info_row(j: &Judged, link: Option<&str>) -> String {
    format!(
        "<div style='display:flex;gap:10px;align-items:flex-start;padding:8px 10px;\
         border:1px solid #eaeef2;border-radius:8px;margin:6px 0'>\
         <span style='flex:1'><span style='font-family:ui-monospace,monospace;font-size:13px'>{path}</span>{link}\
         {reason}</span>\
         <span style='color:#57606a;white-space:nowrap;font-size:13px'>{size}</span></div>",
        path = esc(&j.f.path),
        link = link.unwrap_or(""),
        reason = reasoning_line(j.reasoning),
        size = human(j.f.size),
    )
}

/// The AI's reasoning as a muted second line (empty when the model gave none).
fn reasoning_line(reasoning: &str) -> String {
    if reasoning.trim().is_empty() {
        return String::new();
    }
    format!(
        "<div style='color:#57606a;font-size:12px;margin-top:3px;line-height:1.5'>🧠 {}</div>",
        esc(reasoning)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Judgment;
    use crate::scan::Finding;

    fn finding(id: &'static str, path: &str, size: u64) -> Finding {
        Finding {
            id,
            path: path.to_string(),
            size,
            severity: "safe",
            description: String::new(),
            action: String::new(),
        }
    }
    fn judgment(index: usize, rec: &str) -> Judgment {
        Judgment {
            index,
            recommendation: rec.to_string(),
            confidence: "high".to_string(),
            reasoning: "because".to_string(),
        }
    }

    #[test]
    fn empty_when_no_judgments() {
        assert!(plan_html(&[], &[]).is_empty());
    }

    #[test]
    fn deletable_safe_item_gets_a_batch_checkbox_posting_to_delete() {
        // ollama_models is in the DELETABLE whitelist → batch checkbox.
        let found = vec![finding("ollama_models", "~/.ollama/models", 20 << 30)];
        let js = vec![judgment(0, "safe_to_delete")];
        let html = plan_html(&found, &js);
        assert!(
            html.contains("action='/delete'"),
            "posts to the delete gate"
        );
        assert!(
            html.contains("name='del' value='~/.ollama/models'"),
            "offers the finding path as a checkbox"
        );
        assert!(
            html.contains("type='checkbox'") && !html.contains("checked"),
            "unchecked by default — no clean-all"
        );
    }

    #[test]
    fn aggregate_safe_item_links_to_drilldown_not_a_checkbox() {
        // node_modules_aggregate is safe_to_delete but NOT one-click-deletable
        // (its path is a container) → it must link to the drill-down, not a checkbox.
        let found = vec![finding("node_modules_aggregate", "~/Development", 30 << 30)];
        let js = vec![judgment(0, "safe_to_delete")];
        let html = plan_html(&found, &js);
        assert!(
            html.contains("/breakdown?kind=node_modules"),
            "aggregate links to its drill-down"
        );
        assert!(
            !html.contains("name='del' value='~/Development'"),
            "the aggregate container is never a one-click delete target"
        );
    }

    #[test]
    fn keep_and_review_are_listed_but_never_get_a_delete_control() {
        let found = vec![
            finding(
                "photos_library",
                "~/Pictures/Photos Library.photoslibrary",
                50 << 30,
            ),
            finding("iphone_backup", "~/Library/.../Backup", 39 << 30),
        ];
        let js = vec![judgment(0, "keep"), judgment(1, "review_first")];
        let html = plan_html(&found, &js);
        assert!(!html.is_empty());
        // No form / checkbox at all when nothing is safe-deletable.
        assert!(!html.contains("action='/delete'"));
        assert!(!html.contains("type='checkbox'"));
    }
}
