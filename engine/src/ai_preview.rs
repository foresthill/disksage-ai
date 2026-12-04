//! "What the AI receives" — the masked payload, exposed for display so the user
//! can confirm masking in the app (not just in the CLI/log files).
//!
//! `rows()` is the single source of truth for masking the per-finding metadata:
//! `ai::user_text` builds the actual request from these same rows, so what the
//! UI shows here is exactly what would be sent. Nothing is sent from this module.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::mask;
use crate::scan::Finding;

/// One finding as it would be sent: the real path (shown locally only), the
/// masked path/description that actually leave, and whether anything was masked.
pub struct Row {
    pub real_path: String,
    pub masked_path: String,
    pub masked_desc: String,
    /// The user's own note for this path, masked with the same aliases. `None`
    /// when the path has no note. Free text, so masking is best-effort (it scrubs
    /// names already anonymized in the paths); the preview shows it so the user can
    /// redact before sending.
    pub masked_note: Option<String>,
    /// The standing "keep this kind" decision's reason for this finding's pattern,
    /// masked with the same aliases. `None` when the kind isn't kept; `Some("")`
    /// when it's kept without a reason (presence is what matters). Catalog-keyed
    /// (by pattern id) but the reason is user free text, so it's masked and shown
    /// in the preview like a note.
    pub masked_keep: Option<String>,
    pub anonymized: bool,
    pub pattern_id: &'static str,
    pub severity: &'static str,
    pub size: u64,
}

/// Mask every finding's path (registering its aliases), then its description, the
/// user's note and any standing "keep this kind" reason with the same aliases —
/// identical to what `ai::user_text` sends. Reads the notes + keep maps once.
pub fn rows(findings: &[Finding]) -> Vec<Row> {
    rows_with_context(findings, &crate::notes::all(), &crate::keep::all())
}

/// The masking core, with the notes + keep maps injected so it can be unit-tested
/// without touching the real `notes.json` / `keep.json`.
fn rows_with_context(
    findings: &[Finding],
    notes: &BTreeMap<String, String>,
    keeps: &BTreeMap<String, String>,
) -> Vec<Row> {
    let mut aliases = mask::Aliases::new();
    findings
        .iter()
        .map(|f| {
            let masked_path = mask::mask_path(&f.path, &mut aliases);
            let masked_desc = mask::mask_text(&f.description, &aliases);
            // The note is masked with the aliases built so far (same as the desc),
            // so a name already anonymized in a path is scrubbed here too.
            let masked_note =
                crate::notes::for_path(notes, &f.path).map(|n| mask::mask_text(n, &aliases));
            // The standing keep decision's reason (if the kind is kept) is masked
            // the same way. `Some("")` = kept without a reason.
            let masked_keep =
                crate::keep::reason_for(keeps, f.id).map(|r| mask::mask_text(r, &aliases));
            Row {
                anonymized: masked_path != f.path,
                real_path: f.path.clone(),
                masked_path,
                masked_desc,
                masked_note,
                masked_keep,
                pattern_id: f.id,
                severity: f.severity,
                size: f.size,
            }
        })
        .collect()
}

/// The findings as the JSON array sent to the model: masked path, size, severity,
/// masked description, and the user's own masked note when present (`user_note`).
/// The single builder shared by the judgment prompt (`ai::user_text`) and the chat
/// prompt (`chat::system_prompt`), so both send exactly what `/ai-preview` shows.
pub fn finding_items(findings: &[Finding]) -> Vec<Value> {
    items_from_rows(&rows(findings))
}

