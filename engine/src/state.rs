//! Shared server state for the in-process HTTP UI (`serve`).
//!
//! Split out of `serve.rs` so the request router (`routes.rs`) and the POST
//! action handlers (`actions.rs`) can share the state type and the background
//! scan trigger without one giant file. Behaviour is unchanged — this is purely
//! where the `ScanState` struct and `trigger_scan` live now.

use std::sync::{Arc, Mutex};
use std::thread;

use crate::ai::Analysis;
use crate::scan::{self, Finding};

/// Shared scan state: findings are computed off the request path so `/` stays
/// responsive while the (slow) directory walk runs. AI judgments are opt-in and
/// also computed off the request path (a network call).
#[derive(Default)]
pub(crate) struct ScanState {
    pub(crate) scanning: bool,
    pub(crate) findings: Option<Vec<Finding>>,
    pub(crate) ai: Option<Result<Analysis, String>>,
    pub(crate) ai_running: bool,
    pub(crate) deep: Option<crate::deep::DeepScan>,
    pub(crate) deep_running: bool,
    /// Whole-drive MFT scan (Windows, admin) — the "where did it all go" view when
    /// the pattern scan finds nothing on a full drive. Ok result or a typed error.
    pub(crate) drive: Option<Result<crate::drivescan::DriveScan, crate::drivescan::DriveScanError>>,
    pub(crate) drive_running: bool,
    /// Follow-up conversation about the current findings (reset on a new scan).
    pub(crate) chat: Vec<crate::chat::ChatTurn>,
    pub(crate) chat_running: bool,
    /// A newer release found by the background update check (None = up to date,
    /// check disabled, offline, or app version unknown).
    pub(crate) update: Option<crate::update::Latest>,
    /// Cached drill-down items for the aggregate findings (node_modules / caches).
    /// Computed off the request path — the per-item `du` walk is slow — so the
    /// `/breakdown` page returns instantly with a loading banner, then the sizes
    /// land on the next auto-refresh. Holds the kind it was computed for.
    pub(crate) breakdown: Option<(crate::breakdown::Kind, Vec<crate::breakdown::Item>)>,
    /// The kind currently being computed in the background (None = idle).
    pub(crate) breakdown_running: Option<crate::breakdown::Kind>,
    /// Cached deterministic folder triage (e.g. ~/Downloads): the immediate
    /// children, sized/typed/classified. Computed off the request path (sizing is a
    /// per-folder `du`) so `/triage` returns instantly with a loading banner. Holds
    /// the target it was computed for.
    pub(crate) triage: Option<(crate::triage::Target, Vec<crate::triage::Item>)>,
    /// The target currently being computed in the background (None = idle).
    pub(crate) triage_running: Option<crate::triage::Target>,
    /// Opt-in AI verdicts for the folder triage, keyed by the target they were
    /// computed for (so a verdict for one folder never shows on another). The AI
    /// sees metadata only (masked path, extension, size, hint, masked note) — never
    /// a raw filename. Cleared on a new scan and after a triage delete (indices
    /// would shift).
    pub(crate) triage_ai: Option<(crate::triage::Target, Result<crate::ai::Analysis, String>)>,
    /// The target whose AI triage is running in the background (None = idle).
    pub(crate) triage_ai_running: Option<crate::triage::Target>,
    /// Cached folder drill-down (size navigator): the sized immediate children of a
    /// home-gated directory. Computed off the request path (sizing is a per-child
    /// `du`) so `/explore` returns instantly with a loading banner. Keyed by the
    /// canonical directory the sizes were computed for.
    pub(crate) explore: Option<(std::path::PathBuf, Vec<crate::explore::Child>)>,
    /// The directory currently being sized in the background (None = idle).
    pub(crate) explore_running: Option<std::path::PathBuf>,
}

pub(crate) type State = Arc<Mutex<ScanState>>;

/// Kick off a scan in the background; `/` shows "scanning…" until it lands.
pub(crate) fn trigger_scan(state: State) {
    state.lock().unwrap().scanning = true;
    thread::spawn(move || {
        let found = scan::collect();
        // Save a snapshot so /reports has history even with no bash CLI present.
        if let Err(e) = crate::report::save(&found) {
            eprintln!("DiskSage: could not save report snapshot: {e}");
        }
        // Record one free-space point for the /trend chart, marked as a scan
        // point (a special moment, emphasised on the chart). Best-effort.
        crate::trend::record(true);
        let mut s = state.lock().unwrap();
        s.findings = Some(found);
        s.ai = None; // previous judgments were for the old findings/indices
        s.deep = None; // deep results were for the previous scan
        s.drive = None; // whole-drive scan was for the previous state
        s.drive_running = false;
        s.chat.clear(); // the conversation was about the previous findings
        s.chat_running = false;
        s.breakdown = None; // drill-down items may have changed (e.g. after a delete)
        s.triage = None; // folder-triage items may have changed too
        s.triage_ai = None; // AI verdicts were for the previous triage items
        s.explore = None; // drill-down sizes may be stale after a scan/delete
        s.scanning = false;
    });
}
