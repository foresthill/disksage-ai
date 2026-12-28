// Scan patterns — Rust port, starting with the OS-agnostic ones.
//
// This is where the bash `scan` engine begins moving to Rust. Two patterns to
// start, both just "measure a directory, compare to a threshold, emit a
// finding" — the core primitive every pattern shares:
//   - ollama_models        ~/.ollama/models   (> 10 GB)   — cross-platform
//   - node_modules_aggregate  ~/Development    (> 10 GB)   — cross-platform
//
// macOS-specific patterns (tmutil snapshots, iOS backups, CoreSimulator, …)
// come later, behind cfg gates, once this primitive is proven against bash.

use std::path::{Path, PathBuf};

use crate::lang::{is_ja, t};
use crate::util::{home_dir, human, json_escape};
use crate::walk::{
    cargo_target_total, dir_size, file_size, has_file_named, node_modules_total, tildify,
};

const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Clone)]
pub struct Finding {
    pub id: &'static str,
    pub path: String,
    pub size: u64,
    pub severity: &'static str,
    pub description: String,
    pub action: String,
}

/// Push a finding when `size` exceeds `threshold`. Keeps each pattern to one line.
#[allow(clippy::too_many_arguments)]
fn finding_if_over(
    f: &mut Vec<Finding>,
    path: PathBuf,
    size: u64,
    threshold: u64,
    id: &'static str,
    severity: &'static str,
    label: &str,
    action: &str,
) {
    if size > threshold {
        f.push(Finding {
            id,
            path: tildify(&path),
            size,
            severity,
            description: format!("{label}: {}", human(size)),
            action: action.into(),
        });
    }
}

/// iPhone backups (Apple's location + common third-party apps). A backup without
/// Manifest.db cannot be restored — flagged high. macOS paths; skipped elsewhere.
fn check_iphone_backup(f: &mut Vec<Finding>, home: &Path) {
    let appsup = home.join("Library/Application Support");
    let vendors: [(&str, PathBuf); 6] = [
        ("Apple", appsup.join("MobileSync/Backup")),
        ("iMobie", appsup.join("iMobie")),
        ("AnyTrans", appsup.join("AnyTrans")),
        ("3uTools", appsup.join("3uTools")),
        ("DearMob", appsup.join("DearMob")),
        ("iMazing", appsup.join("iMazing")),
    ];
    for (vendor, dir) in vendors {
        if !dir.is_dir() {
            continue;
        }
        let size = dir_size(&dir);
        if size <= GIB {
            continue; // ignore < 1 GB (empty shells / cache-only installs)
        }
        if has_file_named(&dir, "Manifest.db") {
            let desc = if is_ja() {
                format!("{vendor} iPhoneバックアップ: {}", human(size))
            } else {
                format!("{vendor} iPhone backup: {}", human(size))
            };
            f.push(Finding {
                id: "iphone_backup",
                path: tildify(&dir),
                size,
                severity: "medium",
                description: desc,
                action: t(
                    "If you no longer need this device backup, delete it (archive to an external drive first if unsure).",
                    "このデバイスのバックアップが不要なら削除（不安なら先に外付けへ退避）。",
                ).into(),
            });
        } else {
            let desc = if is_ja() {
                format!(
                    "{vendor} iPhoneバックアップ: {} — Manifest.db 無し・復元できない可能性大",
                    human(size)
                )
            } else {
                format!(
                    "{vendor} iPhone backup: {} — no Manifest.db, likely NOT restorable",
                    human(size)
                )
            };
            f.push(Finding {
                id: "iphone_backup",
                path: tildify(&dir),
                size,
                severity: "high",
                description: desc,
                action: t(
                    "A backup without Manifest.db can't be restored. Verify in the app; if orphaned, delete it to reclaim space.",
                    "Manifest.db が無いバックアップは復元不可。アプリで確認し、孤児なら削除して容量を回収。",
                ).into(),
            });
        }
    }
}

