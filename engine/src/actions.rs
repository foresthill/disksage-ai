//! POST side-effect handlers for the in-process HTTP UI.
//!
//! Split out of `serve.rs`: each `pub(crate)` fn here is one route's handler,
//! called from `routes::handle`. They share the response helpers in `routes`
//! (`redirect`, `empty`) so the 303/204/403 shapes are identical to before.
//! Every handler that kicks off slow work (AI, chat, scans) still does so on a
//! background thread under the same state-locking discipline.

use std::collections::HashSet;
use std::thread;

use tiny_http::Request;

use crate::ai;
use crate::lang::is_ja;
use crate::routes::{empty, redirect};
use crate::settings;
use crate::state::{trigger_scan, State};
use crate::trash;
use crate::util::{percent_decode, percent_encode};

/// AI judgment (opt-in): run analyze() in the background on the current findings;
/// the page shows "asking…" then the per-finding verdicts.
pub(crate) fn ai(req: Request, state: &State) {
    let to_analyze = {
        let s = state.lock().unwrap();
        if s.ai_running {
            None
        } else {
            s.findings.clone()
        }
    };
    if let Some(found) = to_analyze {
        {
            let mut s = state.lock().unwrap();
            s.ai_running = true;
            s.ai = None;
        }
        let st = state.clone();
        thread::spawn(move || {
            let result = ai::analyze(&found, is_ja());
            let mut s = st.lock().unwrap();
            s.ai = Some(result);
            s.ai_running = false;
        });
    }
    redirect(req, "/");
}

/// Follow-up chat (opt-in): append the user's message, then answer it off the
/// request thread (a network / CLI call). The findings context is masked.
pub(crate) fn chat(mut req: Request, state: &State) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let msg = body
        .split('&')
        .find_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k == "msg").then(|| percent_decode(v))
        })
        .unwrap_or_default();
    let msg = msg.trim().to_string();
    let launch = {
        let mut s = state.lock().unwrap();
        if msg.is_empty() || s.chat_running || s.findings.is_none() {
            None
        } else {
            s.chat.push(crate::chat::ChatTurn {
                role: "user".into(),
                content: msg,
            });
            s.chat_running = true;
            Some((s.chat.clone(), s.findings.clone().unwrap()))
        }
    };
    if let Some((history, found)) = launch {
        let st = state.clone();
        let ja = is_ja();
        thread::spawn(move || {
            let reply = crate::chat::reply(&history, &found, ja, crate::audit::enabled(false));
            let content = crate::chat::format_reply(reply, ja);
            let mut s = st.lock().unwrap();
            s.chat.push(crate::chat::ChatTurn {
                role: "assistant".into(),
                content,
            });
            s.chat_running = false;
        });
    }
    redirect(req, "/");
}

/// Manual quick re-scan: re-run the quick scan (which records a /trend point via
/// trigger_scan → trend::record), then redirect to /. Guarded so a double-submit
/// doesn't stack scans. Same shape as /fullscan.
pub(crate) fn rescan(req: Request, state: &State) {
    let go = {
        let s = state.lock().unwrap();
        !s.scanning
    };
    if go {
        trigger_scan(state.clone());
    }
    redirect(req, "/");
}

/// Full ("じっくり") scan (opt-in): biggest folders + recently-grown files,
/// computed off the request thread because it walks all of $HOME.
pub(crate) fn fullscan(req: Request, state: &State) {
    let go = {
        let mut s = state.lock().unwrap();
        if s.deep_running {
            false
        } else {
            s.deep_running = true;
            s.deep = None;
            true
        }
    };
    if go {
        let st = state.clone();
        thread::spawn(move || {
            let result = crate::deep::run();
            let mut s = st.lock().unwrap();
            s.deep = Some(result);
            s.deep_running = false;
        });
    }
    redirect(req, "/");
}

