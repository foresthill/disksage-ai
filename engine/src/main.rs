// DiskSage engine CLI — a thin front-end over the `disksage_engine` library.
//
//   disksage-engine df   [--json]
//   disksage-engine scan [--json]
//
// The real logic lives in the library (df / scan / util / walk) so the desktop
// app can call it in-process too.

use disksage_engine::df::{self, Volume};
use disksage_engine::util::human;
use disksage_engine::{ai, ai_preview, audit, lang, mcp, scan, serve, snapshots};

/// `ai [--yes] [--ai-log]` — scan, show the masked metadata that WOULD be sent,
/// then (only with --yes and a BYOK key) send it to Claude and print per-finding
/// judgments. `--ai-log` (or DISKSAGE_AI_LOG=1) records the exact request,
/// response and masking table under `$DISKSAGE_HOME/ai-logs/<stamp>/`.
/// Write the "what would be sent" audit (request + masking table) without any
/// network call — free, no API key — so masking can be verified offline.
fn write_preview_audit(findings: &[scan::Finding]) {
    match audit::start() {
        Ok(a) => {
            let prompt = ai::build_prompt(findings, lang::is_ja(), std::env::consts::OS);
            let _ = a.write_request(&prompt);
            let _ = a.write_masking(findings);
            println!(
                "\n📝 Preview audit written (no send): {}",
                a.dir().display()
            );
            println!("   request.json = what would be sent · masking.tsv = real→masked paths");
        }
        Err(e) => eprintln!("DiskSage: could not write preview audit: {e}"),
    }
}

fn cmd_ai(yes: bool, ai_log: bool) {
    lang::init();
    let findings = scan::collect();
    if findings.is_empty() {
        println!("No findings to analyze.");
        return;
    }
    // Privacy preview: exactly the metadata that would leave the machine — paths,
    // descriptions AND the user's own notes, all masked. Built from the same
    // ai_preview::rows the request uses, so this is what the AI actually receives.
    println!("The following METADATA would be sent (file contents are NEVER sent):\n");
    for (i, r) in ai_preview::rows(&findings).iter().enumerate() {
        println!(
            "  [{i}] {} {} — {}",
            r.severity, r.masked_path, r.masked_desc
        );
        if let Some(note) = &r.masked_note {
            println!("       📝 note: {note}");
        }
        // Standing "keep this kind" decision (masked reason), sent as context too.
        if let Some(reason) = &r.masked_keep {
            if reason.is_empty() {
                println!("       ✋ keep this kind");
            } else {
                println!("       ✋ keep this kind: {reason}");
            }
        }
        // The pattern's deletion guide is sent too (built-in catalog text, no
        // personal data) — show it so the preview matches the payload.
        if let Some(rec) = disksage_engine::patterns::recipe_for(r.pattern_id) {
            let mut parts: Vec<String> = Vec::new();
            if !rec.why_safe.is_empty() {
                parts.push(rec.why_safe);
            }
            parts.extend(rec.reclaim);
            parts.extend(rec.caveat);
            parts.extend(rec.source);
            if !parts.is_empty() {
                println!("       📘 guide: {}", parts.join(" · "));
            }
        }
        // The pattern's "why keep this" guide for don't-touch items is sent too
        // (built-in catalog text, no personal data) — show it so the preview
        // matches the payload.
        if let Some(kg) = disksage_engine::patterns::keep_guide_for(r.pattern_id) {
            let mut parts: Vec<String> = Vec::new();
            if !kg.why_keep.is_empty() {
                parts.push(kg.why_keep);
            }
            parts.extend(kg.risk);
            parts.extend(kg.source);
            if !parts.is_empty() {
                println!("       📘 keep guide: {}", parts.join(" · "));
            }
        }
    }
    if !yes {
        // With --ai-log, write the audit (request + masking) WITHOUT sending —
        // free, no key — so masking can be confirmed offline.
        if audit::enabled(ai_log) {
            write_preview_audit(&findings);
        }
        println!("\nRe-run with --yes to send this to the AI for judgment (BYOK).");
        return;
    }
    println!("\nContacting the AI…");
    match ai::analyze_with_audit(&findings, lang::is_ja(), audit::enabled(ai_log)) {
        Ok(analysis) => {
            println!();
            for j in &analysis.judgments {
                println!(
                    "  [{}] {} ({}) — {}",
                    j.index, j.recommendation, j.confidence, j.reasoning
                );
            }
            if let Some(u) = &analysis.usage {
                print!(
                    "\n🪙 tokens: input {} / output {}",
                    u.input_tokens, u.output_tokens
                );
                match analysis.cost_usd {
                    Some(c) => println!(" · 💵 ${c:.4}"),
                    None => println!(),
                }
            }
        }
        Err(e) => {
            eprintln!("AI request failed: {e}");
            std::process::exit(1);
        }
    }
}

