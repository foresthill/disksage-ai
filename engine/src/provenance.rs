//! Provenance tags (§8.1 of the layered-knowledge design): say, on each finding,
//! where its advice comes from — so the user can calibrate trust and knows what is
//! theirs to override.
//!
//! Most sources already read clearly on the card by their icon: 📝 a note and ✋ a
//! "keep this kind" decision are the user's own (Layer 2); 🧠 is the AI; 📘 the
//! deletion guide is the pattern library (Layer 1). The one genuinely hidden source
//! is the **detection itself**: is this finding from the library DiskSage ships
//! (built-in, reviewed in the repo), or from a pattern added to
//! `$DISKSAGE_HOME/patterns.json` (the user's own, or dropped in from the community
//! CC-BY-SA library)? That distinction can't be seen anywhere today, so this module
//! renders it as a small pill. Labels live here, once, so they stay consistent and
//! translated across the Scan card and the /ai-preview table.

use crate::lang::t;

/// Where a finding's *detection* came from.
#[derive(PartialEq, Eq, Debug)]
pub enum Detection {
    /// Ships with DiskSage: a bundled `patterns/builtin.json` rule, or a bespoke
    /// code pattern in `scan.rs` (iPhone backup, APFS snapshots, …). Reviewed in
    /// the project repository.
    BuiltIn,
    /// Loaded from `$DISKSAGE_HOME/patterns.json` — added by the user, or dropped in
    /// from the community pattern library (CC-BY-SA). Not shipped or reviewed by us.
    Community,
}

/// The detection provenance for a finding's pattern id. A JSON-library pattern
/// carries its own origin; a code-only bespoke finding (no JSON entry) ships in the
/// binary, so it is built-in too.
pub fn detection(id: &str) -> Detection {
    match crate::patterns::origin_for(id) {
        Some(crate::patterns::Origin::Community) => Detection::Community,
        _ => Detection::BuiltIn,
    }
}

/// A small, muted provenance pill. The `title` spells out where it comes from.
/// Shared so every provenance tag — on the Scan card, the /ai-preview row and the
/// Safety-page summary — looks identical.
fn pill(label: &str, title: &str) -> String {
    format!(
        "<span title='{title}' style='background:#eaeef2;color:#57606a;font-size:11px;\
         padding:2px 8px;border-radius:10px;margin-left:6px'>{label}</span>"
    )
}

/// A provenance pill for a finding's detection source, placed next to the severity
/// badge. The `title` spells out exactly where it comes from.
pub fn detection_badge(id: &str) -> String {
    let (label, title) = match detection(id) {
        Detection::BuiltIn => (
            t("🏛 built-in", "🏛 標準"),
            t(
                "Ships with DiskSage — reviewed in the project repository",
                "DiskSage に同梱 — リポジトリでレビュー済み",
            ),
        ),
        Detection::Community => (
            t("🌐 community", "🌐 コミュニティ"),
            t(
                "From your patterns.json — added by you or the community, not shipped by DiskSage",
                "patterns.json 由来 — あなたまたはコミュニティが追加（DiskSage 同梱ではない）",
            ),
        ),
    };
    pill(label, title)
}

/// All provenance tags for one finding's advice, for the Safety-page summary: where
/// the detection comes from (built-in / community), plus which knowledge layers add
/// advice to it — a built-in deletion guide (Layer 1, the pattern library), and the
/// user's own note or standing "keep this kind" decision (Layer 2, personal).
///
/// `has_note` / `has_keep` are passed in so this stays free of the per-user stores;
/// the caller loads them once (no per-finding disk read). AI advice is deliberately
/// not a chip here: it is opt-in and per-session, explained once in the section
/// intro, so this page stays a read-only picture of the deterministic sources.
pub fn advice_chips(id: &str, has_note: bool, has_keep: bool) -> String {
    let mut out = detection_badge(id);
    if crate::patterns::recipe_for(id).is_some() {
        out.push_str(&pill(
            t("📘 guide", "📘 ガイド"),
            t(
                "A deletion guide from the built-in pattern library (reviewed) — why it's safe, how to reclaim, caveats, source",
                "組み込みパターンライブラリ由来の削除ガイド（レビュー済み）— 安全な理由・回収方法・注意・出典",
            ),
        ));
    }
    if has_note {
        out.push_str(&pill(
            t("📝 your note", "📝 あなたのメモ"),
            t(
                "Your own note on this finding — included (masked) only when you ask the AI",
                "この検出項目へのあなたのメモ — AI 判定時のみ（マスクして）同梱",
            ),
        ));
    }
    if has_keep {
        out.push_str(&pill(
            t("✋ keep", "✋ 残す"),
            t(
                "You chose to always keep this kind — the AI is told to respect it",
                "この種類を常に残す設定 — AI にも尊重するよう伝えます",
            ),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_and_code_only_findings_are_built_in() {
        // A bundled JSON pattern.
        assert_eq!(detection("ollama_models"), Detection::BuiltIn);
        // A code-only bespoke finding (not in the JSON library) — still ships in the
        // binary, so it reads as built-in rather than unknown.
        assert_eq!(detection("iphone_backup"), Detection::BuiltIn);
        assert_eq!(detection("some_unknown_id"), Detection::BuiltIn);
    }

    #[test]
    fn badge_text_matches_the_source() {
        // The pill wording differs by origin, and the title explains it.
        let b = detection_badge("ollama_models");
        assert!(b.contains("built-in") || b.contains("標準"));
        assert!(b.contains("title="));
    }

    #[test]
    fn advice_chips_reflect_which_layers_contribute() {
        // Detection is always present; note/keep chips appear only when the user
        // has them, so a finding with neither shows just the detection source.
        let bare = advice_chips("ollama_models", false, false);
        assert!(bare.contains("built-in") || bare.contains("標準"));
        assert!(!bare.contains("your note") && !bare.contains("あなたのメモ"));
        assert!(!bare.contains("keep") && !bare.contains("残す"));

        // With a note and a keep decision, both personal chips show up.
        let both = advice_chips("ollama_models", true, true);
        assert!(both.contains("your note") || both.contains("あなたのメモ"));
        assert!(both.contains("keep") || both.contains("残す"));
    }
}
