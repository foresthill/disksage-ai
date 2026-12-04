//! Rendering for the folder-triage page (split out of `triage.rs` so the logic
//! module stays under the size limit, mirroring the ai_preview / ai_preview_page
//! split). Pure HTML building from already-computed items — no filesystem work
//! beyond reading the user's notes once.
//!
//! The page has three layers: the deterministic item list (hint chip + pulled
//! Layer-2 note + reveal + a Trash checkbox only on reclaimable items) from the
//! first slice, plus an opt-in AI panel that refines each item's verdict. The AI
//! sees metadata only (masked path, extension, size, hint, masked note) and is
//! never sent raw filenames — see `triage::synthetic_findings` and `/ai-preview`.

use std::collections::BTreeMap;

use crate::ai::{Analysis, Judgment};
use crate::lang::t;
use crate::notes;
use crate::triage::{Hint, Item, Target};
use crate::util::{esc, human, percent_encode};

/// Heading + intro + back link, shared by the loading and ready pages.
fn header(target: &Target) -> String {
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
    let pick = t("📂 Pick another folder", "📂 別のフォルダを選ぶ");
    format!(
        "{heading}{}</h2>\
         <div style='color:#57606a;font-size:13px;margin-bottom:6px'>{intro}</div>\
         <div style='margin-bottom:14px'><a href='/' class='dsbusy'>{back}</a> &nbsp;·&nbsp; \
         <a href='/pick' class='dsbusy'>{pick}</a></div>",
        esc(&target.label()),
    )
}

/// The "computing…" page: sizing each child (a `du` per folder) is slow, so this is
/// shown instantly while the work runs on a background thread; the shell auto-
/// refreshes and swaps in [`ready_page`] once the sizes land.
pub fn loading_page(target: &Target) -> String {
    let msg = t("Measuring each item's size…", "各項目のサイズを計測中…");
    format!(
        "{}<div style='display:flex;align-items:center;gap:12px;padding:16px 18px;\
         background:#ddf4ff;border:1px solid #b6e3ff;border-radius:8px;font-size:14px'>\
         <span class='dssp' style='width:20px;height:20px;border-width:3px;display:inline-block'></span>\
         <span>🔍 {msg}</span></div>",
        header(target),
    )
}

/// Colour for an AI recommendation (same palette as the findings list).
fn rec_color(r: &str) -> &'static str {
    match r {
        "safe_to_delete" => "#1a7f37",
        "archive_then_delete" => "#bf8700",
        "review_first" => "#0969da",
        _ => "#6e7781",
    }
}

/// The AI verdict badge for one item, if a judgment exists for it.
fn ai_badge(j: Option<&Judgment>) -> String {
    match j {
        None => String::new(),
        Some(j) => format!(
            "<div style='margin-top:6px;font-size:12px'>\
             <span style='background:{c};color:#fff;font-size:11px;padding:2px 8px;border-radius:10px'>🧠 {} · {}</span> {}</div>",
            esc(&j.recommendation),
            esc(&j.confidence),
            esc(&j.reasoning),
            c = rec_color(&j.recommendation),
        ),
    }
}

/// The opt-in AI panel: a privacy note, the "ask the AI" button (POST /triage-ai),
/// a link to the send-preview, and — once a verdict is in — the token usage (and
/// a dollar cost when the backend reports one) plus a re-run button. Only shown
/// when an AI backend is configured.
fn ai_panel(target: &Target, ai: Option<&Result<Analysis, String>>, running: bool) -> String {
    if !crate::ai::available() {
        return String::new();
    }
    let raw = target.param(); // raw value for the form field (browser encodes on submit)
    let enc = percent_encode(&raw); // encoded for the preview href
    let preview = format!(
        "<a href='/triage-ai-preview?target={enc}' style='font-size:12px'>🔒 {}</a>",
        t("Check what's sent", "送信される内容を確認")
    );
    let privacy = t(
        "Metadata only — extension, size, type, the deterministic hint and your masked note. \
         Filenames are NOT sent.",
        "送るのはメタデータのみ — 拡張子・サイズ・種別・決定論ヒント・マスク済みメモ。ファイル名は送りません。",
    );
    let mut inner = String::new();
    if running {
        inner.push_str(t(
            "<div style='display:flex;align-items:center;gap:10px'>\
             <span class='dssp' style='width:16px;height:16px;border-width:3px;display:inline-block'></span>\
             <span>🧠 Asking the AI…</span></div>",
            "<div style='display:flex;align-items:center;gap:10px'>\
             <span class='dssp' style='width:16px;height:16px;border-width:3px;display:inline-block'></span>\
             <span>🧠 AI に判定を依頼中…</span></div>",
        ));
    } else {
        match ai {
            Some(Ok(a)) => {
                if let Some(u) = &a.usage {
                    inner.push_str(&format!(
                        "<div style='font-size:12px;color:#57606a'>🪙 {} {} · {} {}{}</div>",
                        t("in", "入力"),
                        u.input_tokens,
                        t("out", "出力"),
                        u.output_tokens,
                        a.cost_usd
                            .map(|c| format!(" · ${c:.2}"))
                            .unwrap_or_default(),
                    ));
                }
                inner.push_str(&ask_button(
                    &raw,
                    t("🧠 Re-run AI triage", "🧠 AI 判定をやり直す"),
                ));
            }
            Some(Err(e)) => {
                inner.push_str(&format!(
                    "<div style='font-size:12px;color:#cf222e'>⚠️ {}</div>",
                    esc(e)
                ));
                inner.push_str(&ask_button(&raw, t("🧠 Try again", "🧠 もう一度")));
            }
            None => {
                inner.push_str(&ask_button(
                    &raw,
                    t("🧠 Ask the AI to triage", "🧠 AI に精査してもらう"),
                ));
            }
        }
    }
    format!(
        "<div style='background:#f6f8fa;border:1px solid #d0d7de;border-radius:8px;\
         padding:12px 14px;margin-bottom:14px'>{inner}\
         <div style='font-size:12px;color:#57606a;margin-top:8px'>🔒 {privacy} {preview}</div></div>"
    )
}

