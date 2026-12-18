//! Shared page fragments for the served UI (kept out of serve.rs to stay under
//! the file-size guideline).

use crate::df;
use crate::lang::{is_ja, t};
use crate::util::{esc, human};

/// Add this class to a link whose navigation triggers slow server-side work
/// (e.g. the breakdown walk): a delegated handler in `shell` reveals the
/// full-page loading spinner on click, so there's instant feedback instead of a
/// dead ~10s wait. The spinner auto-hides when the next page paints (`pageshow`).
/// (A class + delegated handler, not an inline `onclick`, so the single quotes in
/// the JS don't collide with the single-quoted HTML attribute — that collision
/// silently broke the earlier inline version.)
pub const BUSY_LINK_CLASS: &str = "dsbusy";

/// Two-column workspace for the Scan page: the findings list on the left, the AI
/// assistant (judge button + token usage + follow-up chat) in a column on the
/// right, so you can read the list and ask about it side by side. Collapses to a
/// single stacked column on a narrow window. Emitted once, with the grid.
/// `min-width:0` lets the left column's long paths wrap instead of stretching it.
pub const SCAN_GRID_STYLE: &str = "<style>\
.ds-scan-grid{display:grid;grid-template-columns:minmax(0,1fr) 320px;gap:20px;align-items:start}\
.ds-scan-grid>*{min-width:0}\
.ds-col-ai>:first-child{margin-top:0}\
@media(max-width:900px){.ds-scan-grid{grid-template-columns:1fr}}</style>";

/// The left sidebar nav. `active` is the current section key (scan/reports/settings).
fn sidebar(active: &str) -> String {
    let item = |href: &str, icon: &str, label: &str, key: &str| {
        let bg = if key == active {
            "background:#30363d;"
        } else {
            ""
        };
        format!(
            "<a href='{href}' style='display:block;padding:10px 12px;border-radius:8px;\
             color:#fff;text-decoration:none;margin:2px 0;font-size:14px;{bg}'>{icon} {label}</a>"
        )
    };
    // A muted version line pinned to the bottom of the sidebar, so the running
    // version is visible on every page (Scan/Trend/Reports/Safety/Settings). The
    // desktop app exports its bundle version via DISKSAGE_VERSION; the dev CLI does
    // not, so there it's simply omitted (no misleading "0.0.1").
    let footer = match crate::update::current_version() {
        Some(v) => format!(
            "<div style='margin-top:auto;padding-top:14px;color:#8b949e;font-size:12px'>v{}</div>",
            esc(&v)
        ),
        None => String::new(),
    };
    format!(
        "<nav style='position:fixed;left:0;top:0;bottom:0;width:200px;background:#1f2328;\
         color:#fff;padding:18px 14px;box-sizing:border-box;z-index:20;overflow:auto;\
         display:flex;flex-direction:column'>\
         <div style='font-weight:700;font-size:17px;margin:2px 0 18px'>🩺 DiskSage</div>{}{}{}{}{}{}{}{}{}</nav>",
        item("/", "🔍", t("Scan", "スキャン"), "scan"),
        item("/pick", "📂", t("Folders", "フォルダ精査"), "pick"),
        item("/explore", "🧭", t("Drill-down", "掘り下げ"), "explore"),
        item("/trend", "📈", t("Trend", "推移"), "trend"),
        item("/reports", "📁", t("Reports", "レポート"), "reports"),
        item("/actions", "🧾", t("Deletion log", "削除ログ"), "actions"),
        item("/safety", "🛡", t("Safety", "安全"), "safety"),
        item("/settings", "⚙️", t("Settings", "設定"), "settings"),
        footer,
    )
}