/// APFS local snapshots (Time Machine keeps deleted files alive). macOS only.
#[cfg(target_os = "macos")]
fn check_apfs_snapshots(f: &mut Vec<Finding>) {
    let out = match std::process::Command::new("tmutil")
        .args(["listlocalsnapshots", "/"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return,
    };
    let n = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains("com.apple.TimeMachine"))
        .count();
    if n > 3 {
        let desc = if is_ja() {
            format!("APFS ローカルスナップショット {n} 個（削除済みファイルを生かし続けます）")
        } else {
            format!("APFS local snapshots: {n} present (each keeps recently-deleted files alive)")
        };
        f.push(Finding {
            id: "apfs_snapshots",
            path: "/".into(),
            size: 0,
            severity: "high",
            description: desc,
            action: t(
                "List with 'tmutil listlocalsnapshots /'; delete an old one with 'sudo tmutil deletelocalsnapshots <date>'.",
                "'tmutil listlocalsnapshots /' で一覧、'sudo tmutil deletelocalsnapshots <日付>' で古いものを削除。",
            ).into(),
        });
    }
}
#[cfg(not(target_os = "macos"))]
fn check_apfs_snapshots(_f: &mut Vec<Finding>) {}

/// macOS swap + sleepimage under /private/var/vm. macOS only.
#[cfg(target_os = "macos")]
fn check_vm_swap(f: &mut Vec<Finding>) {
    let vmdir = Path::new("/private/var/vm");
    if !vmdir.is_dir() {
        return;
    }
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(vmdir) {
        for e in entries.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("swapfile") || name == "sleepimage" {
                total += file_size(&e.path());
            }
        }
    }
    if total > 5 * GIB {
        let desc = if is_ja() {
            format!("macOS スワップ + sleepimage: {}", human(total))
        } else {
            format!("macOS swap + sleepimage: {}", human(total))
        };
        f.push(Finding {
            id: "vm_swap",
            path: "/private/var/vm".into(),
            size: total,
            severity: "medium",
            description: desc,
            action: t(
                "A reboot resets swap (sleepimage returns). If chronic, more RAM is the real fix.",
                "再起動でスワップは解消（sleepimage は戻ります）。慢性的ならメモリ増設が本筋。",
            )
            .into(),
        });
    }
}
#[cfg(not(target_os = "macos"))]
fn check_vm_swap(_f: &mut Vec<Finding>) {}

pub fn collect() -> Vec<Finding> {
    let mut f = Vec::new();
    let home = match home_dir() {
        Some(h) => h,
        None => return f,
    };

    // --- Data-driven patterns (patterns/builtin.json + user extras) -------
    // The simple "a directory over a size threshold" rules. Bespoke patterns
    // (node_modules aggregate, Docker.raw, iPhone backup, snapshots, swap,
    // Electron caches) stay as code below.
    for pat in crate::patterns::all() {
        if let Some(dir) = pat.first_existing_dir(&home) {
            let size = dir_size(&dir);
            if size > pat.threshold {
                f.push(Finding {
                    id: pat.id,
                    path: tildify(&dir),
                    size,
                    severity: pat.severity,
                    description: format!("{}: {}", pat.label(), human(size)),
                    action: pat.action().to_string(),
                });
            }
        }
    }

    // node_modules is an aggregate walk rather than one directory.
    let dev = home.join("Development");
    if dev.is_dir() {
        let size = node_modules_total(&dev);
        finding_if_over(
            &mut f, dev, size, 10 * GIB, "node_modules_aggregate", "low",
            t("node_modules under ~/Development total", "~/Development 配下の node_modules 合計"),
            t(
                "For finished projects: 'rm -rf node_modules' (reinstall anytime with your package manager).",
                "終わったプロジェクトは 'rm -rf node_modules'（パッケージマネージャでいつでも再インストール可）。",
            ),
        );
    }

    // cargo target/ — the dev-persona blind spot: build output that regrows every
    // few days. Aggregate walk like node_modules; each target/ is regenerable by
    // `cargo build`, so the drill-down can Trash or directly reclaim individual ones.
    let targets = home.join("Development");
    if targets.is_dir() {
        let size = cargo_target_total(&targets);
        finding_if_over(
            &mut f, targets, size, 5 * GIB, "cargo_target_aggregate", "low",
            t("cargo target/ build output under ~/Development total", "~/Development 配下の cargo target/（ビルド出力）合計"),
            t(
                "For finished projects: 'cargo clean' or delete the target/ dir (rebuilt by 'cargo build' anytime).",
                "終わったプロジェクトは 'cargo clean' か target/ を削除（'cargo build' でいつでも再生成）。",
            ),
        );
    }

    // Docker.raw — a single VM disk file that never auto-shrinks.
    let docker = home.join("Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw");
    if docker.exists() {
        let size = file_size(&docker);
        finding_if_over(
            &mut f, docker, size, 10 * GIB, "docker_raw", "medium",
            t("Docker.raw VM disk", "Docker.raw VMディスク"),
            t(
                "Docker Desktop → Troubleshoot → Clean/Purge, or 'docker system prune -a --volumes'.",
                "Docker Desktop → Troubleshoot → Clean/Purge、または 'docker system prune -a --volumes'。",
            ),
        );
    }

    // --- Patterns with bespoke logic --------------------------------------
    check_iphone_backup(&mut f, &home); // Manifest.db corruption check
    check_apfs_snapshots(&mut f); // tmutil (macOS)
    check_vm_swap(&mut f); // /private/var/vm (macOS)
    check_electron_cache(&mut f, &home); // per-app Cache/Code Cache/GPUCache
    check_app_support_data(&mut f, &home); // whole per-app folders that grew huge

    f
}

