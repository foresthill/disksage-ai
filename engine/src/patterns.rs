//! Data-driven scan patterns: the simple "a directory over a size threshold"
//! rules live in `patterns/builtin.json` (bundled at compile time) instead of
//! being hard-coded, so they're easy to read and for the community to extend.
//! Users can drop extra rules in `$DISKSAGE_HOME/patterns.json`.
//!
//! Patterns with bespoke logic (iPhone-backup Manifest.db check, tmutil
//! snapshots, VM swap, Docker.raw, per-app Electron caches, the node_modules
//! aggregate) stay in `scan.rs` — JSON can't express them.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::lang::is_ja;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
const BUILTIN: &str = include_str!("../../patterns/builtin.json");

/// The on-disk JSON shape. `path` is sugar for a single-element `paths`.
#[derive(Deserialize)]
struct PatternJson {
    id: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    paths: Vec<String>,
    threshold_gib: f64,
    severity: String,
    label_en: String,
    label_ja: String,
    action_en: String,
    action_ja: String,
    /// Optional structured deletion recipe (Layer-1 "collective knowledge"):
    /// why it's safe, the tool's own reclaim command (shown, never run), a
    /// caveat, and a source URL to cite. Backward-compatible — patterns without
    /// it parse exactly as before.
    #[serde(default)]
    recipe: Option<RecipeJson>,
    /// Optional "why keep this" guide — the don't-touch counterpart of `recipe`,
    /// for `info`/keep findings (Claude VM, Photos library, …). It explains what
    /// the item is and what breaks if you delete it, instead of how to reclaim it.
    /// A pattern carries at most one of `recipe` / `keep_guide`. Backward-compatible.
    #[serde(default)]
    keep_guide: Option<KeepGuideJson>,
}

/// The on-disk shape of a pattern's "why keep this" guide. Bilingual text fields
/// mirror `label_en`/`label_ja`; `source` is a language-neutral URL to cite.
#[derive(Deserialize, Clone)]
struct KeepGuideJson {
    #[serde(default)]
    why_keep_en: String,
    #[serde(default)]
    why_keep_ja: String,
    #[serde(default)]
    risk_en: Option<String>,
    #[serde(default)]
    risk_ja: Option<String>,
    #[serde(default)]
    source: Option<String>,
}

/// The on-disk shape of a pattern's deletion recipe. Text fields are bilingual
/// (mirroring `label_en`/`label_ja`); `reclaim` is a command and `source` a URL,
/// both language-neutral.
#[derive(Deserialize, Clone)]
struct RecipeJson {
    #[serde(default)]
    why_safe_en: String,
    #[serde(default)]
    why_safe_ja: String,
    #[serde(default)]
    reclaim: Option<String>,
    #[serde(default)]
    caveat_en: Option<String>,
    #[serde(default)]
    caveat_ja: Option<String>,
    #[serde(default)]
    source: Option<String>,
}

/// A pattern's deletion recipe, resolved to the active language. This is the
/// provenance-tagged "why & how" shown on a finding and (later) handed to the AI.
#[derive(Clone)]
pub struct Recipe {
    pub why_safe: String,
    /// A tool's own reclaim command, e.g. `npm cache clean --force`. Displayed for
    /// the user to run — DiskSage never runs it itself.
    pub reclaim: Option<String>,
    pub caveat: Option<String>,
    pub source: Option<String>,
}

/// A pattern's "why keep this" guide, resolved to the active language — the
/// don't-touch counterpart of `Recipe` for `info`/keep findings. No reclaim
/// command by design: the point is that DiskSage leaves the item alone.
#[derive(Clone)]
pub struct KeepGuide {
    /// What the item is and why it should be left in place.
    pub why_keep: String,
    /// What breaks if you delete it by hand.
    pub risk: Option<String>,
    pub source: Option<String>,
}

/// Where a pattern came from — its provenance (§8.1). `BuiltIn` patterns ship in
/// the bundled `builtin.json` (reviewed in the repo); `Community` ones are loaded
/// from `$DISKSAGE_HOME/patterns.json`, added by the user or the community library.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    BuiltIn,
    Community,
}

/// A compiled pattern. `id`/`severity` are interned to `&'static str` (once, at
/// load) so `Finding` keeps its cheap static fields; labels/actions stay owned.
pub struct Pattern {
    pub id: &'static str,
    pub severity: &'static str,
    pub threshold: u64,
    /// Provenance of this pattern (built-in vs community/user patterns.json).
    pub origin: Origin,
    paths: Vec<String>, // ~-relative candidates, first existing wins
    label_en: String,
    label_ja: String,
    action_en: String,
    action_ja: String,
    recipe: Option<RecipeJson>,
    keep_guide: Option<KeepGuideJson>,
}