/// Whole-drive MFT scan (Windows, admin). Runs off the request thread because it
/// reads the entire volume. Same guard shape as /fullscan.
pub(crate) fn drivescan(req: Request, state: &State) {
    let go = {
        let mut s = state.lock().unwrap();
        if s.drive_running {
            false
        } else {
            s.drive_running = true;
            s.drive = None;
            true
        }
    };
    if go {
        let st = state.clone();
        thread::spawn(move || {
            let result = crate::drivescan::scan_system_drive(25);
            let mut s = st.lock().unwrap();
            s.drive = Some(result);
            s.drive_running = false;
        });
    }
    redirect(req, "/");
}

/// Deleting: move whitelisted, currently-offered paths to the Trash.
pub(crate) fn delete(mut req: Request, state: &State) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let requested: Vec<String> = body
        .split('&')
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k == "del").then(|| percent_decode(v))
        })
        .collect();
    // Validate every requested path against the paths the server is *currently*
    // offering as deletable — never trust the client.
    let allowed: HashSet<String> = {
        let s = state.lock().unwrap();
        s.findings
            .as_ref()
            .map(|fs| {
                fs.iter()
                    .filter(|f| trash::is_deletable(f.id))
                    .map(|f| f.path.clone())
                    .collect()
            })
            .unwrap_or_default()
    };
    for p in &requested {
        if allowed.contains(p) {
            let _ = trash::to_trash_logged(&trash::expand_tilde(p));
        }
    }
    trigger_scan(state.clone()); // refresh findings after deletion
    redirect(req, "/?deleted=1");
}

/// Reveal a finding's path in the file manager. Read-only (opens a window), but
/// still validated: only a path the server is *currently* showing as a finding is
/// honoured, never an arbitrary path from the client.
pub(crate) fn reveal(mut req: Request, state: &State) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let requested = body.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == "path").then(|| percent_decode(v))
    });
    let known: bool = requested
        .as_ref()
        .map(|p| {
            let s = state.lock().unwrap();
            s.findings
                .as_ref()
                .map(|fs| fs.iter().any(|f| &f.path == p))
                .unwrap_or(false)
        })
        .unwrap_or(false);
    let code = if known {
        let _ = crate::reveal::reveal(&trash::expand_tilde(&requested.unwrap()));
        204
    } else {
        403
    };
    empty(req, code);
}

/// Open the new-version release page in the default browser. The URL is the one
/// the engine's own update check produced (never a client-supplied one), so a
/// cross-origin Tauri webview — where a plain target=_blank link does nothing —
/// still reaches the download page.
pub(crate) fn open_update(req: Request, state: &State) {
    let url = state.lock().unwrap().update.as_ref().map(|u| u.url.clone());
    if let Some(u) = url {
        let _ = crate::reveal::open_url(&u);
    }
    empty(req, 204);
}

/// Run the in-app updater — the same flow as the tray's "Check for Updates…"
/// (confirm → download → install → restart). The served page can't call Tauri IPC
/// (different origin), so it POSTs here and the desktop app, which installed the
/// trigger at startup, drives its own updater. If no trigger is installed (the dev
/// CLI has no app/updater), fall back to opening the Releases page so the banner
/// still does something useful. Returns 204 so the page stays put — the app shows
/// its own dialog over the window.
pub(crate) fn check_update(req: Request, state: &State) {
    if !crate::update::trigger() {
        let url = state.lock().unwrap().update.as_ref().map(|u| u.url.clone());
        if let Some(u) = url {
            let _ = crate::reveal::open_url(&u);
        }
    }
    empty(req, 204);
}

/// First-run welcome dismissed: remember it (config `welcomed=1`) so the banner
/// doesn't show again, then return to the Scan page.
pub(crate) fn welcome_dismiss(req: Request) {
    crate::welcome::mark_seen();
    redirect(req, "/");
}

/// Open the AI audit-log folder in the file manager. Fixed, app-owned path
/// (audit::logs_dir()); created if missing so the window isn't empty-404.
pub(crate) fn open_logs(req: Request) {
    let dir = crate::audit::logs_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = crate::reveal::open_folder(&dir);
    empty(req, 204);
}

