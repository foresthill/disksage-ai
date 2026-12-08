//! GET page handlers for the three "size" browsers, which all share one shape:
//! sizing is a slow `du`, so the request returns instantly — the ready page if the
//! result is already cached for this exact key, otherwise a loading page that
//! auto-refreshes until a background thread lands the result. Split out of
//! `routes.rs` to keep that router under the file-size limit; behaviour is unchanged
//! (same routes, same status codes, same background-compute discipline).

use tiny_http::Request;

use crate::lang::t;
use crate::routes::{html, not_found};
use crate::state::State;
use crate::util::percent_decode;
use crate::{breakdown, reports, triage};

/// Aggregate drill-down (node_modules / Library caches): sizing each sub-item is a
/// slow `du` walk, so it runs on a background thread. The GET returns instantly —
/// the ready picker if the items for this kind are cached, otherwise a loading page
/// that auto-refreshes until the background compute lands. (The POST side lives in
/// `actions::breakdown`.) This, plus per-request threads in `serve`, is what keeps
/// the page snappy and "back" working while the walk runs.
pub(crate) fn breakdown_page(req: Request, url: &str, state: &State) {
    let kind = match reports::query_param(url, "kind").and_then(breakdown::Kind::parse) {
        Some(k) => k,
        None => return not_found(req, "not found"),
    };
    // Cached for this kind? Otherwise ensure a background compute is running.
    let cached: Option<Vec<breakdown::Item>> = {
        let mut s = state.lock().unwrap();
        match &s.breakdown {
            Some((k, items)) if *k == kind => Some(items.clone()),
            _ => {
                if s.breakdown_running != Some(kind) {
                    s.breakdown_running = Some(kind);
                    let st = state.clone();
                    std::thread::spawn(move || {
                        let items = breakdown::items(kind);
                        let mut s = st.lock().unwrap();
                        s.breakdown = Some((kind, items));
                        s.breakdown_running = None;
                    });
                }
                None
            }
        }
    };
    let (body, refresh) = match cached {
        Some(items) => (breakdown::ready_page(kind, &items), false),
        None => (breakdown::loading_page(kind), true),
    };
    html(
        req,
        crate::page::shell("scan", t("Scan", "スキャン"), &body, refresh),
    );
}

/// Folder drill-down (size navigator): read-only and home-gated via the picker's
/// `resolve`. Sizing each child is a slow `du`, so — like the aggregate drill-down
/// and triage — the GET returns instantly: the sized list if it's cached for this
/// exact folder, otherwise a loading page that auto-refreshes until the background
/// compute lands. No POST side (this view never writes).
pub(crate) fn explore_page(req: Request, url: &str, state: &State) {
    let home = match crate::pick::home_root() {
        Some(h) => h,
        None => return not_found(req, "home not found"),
    };
    let dir = reports::query_param(url, "dir").map(percent_decode);
    let cur = crate::pick::resolve(dir.as_deref(), &home);
    // Cached for this exact folder? Otherwise ensure a background sizing is running.
    let cached: Option<Vec<crate::explore::Child>> = {
        let mut s = state.lock().unwrap();
        match &s.explore {
            Some((d, kids)) if *d == cur => Some(kids.clone()),
            _ => {
                if s.explore_running.as_deref() != Some(cur.as_path()) {
                    s.explore_running = Some(cur.clone());
                    let st = state.clone();
                    let dir = cur.clone();
                    std::thread::spawn(move || {
                        let kids = crate::explore::children_sized(&dir);
                        let mut s = st.lock().unwrap();
                        s.explore = Some((dir, kids));
                        s.explore_running = None;
                    });
                }
                None
            }
        }
    };
    let (body, refresh) = match cached {
        Some(kids) => (crate::explore::ready_page(&home, &cur, &kids), false),
        None => (crate::explore::loading_page(&home, &cur), true),
    };
    html(
        req,
        crate::page::shell("explore", t("Scan", "スキャン"), &body, refresh),
    );
}

/// Deterministic folder triage (e.g. ~/Downloads): same background-compute shape as
/// the drill-down — sizing each child is a slow `du`, so the GET returns instantly
/// (the ready picker if cached, else a loading page that auto-refreshes until the
/// background compute lands). The POST side lives in `actions::triage`.
pub(crate) fn triage_page(req: Request, url: &str, state: &State) {
    let target = match reports::query_param(url, "target")
        .map(percent_decode)
        .as_deref()
        .and_then(triage::Target::parse)
    {
        Some(x) => x,
        None => return not_found(req, "not found"),
    };
    let cached: Option<Vec<triage::Item>> = {
        let mut s = state.lock().unwrap();
        match &s.triage {
            Some((x, items)) if *x == target => Some(items.clone()),
            _ => {
                if s.triage_running.as_ref() != Some(&target) {
                    s.triage_running = Some(target.clone());
                    let st = state.clone();
                    let tg = target.clone();
                    std::thread::spawn(move || {
                        let items = triage::items(&tg);
                        let mut s = st.lock().unwrap();
                        s.triage = Some((tg, items));
                        s.triage_running = None;
                    });
                }
                None
            }
        }
    };
    let (body, refresh) = match cached {
        Some(items) => {
            // Build the ready page under the lock so it can borrow the opt-in AI
            // verdicts for this target (Analysis isn't Clone). Refresh while the AI
            // call is in flight so the verdicts appear when they land.
            let s = state.lock().unwrap();
            let ai_running = s.triage_ai_running.as_ref() == Some(&target);
            let ai = match &s.triage_ai {
                Some((tg, r)) if *tg == target => Some(r),
                _ => None,
            };
            (
                crate::triage_page::ready_page(&target, &items, ai, ai_running),
                ai_running,
            )
        }
        None => (crate::triage_page::loading_page(&target), true),
    };
    html(
        req,
        crate::page::shell("pick", t("Scan", "スキャン"), &body, refresh),
    );
}
