//! The `/ai-preview` page: a table of real → masked, showing exactly what the AI
//! would receive. Split out of `ai_preview.rs` (which holds the masking core) to
//! keep each file under the size guideline; the data this renders still comes from
//! `ai_preview::rows`, the single masking source, so "the UI shows exactly what's
//! sent" is unchanged.

use crate::ai_preview::rows;
use crate::lang::t;
use crate::scan::Finding;
use crate::util::{esc, human, percent_encode};

/// The recipe rendered for the preview table (text, not masked — same catalog data
/// that the prompt sends), so the user sees it before it leaves. Empty when the
/// pattern has no recipe.
fn recipe_preview(id: &str, label: &str) -> String {
    let r = match crate::patterns::recipe_for(id) {
        Some(r) => r,
        None => return String::new(),
    };
    let mut bits: Vec<String> = Vec::new();
    if !r.why_safe.is_empty() {
        bits.push(esc(&r.why_safe));
    }
    if let Some(c) = &r.reclaim {
        bits.push(esc(c));
    }
    if let Some(c) = &r.caveat {
        bits.push(esc(c));
    }
    if let Some(s) = &r.source {
        bits.push(esc(s));
    }
    if bits.is_empty() {
        return String::new();
    }
    format!(
        "<div style='margin-top:4px;color:#8c959f'>📘 {label}: {}</div>",
        bits.join(" · ")
    )
}

/// The "why keep this" guide rendered for the preview table (text, not masked —
/// same catalog data the prompt sends), so the user sees it before it leaves. The
/// don't-touch counterpart of `recipe_preview`. Empty when there's no keep guide.
fn keep_guide_preview(id: &str, label: &str) -> String {
    let g = match crate::patterns::keep_guide_for(id) {
        Some(g) => g,
        None => return String::new(),
    };
    let mut bits: Vec<String> = Vec::new();
    if !g.why_keep.is_empty() {
        bits.push(esc(&g.why_keep));
    }
    if let Some(r) = &g.risk {
        bits.push(esc(r));
    }
    if let Some(s) = &g.source {
        bits.push(esc(s));
    }
    if bits.is_empty() {
        return String::new();
    }
    format!(
        "<div style='margin-top:4px;color:#8c959f'>📘 {label}: {}</div>",
        bits.join(" · ")
    )
}