/// The full HTML document: sidebar + a centered content card. `refresh` injects a
/// 2s meta-refresh (used while a scan/AI call is in flight).
pub fn shell(active: &str, title: &str, body: &str, refresh: bool) -> String {
    let meta = if refresh {
        "<meta http-equiv='refresh' content='2'>"
    } else {
        ""
    };
    format!(
        "<!doctype html><html lang='{lang}'><head><meta charset='utf-8'>{meta}\
         <meta name='viewport' content='width=device-width, initial-scale=1'>\
         <title>DiskSage — {title}</title>\
         <style>html{{background:#f6f8fa}}body{{padding-left:200px}}\
         .dsov{{position:fixed;top:0;right:0;bottom:0;left:200px;\
         background:rgba(246,248,250,.72);display:none;\
         align-items:center;justify-content:center;z-index:50}}\
         .dssp{{width:40px;height:40px;border:4px solid #d0d7de;border-top-color:#1a7f37;\
         border-radius:50%;animation:dsspin .8s linear infinite}}\
         @keyframes dsspin{{to{{transform:rotate(360deg)}}}}\
         @media(max-width:640px){{body{{padding-left:0}}.dsov{{left:0}}}}</style></head>\
         <body style='font-family:-apple-system,BlinkMacSystemFont,Helvetica,Arial,sans-serif;\
         margin:0;background:#f6f8fa;color:#1f2328'>{sidebar}\
         <div style='max-width:880px;margin:24px auto;background:#fff;border:1px solid #d0d7de;\
         border-radius:12px;padding:28px 32px'>{body}</div>\
         <div id='ds-busy' class='dsov'><div class='dssp'></div></div>\
         <script>addEventListener('pageshow',function(){{var o=document.getElementById('ds-busy');\
         if(o)o.style.display='none'}});\
         document.addEventListener('click',function(e){{\
         var busy=e.target.closest('.dsbusy');\
         if(busy){{var o=document.getElementById('ds-busy');if(o)o.style.display='flex';}}\
         var a=e.target.closest('.dsrev');\
         if(a){{e.preventDefault();fetch('/reveal',{{method:'POST',\
         headers:{{'Content-Type':'application/x-www-form-urlencoded'}},\
         body:'path='+encodeURIComponent(a.getAttribute('data-path'))}});}}}});</script>\
         </body></html>",
        lang = t("en", "ja"),
        sidebar = sidebar(active),
    )
}

/// A "new version available" banner, shown at the top of the Scan page when the
/// update check found a newer release.
///
/// Inside the desktop app it offers **Update now**, which POSTs `/check-update` to
/// run the in-app updater (download + install + restart) — the same flow as the
/// tray's "Check for Updates…", so the user never has to visit a download page. The
/// dev CLI has no updater, so it falls back to a link that opens the Releases page.
pub fn update_banner(tag: &str, _url: &str) -> String {
    banner_html(tag, crate::update::can_self_update())
}

/// The banner body, split out so both branches (in-app updater vs. Releases link)
/// are testable without the process-global trigger.
fn banner_html(tag: &str, self_update: bool) -> String {
    let tag = esc(tag);
    let msg = if is_ja() {
        format!("⬆️ 新しいバージョン {tag} が公開されています。")
    } else {
        format!("⬆️ A new version {tag} is available.")
    };
    // Plain-link button style (POST, not <a target=_blank>, which does nothing in
    // the Tauri webview). The engine never trusts a client-supplied URL.
    let link_btn = "background:none;border:0;color:#0969da;cursor:pointer;\
         font-weight:600;font-size:14px;text-decoration:underline;padding:0";
    let action = if self_update {
        // Primary: run the in-app updater (/check-update → app's own updater). A
        // muted secondary link still opens the release notes for anyone who wants
        // to read what changed before updating.
        let (update_now, notes) = if is_ja() {
            ("今すぐ更新", "リリースノート")
        } else {
            ("Update now", "Release notes")
        };
        format!(
            "<form method='post' action='/check-update' style='display:inline'>\
             <button type='submit' style='background:#0969da;border:0;color:#fff;cursor:pointer;\
             font-weight:600;font-size:13px;border-radius:6px;padding:5px 12px'>{update_now} →</button>\
             </form> \
             <form method='post' action='/open-update' style='display:inline;margin-left:8px'>\
             <button type='submit' style='{link_btn}'>{notes}</button></form>"
        )
    } else {
        // No in-app updater (dev CLI): just open the Releases page to download.
        let link = if is_ja() {
            "ダウンロード"
        } else {
            "Download"
        };
        format!(
            "<form method='post' action='/open-update' style='display:inline'>\
             <button type='submit' style='{link_btn}'>{link} →</button></form>"
        )
    };
    format!(
        "<div style='margin:0 0 16px;padding:12px 14px;background:#ddf4ff;border:1px solid #54aeff;\
         border-radius:8px;font-size:14px'>{msg} {action}</div>"
    )
}