/// The POST button that kicks off (or re-runs) the AI triage for a target.
fn ask_button(target_raw: &str, label: &str) -> String {
    format!(
        "<form method='post' action='/triage-ai' style='margin:0'>\
         <input type='hidden' name='target' value='{}'>\
         <button type='submit' style='background:#0969da;color:#fff;border:0;border-radius:8px;\
         padding:8px 16px;font-size:13px;cursor:pointer'>{label}</button></form>",
        esc(target_raw),
    )
}

/// One item row (inside the delete form): type icon, name, size, the deterministic
/// hint chip, a reveal-in-Finder link, the AI verdict (when present), the pulled
/// Layer-2 note with an edit link that returns here, and — only for reclaimable
/// hints — a "move to Trash" checkbox.
fn row_html(
    target: &Target,
    it: &Item,
    notes_map: &BTreeMap<String, String>,
    judgment: Option<&Judgment>,
) -> String {
    let (chip_label, chip_color) = it.hint.chip();
    let icon = if it.is_dir { "📁" } else { "📄" };
    let path_str = it.path.to_string_lossy();
    let checkbox = if it.hint.deletable() {
        format!(
            "<input type='checkbox' name='del' value='{}' style='width:16px;height:16px;flex:none'>",
            esc(&path_str),
        )
    } else {
        String::new()
    };
    let reveal = {
        let title = t("Reveal in Finder", "Finder で開く");
        format!(
            "<a href='#' class='dsrev' data-path='{p}' title='{title}' \
             style='color:#57606a;font-size:12px;text-decoration:none;cursor:pointer;\
             border-bottom:1px dotted #afb8c1'>📂 {title}</a>",
            p = esc(&path_str),
        )
    };
    // The whole `from` value (`triage:<param>`) is percent-encoded as one unit so a
    // custom path's slashes/spaces survive and decode back correctly in `note_page`.
    let note_href = format!(
        "/note?path={}&from={}",
        percent_encode(&path_str),
        percent_encode(&format!("triage:{}", target.param())),
    );
    let note_block = match notes::for_path(notes_map, &path_str) {
        Some(note) => format!(
            "<div style='margin-top:6px;background:#fff;border:1px solid #d0d7de;border-radius:6px;\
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
         {reveal}</div>{badge}{nudge}{note_block}</div>\
         <span style='color:#57606a;white-space:nowrap'>{size}</span></div>",
        name = esc(&it.name),
        badge = ai_badge(judgment),
        size = human(it.size),
    )
}

/// The triage picker, rendered from already-computed items (no filesystem work
/// beyond reading notes once). `ai` carries the opt-in AI verdicts for this target
/// (matched to items by index); `ai_running` drives the "asking…" state.
pub fn ready_page(
    target: &Target,
    items: &[Item],
    ai: Option<&Result<Analysis, String>>,
    ai_running: bool,
) -> String {
    let mut out = header(target);
    if items.is_empty() {
        out.push_str(&format!(
            "<p style='color:#57606a'>{}</p>",
            t("Nothing to show.", "表示する項目はありません。")
        ));
        return out;
    }
    out.push_str(&ai_panel(target, ai, ai_running));
    // Verdicts matched to item rows by index (the AI was built from these items in
    // this same order — see triage::synthetic_findings).
    let judgments: Vec<Option<&Judgment>> = {
        let by_index: std::collections::HashMap<usize, &Judgment> = ai
            .and_then(|r| r.as_ref().ok())
            .map(|a| a.judgments.iter().map(|j| (j.index, j)).collect())
            .unwrap_or_default();
        (0..items.len())
            .map(|i| by_index.get(&i).copied())
            .collect()
    };
    let notes_map = notes::all();
    let any_deletable = items.iter().any(|i| i.hint.deletable());
    let confirm = t(
        "Move the selected items to the Trash? (recoverable)",
        "選択した項目をゴミ箱へ移動しますか？（復元可能）",
    );
    out.push_str(&format!(
        "<form method='post' action='/triage' onsubmit='return confirm(\"{confirm}\")'>\
         <input type='hidden' name='target' value='{}'>",
        esc(&target.param())
    ));
    for (i, it) in items.iter().enumerate() {
        out.push_str(&row_html(target, it, &notes_map, judgments[i]));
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
