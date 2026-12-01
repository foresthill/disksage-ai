//! Signature-free update check: ask GitHub for the newest published release and,
//! if its tag is newer than the running app version, surface a "new version"
//! notice in the UI. There is **no** auto-download and **no** install — only a
//! link to the Releases page.
//!
//! Privacy: this sends nothing about the user. It is a plain unauthenticated GET
//! to the public Releases API, and it is gated by the `update_check` config key
//! (default on) so it can be turned off from Settings. It runs only inside the
//! packaged desktop app — the app exports `DISKSAGE_VERSION`; without it (e.g.
//! the `disksage-engine serve` dev CLI) the check is skipped, since only the app
//! knows which released version it is.

use std::sync::OnceLock;
use std::time::Duration;

/// The project repository the released installers come from.
const REPO: &str = "foresthill/disksage-ai";

/// A hook the desktop app installs at startup so the served "new version" banner
/// can start the **in-app updater** (the same flow as the tray's "Check for
/// Updates…": confirm → download → install → restart) instead of sending the user
/// to a download page.
///
/// Why a hook and not a direct call: the UI is served over HTTP on another origin
/// (127.0.0.1), so the page can't call Tauri's updater API directly. It POSTs
/// `/check-update`, and that calls this closure, which lives in the desktop crate
/// (it holds the `AppHandle`). The dev CLI (`disksage-engine serve`) never installs
/// it, so [`can_self_update`] is false there and the banner falls back to a link.
static UPDATE_TRIGGER: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Install the in-app updater trigger. Called once by the desktop app at startup.
pub fn set_update_trigger(f: impl Fn() + Send + Sync + 'static) {
    let _ = UPDATE_TRIGGER.set(Box::new(f));
}

/// Is an in-app updater available (i.e. are we running inside the desktop app)?
/// The banner uses this to choose an "update now" button over a download link.
pub fn can_self_update() -> bool {
    UPDATE_TRIGGER.get().is_some()
}

/// Fire the in-app updater if one is installed; returns whether it ran. The caller
/// falls back to opening the Releases page when this is false.
pub fn trigger() -> bool {
    match UPDATE_TRIGGER.get() {
        Some(f) => {
            f();
            true
        }
        None => false,
    }
}

/// A release newer than the one running.
#[derive(Clone)]
pub struct Latest {
    pub tag: String,
    pub url: String,
}

/// The running app version, or `None` when it is unknown (so no notice is shown).
/// The desktop app exports `DISKSAGE_VERSION` (its bundle version) before it
/// starts the server; the dev CLI does not, and gets no update notice.
pub fn current_version() -> Option<String> {
    std::env::var("DISKSAGE_VERSION")
        .ok()
        .filter(|s| !s.trim().is_empty())
}

/// Is the check turned on? Config key `update_check`, default on; only the exact
/// value `off` disables it.
pub fn enabled() -> bool {
    crate::settings::read_key("update_check") != "off"
}

/// Parse `v0.1.9` / `0.1.9-pre` / `1.2` into `(major, minor, patch)`; any part
/// that is missing or non-numeric counts as 0.
fn parse(tag: &str) -> (u64, u64, u64) {
    let s = tag.trim().trim_start_matches('v');
    let core = s.split(['-', '+']).next().unwrap_or(s);
    let mut it = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    )
}

/// Is `tag` strictly newer than `current`? Compared numerically, so `0.1.10`
/// beats `0.1.9` (a plain string compare would get that wrong).
fn is_newer(tag: &str, current: &str) -> bool {
    parse(tag) > parse(current)
}

/// Ask GitHub for the newest published release. Best-effort: offline, rate-limit,
/// non-2xx or parse failure all return `None`. Honors the `update_check` toggle
/// and only runs when the app version is known.
pub fn check() -> Option<Latest> {
    if !enabled() {
        return None;
    }
    let current = current_version()?;
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=10");
    // GitHub requires a User-Agent; without one it answers 403.
    let resp = ureq::get(&url)
        .set("user-agent", "disksage-update-check")
        .set("accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(6))
        .call()
        .ok()?;
    // Read as text + parse (ureq's into_json needs a feature we don't enable;
    // this mirrors ai.rs).
    let text = resp.into_string().ok()?;
    let body: serde_json::Value = serde_json::from_str(&text).ok()?;
    // Releases are returned newest-first; take the first published (non-draft)
    // one — our releases are pre-releases, which the `/latest` endpoint skips.
    let rel = body
        .as_array()?
        .iter()
        .find(|r| r.get("draft").and_then(|d| d.as_bool()) != Some(true))?;
    let tag = rel.get("tag_name")?.as_str()?.to_string();
    let link = rel
        .get("html_url")
        .and_then(|u| u.as_str())
        .unwrap_or("https://github.com/foresthill/disksage-ai/releases")
        .to_string();
    if is_newer(&tag, &current) {
        Some(Latest { tag, url: link })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_detection() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("0.1.10", "0.1.9")); // numeric, not string, compare
        assert!(!is_newer("v0.1.9", "0.1.9"));
        assert!(!is_newer("v0.1.8", "0.1.9"));
    }

    #[test]
    fn parse_strips_prefix_and_suffix() {
        assert_eq!(parse("v0.1.9"), (0, 1, 9));
        assert_eq!(parse("0.1.9-pre"), (0, 1, 9));
        assert_eq!(parse("1.2"), (1, 2, 0));
        assert_eq!(parse("garbage"), (0, 0, 0));
    }

    #[test]
    fn trigger_runs_the_installed_hook() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        // Default (nothing installed): no self-update, trigger is a no-op.
        assert!(!can_self_update());
        assert!(!trigger());
        // After install: available, and firing it runs the closure.
        let ran = Arc::new(AtomicBool::new(false));
        let r = ran.clone();
        set_update_trigger(move || r.store(true, Ordering::SeqCst));
        assert!(can_self_update());
        assert!(trigger());
        assert!(ran.load(Ordering::SeqCst));
    }
}