/// Shown once after a delete: the items went to the Trash, so the free-space
/// number above won't go up until the Trash is emptied. Prevents the "I deleted
/// things but the disk bar didn't move" confusion.
pub fn trash_banner() -> String {
    let msg = t(
        "🗑 Moved to the Trash. The free-space figure below only goes up once you empty the Trash (Finder → Empty Trash) — items stay recoverable until then.",
        "🗑 ゴミ箱へ移動しました。下の空き容量が実際に増えるのは、ゴミ箱を空にした後です（Finder →「ゴミ箱を空にする」）。それまでは復元できます。",
    );
    format!(
        "<div style='margin:0 0 16px;padding:12px 14px;background:#dafbe1;border:1px solid #4ac26b;\
         border-radius:8px;font-size:14px'>{msg}</div>"
    )
}

/// The manual "run a quick scan again" button, shown next to the Findings
/// heading. Each quick scan records one free-space point for the /trend chart, so
/// this is how you get a second (and third…) point to draw a line — the Full-scan
/// button doesn't, it only digs into folders. POSTs to `/rescan`.
pub fn rescan_button() -> String {
    let label = t("🔄 Re-scan", "🔄 もう一度スキャン");
    let note = t(
        "Runs a quick scan again and records a free-space point for the Trend chart.",
        "クイックスキャンをやり直し、推移グラフ用の空き容量ポイントを1つ記録します。",
    );
    format!(
        "<form method='post' action='/rescan' style='margin:4px 0 14px'>\
         <button type='submit' style='background:#0969da;color:#fff;border:0;border-radius:8px;\
         padding:8px 16px;font-size:14px;cursor:pointer'>{label}</button>\
         <div style='color:#57606a;font-size:12px;margin-top:6px'>{note}</div></form>"
    )
}

/// A tiny poller that keeps the disk-usage bar live *without* reloading the whole
/// page or re-running a scan. It refetches only the overview fragment
/// (`/disk-usage`) every few seconds and swaps it into `#ds-overview`, so after
/// you empty the Trash or delete a big folder, the free-space figure actually
/// moves instead of sitting at the number it showed when the page first opened.
///
/// Only emitted on the idle Scan page: while a scan/AI/Full run is in flight the
/// page already meta-refreshes every 2s (which updates the bar too), so polling
/// then would just duplicate work. Skips the fetch when the tab is hidden, and
/// guards against stacking intervals across navigations.
pub fn overview_poll_script() -> &'static str {
    "<script>(function(){if(window.__dsOv)return;window.__dsOv=setInterval(function(){\
     if(document.hidden)return;fetch('/disk-usage').then(function(r){return r.ok?r.text():null;})\
     .then(function(h){if(h==null)return;var el=document.getElementById('ds-overview');\
     if(el)el.innerHTML=h;}).catch(function(){});},5000);})();</script>"
}