impl Pattern {
    /// First candidate path that exists as a directory, expanded against `home`.
    pub fn first_existing_dir(&self, home: &Path) -> Option<PathBuf> {
        self.paths
            .iter()
            .map(|p| expand(home, p))
            .find(|p| p.is_dir())
    }
    pub fn label(&self) -> &str {
        if is_ja() {
            &self.label_ja
        } else {
            &self.label_en
        }
    }
    pub fn action(&self) -> &str {
        if is_ja() {
            &self.action_ja
        } else {
            &self.action_en
        }
    }
    /// The recipe resolved to the active language, if this pattern has one.
    pub fn recipe(&self) -> Option<Recipe> {
        let r = self.recipe.as_ref()?;
        let why_safe = if is_ja() {
            &r.why_safe_ja
        } else {
            &r.why_safe_en
        };
        let caveat = if is_ja() { &r.caveat_ja } else { &r.caveat_en };
        Some(Recipe {
            why_safe: why_safe.clone(),
            reclaim: r.reclaim.clone(),
            caveat: caveat.clone(),
            source: r.source.clone(),
        })
    }
    /// The "why keep this" guide resolved to the active language, if present.
    pub fn keep_guide(&self) -> Option<KeepGuide> {
        let g = self.keep_guide.as_ref()?;
        let why_keep = if is_ja() {
            &g.why_keep_ja
        } else {
            &g.why_keep_en
        };
        let risk = if is_ja() { &g.risk_ja } else { &g.risk_en };
        Some(KeepGuide {
            why_keep: why_keep.clone(),
            risk: risk.clone(),
            source: g.source.clone(),
        })
    }
}

/// The recipe for a pattern id, if any — the lookup findings rendering uses so the
/// recipe lives once (in the pattern) and isn't copied into every `Finding`.
/// Bespoke code-only patterns (iphone_backup, snapshots, …) simply have none.
pub fn recipe_for(id: &str) -> Option<Recipe> {
    all().iter().find(|p| p.id == id).and_then(|p| p.recipe())
}

/// The "why keep this" guide for a pattern id, if any — the lookup findings
/// rendering uses for `info`/keep patterns, mirroring `recipe_for`.
pub fn keep_guide_for(id: &str) -> Option<KeepGuide> {
    all()
        .iter()
        .find(|p| p.id == id)
        .and_then(|p| p.keep_guide())
}

/// The human label for a pattern id in the active language, if it's a library
/// pattern. Code-only findings (iphone_backup, flow_type, …) return None, so
/// callers fall back to the raw id.
pub fn label_for(id: &str) -> Option<String> {
    all()
        .iter()
        .find(|p| p.id == id)
        .map(|p| p.label().to_string())
}

/// The provenance of a JSON-library pattern id: `Some(BuiltIn)` for a bundled
/// pattern, `Some(Community)` for one from `$DISKSAGE_HOME/patterns.json`. Code-only
/// bespoke findings (iphone_backup, apfs_snapshots, …) aren't in the JSON library,
/// so they return `None` — callers treat that as built-in, since they ship in the
/// binary too.
pub fn origin_for(id: &str) -> Option<Origin> {
    all().iter().find(|p| p.id == id).map(|p| p.origin)
}

fn expand(home: &Path, p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(p),
    }
}

/// Map a JSON severity to one of the known static severities.
fn severity(s: &str) -> &'static str {
    match s {
        "high" => "high",
        "medium" => "medium",
        "low" => "low",
        "safe" => "safe",
        _ => "info",
    }
}

fn compile(j: PatternJson, origin: Origin) -> Pattern {
    let mut paths = Vec::new();
    if let Some(p) = j.path {
        paths.push(p);
    }
    paths.extend(j.paths);
    Pattern {
        id: Box::leak(j.id.into_boxed_str()),
        severity: severity(&j.severity),
        threshold: (j.threshold_gib * GIB) as u64,
        origin,
        paths,
        label_en: j.label_en,
        label_ja: j.label_ja,
        action_en: j.action_en,
        action_ja: j.action_ja,
        recipe: j.recipe,
        keep_guide: j.keep_guide,
    }
}

fn parse(text: &str, origin: Origin) -> Vec<Pattern> {
    serde_json::from_str::<Vec<PatternJson>>(text)
        .unwrap_or_default()
        .into_iter()
        .map(|j| compile(j, origin))
        .collect()
}

fn user_file() -> Option<PathBuf> {
    let home = std::env::var_os("DISKSAGE_HOME")
        .map(PathBuf::from)
        .or_else(|| crate::util::home_dir().map(|h| h.join(".disksage")))?;
    let f = home.join("patterns.json");
    f.is_file().then_some(f)
}