/// Electron apps' Cache / Code Cache / GPUCache under ~/Library/Application
/// Support/<app>, summed per app (safe to clear; the app path itself is kept, so
/// this is report-only — not in the one-click delete whitelist).
fn check_electron_cache(f: &mut Vec<Finding>, home: &Path) {
    let appsup = home.join("Library/Application Support");
    let rd = match std::fs::read_dir(&appsup) {
        Ok(r) => r,
        Err(_) => return,
    };
    for e in rd.flatten() {
        let d = e.path();
        if !d.is_dir() {
            continue;
        }
        let mut total = 0u64;
        for cache in ["Cache", "Code Cache", "GPUCache"] {
            let cdir = d.join(cache);
            if cdir.is_dir() {
                total += dir_size(&cdir);
            }
        }
        if total > 500 * 1024 * 1024 {
            let app = d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let desc = if is_ja() {
                format!("{app} の Electron キャッシュ: {}", human(total))
            } else {
                format!("{app} Electron caches: {}", human(total))
            };
            f.push(Finding {
                id: "electron_cache",
                path: tildify(&d),
                size: total,
                severity: "safe",
                description: desc,
                action: t(
                    "Quit the app, then delete its Cache / Code Cache / GPUCache folders.",
                    "アプリを終了し、その Cache / Code Cache / GPUCache フォルダを削除。",
                )
                .into(),
            });
        }
    }
}

/// Whole per-app folders under ~/Library/Application Support/<app> that have
/// grown large (> 5 GiB). Some apps quietly pile up many GB of *user data* here
/// — recordings, local models, exports (VoiceInk's transcripts were ~19 GB and
/// slipped past every other pattern). We can't tell your data from the app's
/// working files, so this is `info` / report-only: never in the delete
/// whitelist, and the advice is "open it to see what's inside, back up media,
/// don't just delete". Apps already covered by a dedicated pattern (Claude VM,
/// iPhone-backup vendors) are skipped so nothing is double-reported. macOS path;
/// absent elsewhere (read_dir fails → skipped).
fn check_app_support_data(f: &mut Vec<Finding>, home: &Path) {
    f.extend(app_support_findings(
        &home.join("Library/Application Support"),
        5 * GIB,
    ));
}