/// `drivescan` — whole-drive "where did it all go" via the NTFS MFT (Windows
/// only; needs administrator). Shows the biggest top-level items and files across
/// the entire system drive, not just the user profile.
fn cmd_drivescan() {
    use disksage_engine::drivescan::{scan_system_drive, DriveScanError};
    match scan_system_drive(25) {
        Ok(s) => {
            println!("## Whole-drive scan: {}", s.drive);
            println!("{} files · {} total\n", s.file_count, human(s.total_bytes));
            println!("### Biggest top-level items");
            for e in &s.folders {
                println!("- {:>10}  {}", human(e.bytes), e.name);
            }
            println!("\n### Biggest individual files");
            for (p, b) in &s.files {
                println!("- {:>10}  {}", human(*b), p);
            }
        }
        Err(DriveScanError::Unsupported) => {
            eprintln!("drivescan: the whole-drive MFT scan is Windows-only.");
            std::process::exit(2);
        }
        Err(DriveScanError::NeedsAdmin) => {
            eprintln!(
                "drivescan: access denied — run DiskSage as administrator to scan the whole drive."
            );
            std::process::exit(1);
        }
        Err(DriveScanError::Failed(m)) => {
            eprintln!("drivescan: {m}");
            std::process::exit(1);
        }
    }
}

fn cmd_df_human() {
    println!("## Current Disk Usage\n");
    for (total, members) in df::containers().iter().rev() {
        let free = members.iter().map(|m| m.avail).max().unwrap_or(0);
        let used = total.saturating_sub(free);
        let pct = if *total > 0 { used * 100 / total } else { 0 };
        let bar_len = 24u64;
        let fill = ((pct as f64) / 100.0 * bar_len as f64).round() as u64;
        let bar: String = "█".repeat(fill as usize) + &"░".repeat((bar_len - fill) as usize);
        println!("### {}", df::label_for(members));
        println!(
            "`{}`  used {} / {} ({}%) · free {}",
            bar,
            human(used),
            human(*total),
            pct,
            human(free)
        );
        if members.len() > 1 {
            println!("\n_Volumes below share this container's free space:_");
            let mut sorted: Vec<&Volume> = members.iter().collect();
            sorted.sort_by_key(|a| std::cmp::Reverse(a.used));
            for m in sorted {
                println!("- {} — {}", m.mount, human(m.used));
            }
        }
        println!();
    }
    match df::snapshot_count() {
        Some(0) => println!("Local snapshots: none"),
        Some(n) => println!(
            "Local snapshots: {n} — each one pins recently-deleted blocks, so free space can shrink on its own."
        ),
        None => println!("Local snapshots: n/a on this platform"),
    }
}

fn cmd_df_json() {
    // Deliberately dependency-free JSON so the PoC stays tiny; enough to diff.
    let mut items = String::new();
    for (total, members) in df::containers().iter().rev() {
        let free = members.iter().map(|m| m.avail).max().unwrap_or(0);
        let used = total.saturating_sub(free);
        let pct = if *total > 0 { used * 100 / total } else { 0 };
        if !items.is_empty() {
            items.push(',');
        }
        items.push_str(&format!(
            "{{\"label\":\"{}\",\"total\":{},\"used\":{},\"free\":{},\"pct\":{}}}",
            df::label_for(members).replace('"', "\\\""),
            total,
            used,
            free,
            pct
        ));
    }
    let snaps = match df::snapshot_count() {
        Some(n) => n.to_string(),
        None => "null".to_string(),
    };
    println!("{{\"containers\":[{items}],\"snapshots\":{snaps}}}");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    match args.first().map(String::as_str) {
        Some("df") => {
            if json {
                cmd_df_json();
            } else {
                cmd_df_human();
            }
        }
        Some("scan") => scan::run(json),
        Some("drivescan") => cmd_drivescan(),
        Some("snapshots") => snapshots::run(json),
        Some("ai") => cmd_ai(
            args.iter().any(|a| a == "--yes"),
            args.iter().any(|a| a == "--ai-log"),
        ),
        Some("mcp") => mcp::run(),
        Some("serve") => {
            let port = args
                .iter()
                .position(|a| a == "--port")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(8765);
            if let Err(e) = serve::run(port) {
                eprintln!("serve: {e}");
                std::process::exit(1);
            }
        }
        Some("--version") | Some("-v") => {
            println!("disksage-engine {}", env!("CARGO_PKG_VERSION"));
        }
        _ => {
            eprintln!(
                "disksage-engine (PoC)\n\nUsage:\n  disksage-engine df        [--json]\n  disksage-engine scan      [--json]\n  disksage-engine drivescan            (Windows, admin: whole-drive via NTFS MFT)\n  disksage-engine snapshots [--json]\n  disksage-engine ai        [--yes] [--ai-log]\n  disksage-engine serve     [--port N]\n  disksage-engine mcp                  (read-only MCP server over stdio)\n  disksage-engine --version\n\nDISKSAGE_AI_LOG=1 also enables the AI audit log ($DISKSAGE_HOME/ai-logs/)."
            );
            std::process::exit(2);
        }
    }
}