/// The /ai-preview page body: a table of real → masked, exactly what the AI gets.
pub fn page_html(findings: Option<&[Finding]>) -> String {
    let heading = t(
        "<h2 style='font-size:18px;margin:2px 0 4px'>🔒 What the AI receives</h2>",
        "<h2 style='font-size:18px;margin:2px 0 4px'>🔒 AI に渡す内容</h2>",
    );
    let intro = t(
        "Exactly the metadata that would be sent — file contents are never sent, and nothing is sent until you press \"Ask the AI\". User/app names are masked to &lt;dirN&gt;. Your own notes and any \"always keep this kind\" decisions are included as context (also masked); since they are free text, review them below and edit them if anything in them should not be sent. Each finding's deletion guide, or its \"why keep this\" guide for don't-touch items (from the built-in pattern library — no personal data), is also included.",
        "送信されるメタデータそのものです。ファイル内容は送られず、「AIに判定してもらう」を押すまで何も送信しません。ユーザー/アプリ名は &lt;dirN&gt; にマスクされます。あなたのメモや「この種類は常に残す」設定も文脈として同梱します（同様にマスク）。これらは自由文のため、下の内容を確認し、送りたくない記述があれば編集してください。各検出項目の「削除ガイド」、または消すな系項目の「なぜ残すべきか」ガイド（組み込みパターン由来・個人情報なし）も同梱されます。",
    );
    let back = t("← Back to Scan", "← スキャンに戻る");
    let mut out = format!(
        "{heading}<div style='color:#57606a;font-size:13px;margin-bottom:6px'>{intro}</div>\
         <div style='margin-bottom:14px'><a href='/'>{back}</a></div>"
    );
    let rows = match findings {
        Some(f) if !f.is_empty() => rows(f),
        _ => {
            out.push_str(&format!(
                "<p style='color:#57606a'>{}</p>",
                t(
                    "No findings yet — run a scan first.",
                    "まだ検出結果がありません。先にスキャンしてください。"
                )
            ));
            return out;
        }
    };
    let (h_real, h_masked, h_desc) = (
        t("Real path (local only)", "実パス（ローカルのみ）"),
        t("Sent as (masked)", "送信される値（マスク後）"),
        t("Description sent", "送信される説明"),
    );
    out.push_str(&format!(
        "<table style='width:100%;border-collapse:collapse;font-size:13px'>\
         <thead><tr style='text-align:left;color:#57606a'>\
         <th style='padding:6px 8px;border-bottom:1px solid #d0d7de'>{h_real}</th>\
         <th style='padding:6px 8px;border-bottom:1px solid #d0d7de'>{h_masked}</th>\
         <th style='padding:6px 8px;border-bottom:1px solid #d0d7de'>{h_desc}</th></tr></thead><tbody>"
    ));
    let note_label = t("note", "メモ");
    let edit_label = t("edit", "編集");
    let add_label = t("📝 Add a note", "📝 メモを書く");
    let guide_label = t("guide sent", "同梱ガイド");
    let keepguide_label = t("why-keep guide sent", "同梱・残す理由ガイド");
    let keep_label = t(
        "you chose to always keep this kind",
        "この種類は常に残す設定",
    );
    for r in &rows {
        let mark = if r.anonymized {
            " <span style='color:#1a7f37;font-size:11px'>✓ masked</span>"
        } else {
            ""
        };
        // Link to the note editor (keyed by the real path, local-only) so the intro's
        // promise — "edit the note if anything should not be sent" — has a way to act.
        // `from=preview` returns here after saving, not to the Scan page.
        let href = format!("/note?path={}&from=preview", percent_encode(&r.real_path));
        // Show the user's note under the description, exactly as it would be sent, so
        // they can spot anything to redact — with a link to edit it (or add one) here.
        let note = match &r.masked_note {
            Some(n) => format!(
                "<div style='margin-top:4px;color:#57606a'>📝 {note_label}: {} \
                 <a href='{href}' style='font-size:11px'>({edit_label})</a></div>",
                esc(n)
            ),
            None => format!(
                "<div style='margin-top:4px'>\
                 <a href='{href}' style='font-size:11px'>{add_label}</a></div>"
            ),
        };
        // Provenance of the detection (§8.1): built-in vs community pattern — shown
        // so the user knows the source of the item being sent, same as on the card.
        let prov = crate::provenance::detection_badge(r.pattern_id);
        // The deletion guide that goes with this finding (catalog text, unmasked),
        // shown so the preview matches the payload exactly.
        let guide = recipe_preview(r.pattern_id, guide_label);
        // The "why keep this" guide for don't-touch findings (catalog text,
        // unmasked), shown so the preview matches the payload exactly.
        let keepguide = keep_guide_preview(r.pattern_id, keepguide_label);
        // The standing "keep this kind" decision, if set — shown so the preview
        // matches the payload (reason masked, same as a note).
        let keep = match &r.masked_keep {
            Some(reason) if !reason.is_empty() => format!(
                "<div style='margin-top:4px;color:#1a7f37'>✋ {}: {}</div>",
                keep_label,
                esc(reason)
            ),
            Some(_) => format!("<div style='margin-top:4px;color:#1a7f37'>✋ {keep_label}</div>"),
            None => String::new(),
        };
        out.push_str(&format!(
            "<tr>\
             <td style='padding:6px 8px;border-bottom:1px solid #eaeef2;color:#8c959f'>{}</td>\
             <td style='padding:6px 8px;border-bottom:1px solid #eaeef2'>{}{mark}</td>\
             <td style='padding:6px 8px;border-bottom:1px solid #eaeef2'>{} <span style='color:#8c959f'>({})</span>{prov}{note}{keep}{guide}{keepguide}</td></tr>",
            esc(&r.real_path),
            esc(&r.masked_path),
            esc(&r.masked_desc),
            human(r.size),
        ));
    }
    out.push_str("</tbody></table>");
    out
}