/// Saving settings: language (→ config) or the AI key (→ OS keychain).
pub(crate) fn settings_save(mut req: Request, state: &State) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    // A language change regenerates findings: their text is baked at scan time,
    // so the current results stay in the old language until a rescan.
    if settings::handle_post(&body) {
        trigger_scan(state.clone());
    }
    redirect(req, "/settings?saved=1");
}

/// Aggregate drill-down POST: trash the selected sub-items (validated
/// structurally inside breakdown::handle_post, never trusting the posted path).
pub(crate) fn breakdown(mut req: Request, state: &State) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let loc = crate::breakdown::handle_post(&body); // parse + validate + trash
                                                    // The item set just changed (things moved to Trash); drop the cache so the
                                                    // redirect's GET recomputes fresh sizes in the background.
    state.lock().unwrap().breakdown = None;
    redirect(req, &loc);
}

/// Folder-triage POST: trash the selected items (validated structurally inside
/// `triage::handle_post` — direct child of the target folder AND a reclaimable
/// hint — never trusting the posted path). Drop the cache so the redirect's GET
/// recomputes fresh sizes in the background.
pub(crate) fn triage(mut req: Request, state: &State) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let loc = crate::triage::handle_post(&body);
    {
        let mut s = state.lock().unwrap();
        s.triage = None; // items changed; recompute on the redirect's GET
        s.triage_ai = None; // and the AI verdicts were for the old item indices
    }
    redirect(req, &loc);
}

/// Folder-triage AI (opt-in): judge the cached triage items off the request thread.
/// The AI sees metadata only (masked path, extension, size, hint, masked note) —
/// never a raw filename (see `triage_ai::synthetic_findings`). Guarded so a double
/// submit doesn't stack calls; verdicts are keyed by target.
pub(crate) fn triage_ai(mut req: Request, state: &State) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let target = body.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == "target").then(|| percent_decode(v))
    });
    let target = match target.as_deref().and_then(crate::triage::Target::parse) {
        Some(x) => x,
        None => return redirect(req, "/"),
    };
    // Judge the items already computed for this target (don't re-walk the folder).
    let items = {
        let s = state.lock().unwrap();
        match &s.triage {
            Some((tg, items)) if *tg == target => Some(items.clone()),
            _ => None,
        }
    };
    let loc = format!("/triage?target={}", percent_encode(&target.param()));
    let items = match items {
        Some(i) => i,
        // Items not cached yet — the triage GET will compute them; just go back.
        None => return redirect(req, &loc),
    };
    let go = {
        let mut s = state.lock().unwrap();
        if s.triage_ai_running.as_ref() == Some(&target) {
            false
        } else {
            s.triage_ai_running = Some(target.clone());
            s.triage_ai = None;
            true
        }
    };
    if go {
        let st = state.clone();
        let ja = is_ja();
        thread::spawn(move || {
            let findings = crate::triage_ai::synthetic_findings(&items, ja);
            let result = ai::analyze(&findings, ja);
            let mut s = st.lock().unwrap();
            s.triage_ai = Some((target, result));
            s.triage_ai_running = None;
        });
    }
    redirect(req, &loc);
}

/// Save / clear a per-finding note. Plain data keyed by the path string: notes
/// never touch the filesystem (so, unlike /delete and /reveal, no whitelist is
/// needed) and are not sent to the AI here — storage only.
pub(crate) fn note(mut req: Request) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let loc = crate::notes::handle_post(&body);
    redirect(req, &loc);
}

/// Record / remove a standing "keep this kind" decision. Plain data keyed by the
/// pattern id (a catalog key, not a path), authored only by the user here —
/// storage only; nothing is deleted or sent.
pub(crate) fn keep(mut req: Request) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let loc = crate::keep::handle_post(&body);
    redirect(req, &loc);
}
