//! First-run welcome — DiskSage's promises, shown once up front.
//!
//! On the very first visit to the Scan page (before the user has dismissed it),
//! a short card states the core charter (never auto-delete, Trash-only, privacy,
//! your keys, open & accountable) and links to the full 🛡 Safety page. This is
//! the "show it on first launch" surface for the principles; the canonical text
//! lives in `docs/PRINCIPLES.md` and the full in-app version at `/safety`.
//!
//! "Seen it" is a single config flag (`welcomed=1`) in the shared
//! `$DISKSAGE_HOME/config`, set when the user clicks "Got it". No per-run state,
//! no tracking — just a one-time banner.

use crate::lang::t;

/// Whether to show the first-run welcome. Pure decision over the stored flag so it
/// unit-tests without touching the config file.
fn decide(welcomed_flag: &str) -> bool {
    welcomed_flag != "1"
}

/// True until the user has dismissed the welcome once.
pub fn should_show() -> bool {
    decide(&crate::settings::read_key("welcomed"))
}

/// Mark the welcome as seen (best-effort write to the shared config).
pub fn mark_seen() {
    crate::settings::write_key("welcomed", "1");
}

/// The first-run welcome card (prepended to the Scan page on first visit).
pub fn banner_html() -> String {
    let title = t("👋 Welcome to DiskSage", "👋 DiskSage へようこそ");
    let intro = t(
        "Before anything else, here's what DiskSage promises — and these are built \
         into the code, not just words:",
        "まず最初に、DiskSage のお約束です。これらは言葉だけでなくコードに\
         組み込まれています：",
    );
    let promises = [
        t(
            "🚫 <b>Never auto-deletes.</b> It only proposes — every deletion is your click.",
            "🚫 <b>自動削除しません。</b>提案するだけ。削除は必ずあなたのクリックです。",
        ),
        t(
            "🗑 <b>Trash, never <code>rm</code>.</b> Removed items stay recoverable.",
            "🗑 <b>ゴミ箱へ（<code>rm</code> しない）。</b>消したものは復元できます。",
        ),
        t(
            "🙈 <b>Privacy first.</b> AI judgment sends masked metadata only — never file contents.",
            "🙈 <b>プライバシー優先。</b>AI 判定はマスク済みメタデータのみ送信。中身は送りません。",
        ),
        t(
            "🔑 <b>Your keys, local models.</b> BYOK in the OS keychain, or Ollama / Claude Code.",
            "🔑 <b>あなたの鍵・ローカルモデル。</b>BYOK は OS キーチェーン、または Ollama / Claude Code。",
        ),
        t(
            "🧾 <b>Open & accountable.</b> Open source, and every deletion is logged.",
            "🧾 <b>オープンで追跡可能。</b>OSS で、すべての削除は記録されます。",
        ),
    ];
    let items: String = promises
        .iter()
        .map(|p| format!("<li style='margin:5px 0'>{p}</li>"))
        .collect();
    let read_more = t(
        "Read the full rules → <a href='/safety'>🛡 Safety</a>",
        "詳しいルールはこちら → <a href='/safety'>🛡 安全</a>",
    );
    let got_it = t("Got it", "分かりました");
    format!(
        "<div style='border:1px solid #b6e3ff;background:#ddf4ff;border-radius:10px;\
         padding:16px 18px;margin:4px 0 18px'>\
         <div style='font-weight:700;font-size:16px;margin-bottom:6px'>{title}</div>\
         <div style='font-size:13px;color:#1f2328;margin-bottom:6px;line-height:1.5'>{intro}</div>\
         <ul style='font-size:13px;color:#1f2328;line-height:1.5;margin:6px 0;padding-left:20px'>{items}</ul>\
         <div style='display:flex;align-items:center;gap:14px;flex-wrap:wrap;margin-top:10px'>\
         <form method='post' action='/welcome-dismiss' style='margin:0'>\
         <button type='submit' style='background:#1f883d;color:#fff;border:0;border-radius:8px;\
         padding:8px 18px;font-size:14px;cursor:pointer'>{got_it}</button></form>\
         <span style='font-size:13px;color:#57606a'>{read_more}</span></div></div>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decide_shows_until_flag_is_one() {
        assert!(decide(""), "unset → show");
        assert!(decide("0"), "anything but 1 → show");
        assert!(!decide("1"), "1 → dismissed, don't show");
    }

    #[test]
    fn banner_states_core_promises_and_links_to_safety() {
        let html = banner_html();
        // The two load-bearing guarantees, in whichever language is active.
        assert!(html.to_lowercase().contains("auto-delete") || html.contains("自動削除"));
        assert!(html.to_lowercase().contains("trash") || html.contains("ゴミ箱"));
        // Links to the full rules page, and offers a dismiss.
        assert!(html.contains("/safety"));
        assert!(html.contains("/welcome-dismiss"));
    }
}
