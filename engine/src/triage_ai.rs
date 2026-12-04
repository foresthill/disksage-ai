//! The AI payload for folder triage — split out of `triage.rs` so the core logic
//! module stays under the size limit (mirroring the triage / triage_page split).
//!
//! It turns the triaged `Item`s into synthetic `Finding`s so the *entire* existing
//! AI pipeline is reused unchanged: masking via `ai_preview::finding_items`, the
//! `/ai-preview` transparency view, every backend, and audit logging. PRIVACY is the
//! whole point of keeping this in one place: filenames are never sent — see
//! `synthetic_findings`.

use crate::lang::t;
use crate::scan::Finding;
use crate::triage::{ext_of, Hint, Item};

/// Build the AI payload for the triage items as synthetic `Finding`s. PRIVACY: each
/// synthetic finding's `path` is the real item path — but `ai_preview::finding_items`
/// masks it, and the leaf (the filename) is a user-specific component, so it becomes
/// `<dirN>` and the real filename is NEVER sent. What the AI actually receives is
/// metadata only: the extension (non-personal), the size, the deterministic hint
/// (`heuristic_severity`), a type/ext/hint `description`, and the user's own note
/// (pulled by path, masked). Items keep their order so judgments line up with the
/// rendered rows by index.
pub fn synthetic_findings(items: &[Item], lang_ja: bool) -> Vec<Finding> {
    items
        .iter()
        .map(|it| {
            let ext = if it.is_dir {
                String::new()
            } else {
                ext_of(&it.name)
            };
            Finding {
                id: "triage_item",
                path: it.path.to_string_lossy().into_owned(),
                size: it.size,
                severity: it.hint.as_key(),
                description: hint_desc(it.hint, &ext, it.is_dir, lang_ja),
                action: String::new(),
            }
        })
        .collect()
}

/// A non-personal, metadata-only description for a triaged item: its type and
/// extension plus the deterministic hint's meaning. Contains no filename.
fn hint_desc(hint: Hint, ext: &str, is_dir: bool, ja: bool) -> String {
    let kind = if is_dir {
        if ja {
            "フォルダ".to_string()
        } else {
            "a folder".to_string()
        }
    } else if ext.is_empty() {
        if ja {
            "拡張子なしのファイル".to_string()
        } else {
            "a file (no extension)".to_string()
        }
    } else if ja {
        format!(".{ext} ファイル")
    } else {
        format!("a .{ext} file")
    };
    let meaning = match hint {
        Hint::Keep => t(
            "deterministic hint: keep — media/recording/creative, likely irreplaceable; prefer archiving to external over deleting",
            "決定論ヒント: 保全 — メディア/録音/制作物で再取得不可の可能性。削除より外付けへ退避を",
        ),
        Hint::Duplicate => t(
            "deterministic hint: duplicate — an archive whose unpacked folder exists nearby (likely a redundant copy)",
            "決定論ヒント: 重複候補 — 展開済みフォルダが隣にある書庫（冗長コピーの可能性）",
        ),
        Hint::Redownloadable => t(
            "deterministic hint: re-downloadable — an installer or a cloud/transfer-service export",
            "決定論ヒント: 再取得可 — インストーラ、またはクラウド/転送サービスの書き出し",
        ),
        Hint::Review => t(
            "deterministic hint: review — open it to decide",
            "決定論ヒント: 要確認 — 中身を見て判断",
        ),
    };
    if ja {
        format!("{kind}。{meaning}")
    } else {
        format!("{kind}. {meaning}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn synthetic_findings_never_leak_the_filename_to_the_ai_payload() {
        // A real filename with a personal name must be masked away entirely; only
        // the (non-personal) extension + hint reach the AI. This guards the privacy
        // choice: filenames are NOT sent.
        let items = vec![Item {
            path: PathBuf::from("/Users/someone/Downloads/TsukadaSan_MTG20261116.m4a"),
            name: "TsukadaSan_MTG20261116.m4a".to_string(),
            size: 1024,
            is_dir: false,
            hint: Hint::Keep,
        }];
        let f = synthetic_findings(&items, false);
        assert_eq!(f[0].severity, "keep");
        assert!(
            f[0].description.contains(".m4a"),
            "extension should be sent"
        );
        assert!(
            !f[0].description.contains("Tsukada"),
            "filename must not be in the description"
        );
        // The actual masking source used to build the AI request.
        let sent = serde_json::to_string(&crate::ai_preview::finding_items(&f)).expect("serialize");
        assert!(
            !sent.contains("Tsukada"),
            "filename must NOT reach the AI payload: {sent}"
        );
        assert!(sent.contains(".m4a"), "extension survives in the payload");
    }
}
