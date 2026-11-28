//! Standing "keep this kind" decisions — Layer-2 personal knowledge.
//!
//! A small, explicit set the user authors by hand: "always keep this kind of
//! finding" (e.g. "I keep my Xcode simulators", "I handle Docker myself"). Keyed
//! by the finding's *pattern id* — the kind — not a single path, so the decision
//! applies to every matching finding (and persists across scans).
//!
//! Like notes (#140), this is **user-authored, pull-only, never auto-generated**:
//! DiskSage never infers a keep rule from your behaviour ("we noticed you deleted
//! X…"), so there is no review queue and no drift. At AI-judgment time the decision
//! is handed to the model as masked context (see `ai_preview`) — read fresh, never
//! stored back or trained — and shown in `/ai-preview` before anything is sent.
//! **個人優先**: it is the user's explicit choice, so advice should respect it
//! (it never overrides a Layer-0 safety rule — nothing here deletes anything).
//!
//! Storage: `$DISKSAGE_HOME/keep.json`, a flat `{pattern_id: reason}` map. A key
//! being present means "kept"; its value is an optional free-text reason (""
//! means kept without a reason). The id is a catalog key, not a filesystem path.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::lang::t;
use crate::util::{esc, home_dir, percent_decode, percent_encode};

/// `$DISKSAGE_HOME/keep.json` (default `~/.disksage/keep.json`).
fn keep_path() -> PathBuf {
    let home = std::env::var_os("DISKSAGE_HOME")
        .map(PathBuf::from)
        .or_else(|| home_dir().map(|h| h.join(".disksage")))
        .unwrap_or_default();
    home.join("keep.json")
}

/// The whole {id: reason} map (empty when the file is missing or unreadable).
fn load() -> BTreeMap<String, String> {
    fs::read_to_string(keep_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Persist the map (pretty JSON). Best-effort; the caller ignores the result.
fn store(map: &BTreeMap<String, String>) -> std::io::Result<()> {
    let path = keep_path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(map).unwrap_or_else(|_| "{}".to_string());
    fs::write(path, json)
}

/// Record a standing "keep this kind" decision for a pattern id, with an optional
/// (trimmed) reason. Presence = kept, so an empty reason still keeps. Best-effort.
fn set(id: &str, reason: &str) {
    if id.trim().is_empty() {
        return;
    }
    let mut map = load();
    map.insert(id.to_string(), reason.trim().to_string());
    let _ = store(&map);
}

/// Drop the standing decision for a pattern id (the explicit "remove" action).
fn remove(id: &str) {
    let mut map = load();
    if map.remove(id).is_some() {
        let _ = store(&map);
    }
}

/// Load the whole map once (callers rendering many cards read it a single time).
pub fn all() -> BTreeMap<String, String> {
    load()
}

/// The standing decision's reason for a pattern id within an already-loaded map:
/// `Some(reason)` (possibly empty) when the kind is kept, `None` when it is not.
/// `Some("")` therefore means "kept, no reason given".
pub fn reason_for<'a>(map: &'a BTreeMap<String, String>, id: &str) -> Option<&'a str> {
    map.get(id).map(|s| s.as_str())
}

/// The keep block shown on a finding card: a chip when the kind is kept (plus the
/// reason and an edit/remove link), or a plain "keep this kind" link otherwise. A
/// plain link — not a nested `<form>` — because the cards live inside the delete form.
pub fn card_html(map: &BTreeMap<String, String>, id: &str) -> String {
    let href = format!("/keep?id={}", percent_encode(id));
    match reason_for(map, id) {
        Some(reason) => {
            let why = if reason.is_empty() {
                String::new()
            } else {
                format!(
                    "<div style='margin-top:3px;white-space:pre-wrap'>{}</div>",
                    esc(reason)
                )
            };
            format!(
                "<div style='margin-top:8px;background:#ddf4e4;border:1px solid #4ac26b;\
                 border-radius:6px;padding:8px 10px;font-size:13px'>✋ {}{why}\
                 <div style='margin-top:4px'><a href='{href}' style='font-size:12px'>{}</a></div></div>",
                t(
                    "You chose to always keep this kind.",
                    "この種類は常に残す設定です。"
                ),
                t("Edit / remove", "編集・解除"),
            )
        }
        None => format!(
            "<div style='margin-top:6px'><a href='{href}' style='font-size:13px'>{}</a></div>",
            t("✋ Always keep this kind", "✋ この種類は常に残す"),
        ),
    }
}