/// The disk-usage overview: one bar per APFS container + a snapshot warning.
pub fn overview_html() -> String {
    let heading = t(
        "<h2 style='font-size:16px;margin:6px 0 14px'>📊 Current Disk Usage</h2>",
        "<h2 style='font-size:16px;margin:6px 0 14px'>📊 現在のディスク使用量</h2>",
    );
    let mut parts = String::from(heading);
    for (total, members) in df::containers().iter().rev() {
        let free = members.iter().map(|m| m.avail).max().unwrap_or(0);
        let used = total.saturating_sub(free);
        let pct = if *total > 0 { used * 100 / total } else { 0 };
        let color = if pct >= 90 {
            "#d1242f"
        } else if pct >= 75 {
            "#bf8700"
        } else {
            "#1a7f37"
        };
        let raw = df::label_for(members);
        let label = if raw == "Startup disk" {
            t("Startup disk", "起動ディスク")
        } else {
            raw
        };
        parts.push_str(&format!(
            "<div style='margin:10px 0'><div style='font-weight:600'>{}</div>\
             <div style='display:flex;align-items:center;gap:10px'>\
             <span style='flex:1;height:12px;background:#e6e6e6;border-radius:6px;overflow:hidden'>\
             <span style='display:block;height:100%;width:{}%;background:{color}'></span></span>\
             <span style='white-space:nowrap;color:#57606a;font-size:13px'>{} / {} ({}%) · {} {}</span>\
             </div></div>",
            esc(label),
            pct.min(100),
            human(used),
            human(*total),
            pct,
            t("free", "空き"),
            human(free),
        ));
    }
    // Why free space is tight / "shrinks by itself": local APFS snapshots pin
    // recently-deleted blocks. Call out the OS-update snapshot specifically — it's
    // the hidden holder that releases itself once the macOS update completes.
    if let Some(s) = df::snapshots() {
        if s.total > 0 {
            let msg = if is_ja() {
                let mut m = format!(
                    "⚠️ 空きを握っている可能性: ローカルスナップショット <b>{}</b> 個。各スナップショットは削除済みブロックを保持するため、<b>何もしなくても空きが減る</b>主因になります。",
                    s.total
                );
                if s.os_update > 0 {
                    m.push_str(&format!(
                        " うち <b>{}</b> 個は OS アップデート準備用（<code>com.apple.os.update-*</code>）＝<b>更新を完了すると自動的に解放</b>されます（システム設定 → 一般 → ソフトウェアアップデート）。",
                        s.os_update
                    ));
                }
                m.push_str(" ファイルを消しても空きが戻らない時は、まず<b>ゴミ箱を空に</b>。");
                m
            } else {
                let mut m = format!(
                    "⚠️ What's holding your free space: <b>{}</b> local snapshot(s). Each pins recently-deleted blocks, so free space can <b>shrink on its own</b>.",
                    s.total
                );
                if s.os_update > 0 {
                    m.push_str(&format!(
                        " <b>{}</b> of them are macOS-update staging (<code>com.apple.os.update-*</code>) and <b>release automatically once the update finishes</b> (System Settings → General → Software Update).",
                        s.os_update
                    ));
                }
                m.push_str(" If deleting files doesn't free space, <b>empty the Trash</b> first.");
                m
            };
            parts.push_str(&format!(
                "<div style='margin-top:14px;padding:12px 14px;background:#fff8c5;border:1px solid \
                 #eac54f;border-radius:8px;font-size:13px;line-height:1.5'>{msg}</div>"
            ));
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_offers_in_app_update_when_available() {
        // Inside the app: the primary action runs the in-app updater, and the
        // release notes link is still there as a secondary.
        let h = banner_html("v0.1.32", true);
        assert!(h.contains("/check-update"));
        assert!(h.contains("Update now") || h.contains("今すぐ更新"));
        assert!(h.contains("/open-update")); // release notes secondary
        assert!(h.contains("v0.1.32"));
    }

    #[test]
    fn banner_falls_back_to_download_link_without_app() {
        // Dev CLI (no updater): a single link that opens the Releases page.
        let h = banner_html("v0.1.32", false);
        assert!(!h.contains("/check-update"));
        assert!(h.contains("/open-update"));
        assert!(h.contains("Download") || h.contains("ダウンロード"));
    }
}