/// The size/exclusion logic of [`check_app_support_data`], split out so it can be
/// tested with a tiny threshold against a throwaway tree.
fn app_support_findings(appsup: &Path, threshold: u64) -> Vec<Finding> {
    // Already surfaced by claude_vm / check_iphone_backup — don't count twice.
    const COVERED: &[&str] = &[
        "Claude",
        "MobileSync",
        "iMobie",
        "AnyTrans",
        "3uTools",
        "DearMob",
        "iMazing",
    ];
    let mut out = Vec::new();
    let rd = match std::fs::read_dir(appsup) {
        Ok(r) => r,
        Err(_) => return out,
    };
    for e in rd.flatten() {
        let d = e.path();
        if !d.is_dir() {
            continue;
        }
        let app = d
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if COVERED.iter().any(|c| c.eq_ignore_ascii_case(&app)) {
            continue;
        }
        let total = dir_size(&d);
        if total <= threshold {
            continue;
        }
        let desc = if is_ja() {
            format!("{app} のアプリデータ: {}", human(total))
        } else {
            format!("{app} app data: {}", human(total))
        };
        out.push(Finding {
            id: "app_support_data",
            path: tildify(&d),
            size: total,
            severity: "info",
            description: desc,
            action: t(
                "This app keeps a lot of data here. It may be files you created (recordings, exports, models) or the app's own working data — open the folder to see what's inside before touching anything, and move media to an external drive rather than deleting it.",
                "このアプリはここに大量のデータを置いています。あなたが作ったファイル（録音・書き出し・モデル）かもしれませんし、アプリ自身の作業用データかもしれません。何かに手を付ける前に中身を開いて確認し、写真・動画などは削除せず外付けドライブへ退避してください。",
            )
            .into(),
        });
    }
    out
}

pub fn run(json: bool) {
    let findings = collect();
    if json {
        let mut items = String::new();
        for f in &findings {
            if !items.is_empty() {
                items.push(',');
            }
            items.push_str(&format!(
                "{{\"id\":\"{}\",\"path\":\"{}\",\"size\":{},\"severity\":\"{}\",\"description\":\"{}\",\"action\":\"{}\"}}",
                f.id,
                json_escape(&f.path),
                f.size,
                f.severity,
                json_escape(&f.description),
                json_escape(&f.action),
            ));
        }
        println!("{{\"findings\":[{items}]}}");
        return;
    }

    println!("## Findings\n");
    if findings.is_empty() {
        println!("✅ All clear — nothing is over the size threshold.");
        return;
    }
    for f in &findings {
        println!("- [{}] {}", f.severity, f.description);
        println!("  path: {}", f.path);
        println!("  size: {}", human(f.size));
        println!("  action: {}\n", f.action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_support_data_fires_over_threshold_skips_covered_and_small() {
        // Throwaway "Application Support" tree:
        //   VoiceInk/blob.bin   100 KB  → should fire (big user-data app)
        //   Claude/blob.bin     100 KB  → excluded (claude_vm covers it)
        //   Tiny/ (empty)         0 B   → below threshold, no finding
        let base = std::env::temp_dir().join(format!("disksage-appsup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for app in ["VoiceInk", "Claude"] {
            let d = base.join(app);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("blob.bin"), vec![0u8; 100_000]).unwrap();
        }
        std::fs::create_dir_all(base.join("Tiny")).unwrap();

        // 1 KB threshold: the 100 KB apps clear it, the empty one does not.
        let found = app_support_findings(&base, 1024);

        assert_eq!(found.len(), 1, "only the non-excluded, over-threshold app");
        let f = &found[0];
        assert_eq!(f.id, "app_support_data");
        assert_eq!(f.severity, "info"); // report-only, never auto-deletable
        assert!(f.path.contains("VoiceInk"));
        assert!(
            !found.iter().any(|f| f.path.contains("Claude")),
            "Claude is covered by claude_vm and must be skipped here"
        );
        assert!(
            !found.iter().any(|f| f.path.contains("Tiny")),
            "an app under the threshold must not fire"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn app_support_data_handles_missing_dir() {
        // No Application Support dir (e.g. Windows/Linux) → no findings, no panic.
        let missing = std::env::temp_dir().join("disksage-appsup-nope-does-not-exist");
        assert!(app_support_findings(&missing, 1).is_empty());
    }
}
