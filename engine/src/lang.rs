//! UI language for the served pages. Resolved at serve startup with the same
//! precedence as the bash CLI (and re-resolvable at runtime — see `JA`), then a
//! tiny `t(en, ja)` picks strings.
//!
//! Scope note: this covers both the UI *chrome* (nav, headings, buttons,
//! settings) and the scan findings — finding labels/actions are translated via
//! the `_ja` fields in `patterns/builtin.json` (see `patterns.rs`) and the
//! `is_ja()` branches in `scan.rs` for the hand-written patterns. The one
//! remaining limit is that `t()` is a two-language (en/ja) helper, not an
//! id-keyed multi-locale catalog, so adding a third language is a larger step.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// The resolved language. An atomic (not a `OnceLock`) so a language change in
/// the settings UI takes effect immediately, without restarting the server —
/// the old startup-fixed behaviour was the "I switched to 日本語 but it stayed
/// English until restart" surprise.
static JA: AtomicBool = AtomicBool::new(false);

fn starts_ja(s: &str) -> bool {
    s.trim().to_lowercase().starts_with("ja")
}

/// Precedence: DISKSAGE_LANG env → config `lang=` → $LC_ALL/$LANG → the OS UI
/// locale (cross-platform) → English. The OS-locale step means a Japanese
/// Windows or Linux (not just macOS) auto-defaults to Japanese, instead of
/// surprising the user with English.
fn detect() -> bool {
    if let Ok(v) = std::env::var("DISKSAGE_LANG") {
        if !v.is_empty() {
            return starts_ja(&v);
        }
    }
    let cfg = crate::settings::read_lang();
    if !cfg.is_empty() {
        return starts_ja(&cfg);
    }
    for k in ["LC_ALL", "LANG"] {
        if let Ok(v) = std::env::var(k) {
            if !v.is_empty() {
                return starts_ja(&v);
            }
        }
    }
    // OS UI locale, e.g. "ja-JP" — works on macOS, Windows and Linux.
    if let Some(loc) = sys_locale::get_locale() {
        return starts_ja(&loc);
    }
    false
}

/// Resolve the language from env/config/locale (call at serve startup, and again
/// via `refresh` after the user changes the setting).
pub fn init() {
    JA.store(detect(), Ordering::Relaxed);
}

/// Re-resolve after a settings change so the new choice applies to the very next
/// request (no restart needed). If the language actually flipped, fire the menu
/// trigger so the desktop app can rebuild its native menu bar to match — the web
/// UI follows immediately, and this makes the native menu follow too (previously
/// it was fixed until restart).
pub fn refresh() {
    let before = JA.load(Ordering::Relaxed);
    init();
    if JA.load(Ordering::Relaxed) != before {
        notify_menu();
    }
}

/// A callback invoked when the resolved language *changes* at runtime (via
/// `refresh`). The desktop app registers one that rebuilds the native macOS menu
/// bar in the new language without a restart; the dev CLI never sets it, so the
/// notify is a no-op there. Set once (first caller wins).
type MenuTrigger = Box<dyn Fn() + Send + Sync>;
static MENU_TRIGGER: OnceLock<MenuTrigger> = OnceLock::new();

/// Register the language-change callback (see `MENU_TRIGGER`).
pub fn set_menu_trigger<F: Fn() + Send + Sync + 'static>(f: F) {
    let _ = MENU_TRIGGER.set(Box::new(f));
}

fn notify_menu() {
    if let Some(f) = MENU_TRIGGER.get() {
        f();
    }
}

pub fn is_ja() -> bool {
    JA.load(Ordering::Relaxed)
}

/// Pick the English or Japanese variant of a static string.
pub fn t(en: &'static str, ja: &'static str) -> &'static str {
    if is_ja() {
        ja
    } else {
        en
    }
}