/// The keep-decision editor page body (sits inside the served shell). `id` is the
/// pattern/kind; `from` is where the user came from ("preview" or Scan), so Back and
/// the post-save redirect return there.
pub fn page(id: &str, from: &str) -> String {
    let map = load();
    let current = reason_for(&map, id).unwrap_or("");
    let kept = reason_for(&map, id).is_some();
    let label = crate::patterns::label_for(id).unwrap_or_else(|| id.to_string());
    let from_preview = from == "preview";
    let heading = t(
        "<h2 style='font-size:18px;margin:2px 0 4px'>✋ Keep this kind</h2>",
        "<h2 style='font-size:18px;margin:2px 0 4px'>✋ この種類は常に残す</h2>",
    );
    let intro = t(
        "Mark this kind of finding as something you always keep. DiskSage will show a \
         reminder on matching findings and tell the AI to respect your choice — it never \
         decides this for you, and it never deletes anything either way.",
        "この種類の検出結果を「常に残す」ものとして登録します。該当する検出結果に目印を表示し、\
         AI 判定時もあなたの選択を尊重するよう伝えます。DiskSage が勝手に判断することも、\
         どちらにせよ削除することもありません。",
    );
    let (back, back_href) = if from_preview {
        (
            t("← Back to the AI preview", "← 送信内容の確認に戻る"),
            "/ai-preview",
        )
    } else {
        (t("← Back to Scan", "← スキャンに戻る"), "/")
    };
    let from_field = if from_preview {
        "<input type='hidden' name='from' value='preview'>"
    } else {
        ""
    };
    let reason_label = t(
        "Reason (optional) — your own words:",
        "理由（任意・あなた自身の言葉で）:",
    );
    let keep_label = t("✋ Keep this kind", "✋ この種類は常に残す");
    let remove_label = t("Remove this decision", "この設定を解除");
    let privacy = t(
        "This decision is NOT sent anywhere automatically. When you ask the AI to judge, it \
         is included as masked context — shown first on the preview screen so you can review it.",
        "この設定は自動でどこにも送信されません。AI 判定を頼んだときにマスクして文脈として\
         同梱し、送信前に確認画面で内容を見られます。",
    );
    // Only emit a "remove" button when there's actually a decision to remove.
    let remove_btn = if kept {
        format!(
            "<button type='submit' name='op' value='remove' style='background:#fff;\
             color:#cf222e;border:1px solid #cf222e;border-radius:8px;padding:9px 16px;\
             font-size:14px;cursor:pointer;margin-left:8px'>{remove_label}</button>"
        )
    } else {
        String::new()
    };
    format!(
        "{heading}\
         <div style='color:#57606a;font-size:13px;margin-bottom:4px'><b>{lbl}</b> \
         <code style='color:#8c959f;font-size:12px'>{idc}</code></div>\
         <div style='color:#57606a;font-size:13px;margin-bottom:6px'>{intro}</div>\
         <div style='margin-bottom:12px'><a href='{back_href}'>{back}</a></div>\
         <form method='post' action='/keep'>\
         <input type='hidden' name='id' value='{idc}'>{from_field}\
         <div style='font-size:13px;margin-bottom:4px'>{reason_label}</div>\
         <textarea name='reason' rows='4' style='width:100%;max-width:640px;box-sizing:border-box;\
         font-size:14px;padding:8px;border:1px solid #d0d7de;border-radius:8px'>{cur}</textarea>\
         <div style='margin-top:10px'>\
         <button type='submit' name='op' value='keep' style='background:#1f883d;color:#fff;\
         border:0;border-radius:8px;padding:9px 18px;font-size:14px;cursor:pointer'>{keep_label}</button>\
         {remove_btn}</div>\
         <div style='color:#57606a;font-size:12px;margin-top:10px'>🔒 {privacy}</div>\
         </form>",
        lbl = esc(&label),
        idc = esc(id),
        cur = esc(current),
    )
}

/// Apply a posted keep form (`id`, `op`=keep|remove, optional `reason`), then
/// redirect back to where the editor was opened from.
pub fn handle_post(body: &str) -> String {
    let field = |key: &str| -> Option<String> {
        body.split('&').find_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k == key).then(|| percent_decode(v))
        })
    };
    if let Some(id) = field("id") {
        match field("op").as_deref() {
            Some("remove") => remove(&id),
            _ => set(&id, &field("reason").unwrap_or_default()),
        }
    }
    match field("from").as_deref() {
        Some("preview") => "/ai-preview".to_string(),
        _ => "/".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_for_distinguishes_kept_from_absent() {
        let mut m = BTreeMap::new();
        m.insert("coresimulator_devices".to_string(), String::new());
        m.insert(
            "docker_raw".to_string(),
            "I handle Docker myself".to_string(),
        );
        // Kept with no reason → Some("") (presence, not reason, means kept).
        assert_eq!(reason_for(&m, "coresimulator_devices"), Some(""));
        assert_eq!(reason_for(&m, "docker_raw"), Some("I handle Docker myself"));
        // Not kept → None.
        assert_eq!(reason_for(&m, "ollama_models"), None);
    }

    #[test]
    fn handle_post_remove_and_redirect_target() {
        // No real file write is asserted here (set/remove touch disk); we only check
        // the redirect target by origin, and that a blank id is a no-op redirect.
        assert_eq!(handle_post("from=preview&id=&op=keep"), "/ai-preview");
        assert_eq!(handle_post("from=scan"), "/");
        assert_eq!(handle_post(""), "/");
    }
}