/// All compiled patterns (built-in + any user extras), loaded once.
pub fn all() -> &'static [Pattern] {
    static CACHE: OnceLock<Vec<Pattern>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let mut list = parse(BUILTIN, Origin::BuiltIn);
            if let Some(f) = user_file() {
                if let Ok(txt) = std::fs::read_to_string(&f) {
                    list.extend(parse(&txt, Origin::Community));
                }
            }
            list
        })
        .as_slice()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_json_parses_and_has_expected_patterns() {
        let list = parse(BUILTIN, Origin::BuiltIn);
        assert!(list.len() >= 9, "expected the built-in patterns to load");
        let ids: Vec<&str> = list.iter().map(|p| p.id).collect();
        for id in [
            "ollama_models",
            "npm_cache",
            "pnpm_store",
            "coresimulator_devices",
        ] {
            assert!(ids.contains(&id), "missing built-in pattern: {id}");
        }
        // pnpm has mac/linux/windows candidate paths; thresholds convert to bytes.
        let pnpm = list.iter().find(|p| p.id == "pnpm_store").unwrap();
        assert_eq!(pnpm.paths.len(), 3);
        assert_eq!(pnpm.threshold, 5 * 1024 * 1024 * 1024);
        assert_eq!(pnpm.severity, "safe");
    }

    #[test]
    fn recipes_parse_and_resolve_when_present() {
        let list = parse(BUILTIN, Origin::BuiltIn);
        // npm_cache carries a full recipe with a cited source.
        let npm = list.iter().find(|p| p.id == "npm_cache").unwrap();
        let r = npm.recipe().expect("npm_cache has a recipe");
        assert!(!r.why_safe.is_empty());
        assert_eq!(r.reclaim.as_deref(), Some("npm cache clean --force"));
        assert!(r.source.as_deref().unwrap().starts_with("https://"));
        // xcode_derived_data has a partial recipe (no source / reclaim) — optional
        // fields must stay optional.
        let xc = list
            .iter()
            .find(|p| p.id == "xcode_derived_data")
            .unwrap()
            .recipe()
            .expect("xcode recipe");
        assert!(xc.source.is_none() && xc.reclaim.is_none());
        assert!(xc.caveat.is_some());
    }

    #[test]
    fn patterns_without_a_recipe_return_none() {
        // A pattern that declares no recipe must parse fine and yield None.
        let list = parse(BUILTIN, Origin::BuiltIn);
        let ollama = list.iter().find(|p| p.id == "ollama_models").unwrap();
        assert!(ollama.recipe().is_none());
    }

    #[test]
    fn keep_guides_parse_and_resolve_when_present() {
        // claude_vm is a don't-touch (info) pattern: it carries a keep_guide, not
        // a recipe, and cites the known-bug issue as its source.
        let list = parse(BUILTIN, Origin::BuiltIn);
        let vm = list.iter().find(|p| p.id == "claude_vm").unwrap();
        assert!(
            vm.recipe().is_none(),
            "a keep item must not be a delete recipe"
        );
        let g = vm.keep_guide().expect("claude_vm has a keep_guide");
        assert!(!g.why_keep.is_empty());
        assert!(g.risk.is_some(), "deleting it by hand has a stated risk");
        assert!(
            g.source.as_deref().unwrap().contains("65577"),
            "cites the known-bug issue"
        );
    }

    #[test]
    fn patterns_without_a_keep_guide_return_none() {
        // A delete-recipe pattern (npm_cache) carries no keep_guide.
        let list = parse(BUILTIN, Origin::BuiltIn);
        let npm = list.iter().find(|p| p.id == "npm_cache").unwrap();
        assert!(npm.keep_guide().is_none());
    }

    #[test]
    fn parsed_patterns_carry_their_origin() {
        // §8.1 provenance: a pattern remembers whether it is built-in or community.
        let builtin = parse(BUILTIN, Origin::BuiltIn);
        assert!(builtin.iter().all(|p| p.origin == Origin::BuiltIn));
        // A pattern parsed from a (simulated) user patterns.json is Community.
        let user = parse(
            r#"[{"id":"custom_tool","path":"~/.custom","threshold_gib":1,
                 "severity":"safe","label_en":"x","label_ja":"x",
                 "action_en":"y","action_ja":"y"}]"#,
            Origin::Community,
        );
        assert_eq!(user.len(), 1);
        assert_eq!(user[0].origin, Origin::Community);
    }

    #[test]
    fn cross_platform_patterns_carry_a_windows_candidate_path() {
        // Patterns whose macOS location differs from Windows must also list the
        // Windows (~/AppData/Local/...) path so detection works there too.
        let list = parse(BUILTIN, Origin::BuiltIn);
        for id in ["npm_cache", "pnpm_store", "android_sdk"] {
            let p = list.iter().find(|p| p.id == id).unwrap();
            assert!(
                p.paths.iter().any(|path| path.contains("AppData/Local")),
                "{id} is missing a Windows ~/AppData/Local candidate path"
            );
        }
        // Claude's workspace VM lives under AppData/Roaming on Windows (not Local),
        // so the quick scan would never see it with only the macOS path.
        let vm = list.iter().find(|p| p.id == "claude_vm").unwrap();
        assert!(
            vm.paths
                .iter()
                .any(|path| path.contains("AppData/Roaming/Claude")),
            "claude_vm is missing its Windows ~/AppData/Roaming/Claude candidate path"
        );
    }
}