/// Build the JSON items from already-masked rows. The only disk-ish read is the
/// pattern library (embedded via include_str!, plus an optional user patterns.json),
/// looked up for each finding's deletion recipe.
fn items_from_rows(rows: &[Row]) -> Vec<Value> {
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let mut item = json!({
                "index": i,
                "pattern_id": r.pattern_id,
                "path": r.masked_path,
                "size_bytes": r.size,
                "heuristic_severity": r.severity,
                "description": r.masked_desc,
            });
            if let Some(note) = &r.masked_note {
                // The user's own context about this item (pull-only: read at
                // judgment time, never stored back or used to train).
                item["user_note"] = Value::String(note.clone());
            }
            if let Some(reason) = &r.masked_keep {
                // Layer-2 personal knowledge: the user has decided to always keep
                // this *kind*. 個人優先 — advice should respect it (it never
                // overrides a Layer-0 safety rule). Reason is optional.
                let mut sd = serde_json::Map::new();
                sd.insert("keep".into(), Value::Bool(true));
                if !reason.is_empty() {
                    sd.insert("reason".into(), Value::String(reason.clone()));
                }
                item["standing_decision"] = Value::Object(sd);
            }
            if let Some(recipe) = recipe_value(r.pattern_id) {
                // Layer-1 "collective knowledge": the pattern's curated deletion
                // recipe (why it's safe / reclaim command / caveat / source). This
                // is maintainer-authored catalog text keyed by pattern id — it holds
                // no user data, so it isn't masked. It's still surfaced in
                // /ai-preview so "the UI shows exactly what's sent" stays true.
                item["recipe"] = recipe;
            }
            if let Some(keep_guide) = keep_guide_value(r.pattern_id) {
                // Layer-1 "collective knowledge" for don't-touch items: the pattern's
                // "why keep this" guide (why_keep / risk / source) — the don't-touch
                // counterpart of `recipe`. Maintainer-authored catalog text keyed by
                // pattern id, so no user data and not masked. Surfaced in /ai-preview
                // like the recipe so "the UI shows exactly what's sent" stays true.
                item["keep_guide"] = keep_guide;
            }
            item
        })
        .collect()
}

/// A pattern's recipe as a JSON object for the prompt, or None if it has none
/// (or all fields are empty). Provenance: the built-in / community pattern library.
fn recipe_value(id: &str) -> Option<Value> {
    let r = crate::patterns::recipe_for(id)?;
    let mut v = serde_json::Map::new();
    if !r.why_safe.is_empty() {
        v.insert("why_safe".into(), Value::String(r.why_safe));
    }
    if let Some(c) = r.reclaim {
        v.insert("reclaim".into(), Value::String(c));
    }
    if let Some(c) = r.caveat {
        v.insert("caveat".into(), Value::String(c));
    }
    if let Some(s) = r.source {
        v.insert("source".into(), Value::String(s));
    }
    if v.is_empty() {
        None
    } else {
        Some(Value::Object(v))
    }
}

