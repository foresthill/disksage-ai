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

/// A small, muted provenance pill for a finding's detection source, placed next to
/// the severity badge. The `title` spells out exactly where it comes from.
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
    format!(
        "<span title='{title}' style='background:#eaeef2;color:#57606a;font-size:11px;\
         padding:2px 8px;border-radius:10px;margin-left:6px'>{label}</span>"
    )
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
}