/// A pattern's "why keep this" guide as a JSON object for the prompt, or None if it
/// has none. Provenance: the built-in / community pattern library. The don't-touch
/// counterpart of `recipe_value`.
fn keep_guide_value(id: &str) -> Option<Value> {
    let g = crate::patterns::keep_guide_for(id)?;
    let mut v = serde_json::Map::new();
    if !g.why_keep.is_empty() {
        v.insert("why_keep".into(), Value::String(g.why_keep));
    }
    if let Some(r) = g.risk {
        v.insert("risk".into(), Value::String(r));
    }
    if let Some(s) = g.source {
        v.insert("source".into(), Value::String(s));
    }
    if v.is_empty() {
        None
    } else {
        Some(Value::Object(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(id: &'static str, path: &str) -> Finding {
        Finding {
            id,
            path: path.to_string(),
            size: 1024,
            severity: "low",
            description: "example".to_string(),
            action: "example".to_string(),
        }
    }

    #[test]
    fn note_is_masked_with_the_same_aliases_as_the_path() {
        let f = vec![finding(
            "node_modules_aggregate",
            "~/Development/SecretProj/node_modules",
        )];
        let mut notes = BTreeMap::new();
        notes.insert(
            "~/Development/SecretProj/node_modules".to_string(),
            "SecretProj is an old client project — keep for now".to_string(),
        );
        let rows = rows_with_context(&f, &notes, &BTreeMap::new());
        let note = rows[0].masked_note.as_deref().expect("note present");
        // The name anonymized in the path (<dir1>) is scrubbed from the note too.
        assert!(note.contains("<dir1>"), "note not masked: {note}");
        assert!(
            !note.contains("SecretProj"),
            "raw user name leaked in note: {note}"
        );
    }

    #[test]
    fn no_note_means_none_and_no_user_note_field() {
        let f = vec![finding("ollama_models", "~/.ollama/models")];
        let rows = rows_with_context(&f, &BTreeMap::new(), &BTreeMap::new());
        assert!(rows[0].masked_note.is_none());
        // And the JSON item carries no user_note key when there's no note.
        let items = items_from_rows(&rows);
        assert!(items[0].get("user_note").is_none());
    }

    #[test]
    fn recipe_is_attached_to_items_for_patterns_that_have_one() {
        // npm_cache carries a recipe in the built-in library; ollama_models does not.
        let f = vec![
            finding("npm_cache", "~/.npm/_cacache"),
            finding("ollama_models", "~/.ollama/models"),
        ];
        let items = items_from_rows(&rows_with_context(&f, &BTreeMap::new(), &BTreeMap::new()));
        let recipe = items[0].get("recipe").expect("npm_cache item has a recipe");
        assert!(recipe.get("why_safe").is_some());
        assert!(recipe["source"].as_str().unwrap().starts_with("https://"));
        // A pattern without a recipe carries no recipe key.
        assert!(items[1].get("recipe").is_none());
    }

    #[test]
    fn keep_guide_is_attached_to_items_for_dont_touch_patterns() {
        // claude_vm carries a keep_guide in the built-in library; npm_cache (a
        // safe-to-delete recipe pattern) does not.
        let f = vec![
            finding(
                "claude_vm",
                "~/Library/Application Support/Claude/vm_bundles",
            ),
            finding("npm_cache", "~/.npm/_cacache"),
        ];
        let items = items_from_rows(&rows_with_context(&f, &BTreeMap::new(), &BTreeMap::new()));
        let kg = items[0]
            .get("keep_guide")
            .expect("claude_vm item has a keep_guide");
        assert!(kg.get("why_keep").is_some());
        // The don't-touch guide carries the risk of deleting it by hand.
        assert!(kg.get("risk").is_some());
        // A recipe pattern carries no keep_guide key.
        assert!(items[1].get("keep_guide").is_none());
    }

    #[test]
    fn user_note_field_is_present_and_masked_when_a_note_exists() {
        let f = vec![finding(
            "node_modules_aggregate",
            "~/Development/SecretProj/node_modules",
        )];
        let mut notes = BTreeMap::new();
        notes.insert(
            "~/Development/SecretProj/node_modules".to_string(),
            "SecretProj: paused client work".to_string(),
        );
        let items = items_from_rows(&rows_with_context(&f, &notes, &BTreeMap::new()));
        let note = items[0]["user_note"].as_str().expect("user_note present");
        assert!(note.contains("<dir1>"));
        assert!(!note.contains("SecretProj"));
    }

    #[test]
    fn standing_decision_is_attached_masked_and_only_for_kept_kinds() {
        let f = vec![
            finding(
                "node_modules_aggregate",
                "~/Development/SecretProj/node_modules",
            ),
            finding("ollama_models", "~/.ollama/models"),
        ];
        let mut keeps = BTreeMap::new();
        // Kept with a free-text reason that names a dir masked in the path.
        keeps.insert(
            "node_modules_aggregate".to_string(),
            "SecretProj is a paused client — never touch it".to_string(),
        );
        let items = items_from_rows(&rows_with_context(&f, &BTreeMap::new(), &keeps));
        let sd = &items[0]["standing_decision"];
        assert_eq!(sd["keep"], serde_json::json!(true));
        let reason = sd["reason"].as_str().expect("reason present");
        assert!(reason.contains("<dir1>"), "reason masked: {reason}");
        assert!(!reason.contains("SecretProj"), "raw name leaked: {reason}");
        // A kind that isn't kept carries no standing_decision.
        assert!(items[1].get("standing_decision").is_none());
    }

    #[test]
    fn standing_decision_without_a_reason_has_keep_but_no_reason_field() {
        let f = vec![finding("coresimulator_devices", "~/Library/.../Devices")];
        let mut keeps = BTreeMap::new();
        keeps.insert("coresimulator_devices".to_string(), String::new());
        let items = items_from_rows(&rows_with_context(&f, &BTreeMap::new(), &keeps));
        let sd = &items[0]["standing_decision"];
        assert_eq!(sd["keep"], serde_json::json!(true));
        assert!(sd.get("reason").is_none(), "no reason key when blank");
    }
}
