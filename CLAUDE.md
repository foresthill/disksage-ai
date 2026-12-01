# CLAUDE.md — DiskSage Project Context

> このファイルは、Claude Code がこのプロジェクトを継続開発する際の**引き継ぎ文書**です。
> ディレクトリを開いたら最初に読んでください。

---

## プロジェクト概要

**DiskSage** は、AI が提案する容量管理 CLI / アプリ。macOS・Linux (将来 Windows) 対応の OSS プロジェクト。

**3行サマリー：**
- 既存ツール（CleanMyMac 等）は「勝手に消す」か「サイズを見せるだけ」で、中間がない
- DiskSage は「AI 判定」×「提案方式（絶対に自動削除しない）」×「OSS」
- コアは Bash CLI (v0.1)、将来 Rust + Tauri GUI 化（Phase 3+）

詳しくは `docs/企画書.md` を参照。

---

## プロジェクトの誕生経緯

2026年4月20日、作者が Mac（460GB SSD）の空き容量がまた 0 近くになった問題を Claude と一緒に解剖した一日の産物。

- iMobie の **39GB 孤児化した自分の iPhone バックアップ**（Manifest.db 不在で復元不能）を発見
- VM ボリューム 22.6GB（スワップ、要再起動）
- /Library に 53GB（ホーム外の見えない占有）
- Ollama モデル、Claude Code VM、Docker.raw、電子アプリキャッシュ...

**「既存ツールはどれもこの診断をしてくれなかった」** という悔しさがプロダクトの原点。

---

## 現在のステータス（v0.1.0 MVP）

### 完成しているもの

- `disksage` — Bash CLI（Python 3 以外の依存なし）
  - `scan` — 10パターンの肥大箇所を検出、Markdown レポート生成
  - `scan --ai` — Claude API による文脈判定（BYOK、メタデータのみ送信）✅ v0.2 実装済み
  - `scan --quick` — flow-type パスをスキップ（TCC ダイアログ回避）
  - `serve` — ローカルWeb UI ✅（`disksage serve`：スキャン→`127.0.0.1:8765` でHTML配信→ブラウザ自動オープン、「再スキャン」ボタン=POST `/rescan`。Python標準ライブラリのみ・localhost限定。`cmd_serve` 内に http.server。GUI化(v0.4 Tauri)前の B1ステップ。`--ai` は非対話のため `--yes` 必須。初回/再スキャンは通常スキャン同等の時間（node_modules 大の環境で ~30s）。i18n対応＝ツールバーは DS_LANG で「再スキャン/Re-scan」）
    - **削除UI ✅**（「ぽちぽち削除」）：findings をチェック→POST `/delete`→**ゴミ箱へ移動（osascript、復元可・`rm`不使用）**→自動再スキャン。サーバは `<stamp>.findings.tsv` サイドカー（`DISKSAGE_SERVE=1` 時に `cmd_scan` が出力）の**ホワイトリスト照合**＝任意パス削除を防止。ワンクリック対象は `DELETABLE`＝iphone_backup/ollama_models/xcode_derived_data/coresimulator_caches/coresimulator_devices/ios_devicesupport（パス＝消す対象そのもの）。除外：electron_cache（パスがアプリ本体）・docker_raw（稼働中危険）・node_modules_aggregate（~/Development 誤爆）・apfs_snapshots/vm_swap。severity≠safe は赤⚠＋二重確認。全消しボタンは無し（設計原則：自動削除しない・ユーザー承認・ゴミ箱経由 に準拠）
  - `scan --html` — 自己完結HTMLレポート ✅（深刻度カラーカード・AIバッジ・ディスク使用量バー。外部依存なし・オフラインで開ける。`render_html` 内 Python、i18n対応。GUI化(v0.4)前の低コスト視覚化ステップ）。flow-type は `cmd_scan` で一度だけ計算し md/html で共有
  - レポート i18n ✅：日本語レポート全文対応。`t()`/`t_lookup()` + `CATALOG_EN`/`CATALOG_JA`（bash 3.2 互換、連想配列不使用）。見出し・各パターン説明/Action・Next Steps・AI判定欄・フッタを翻訳。CLI/help は英語のまま。日本語以外の言語コードは AI reasoning のみ翻訳し、雛形は英語フォールバック
  - **言語解決の強化 ✅（`config`＋macOSロケール自動判定）**：`ai_lang()` の優先順位を **①`DISKSAGE_LANG` env → ②config `lang=` → ③`$LC_ALL`/`$LANG` → ④macOS `AppleLocale`(defaults) → ⑤en** に。**バグ修正**: 従来は `$LANG` 未設定（GUI/serve 起動時は空が普通）だと英語に落ちていた＝日本人ユーザーが英語レポートになる問題。macOS は `AppleLocale=ja_JP` を持つのでそこから自動で `ja` に。ユーザーが明示選択できる **`disksage config lang ja`**（`$DISKSAGE_HOME/config` に key=value 保存、`ds_config_get`/`ds_config_set`/`cmd_config`）も追加。config はクロスプラットフォーム、AppleLocale は mac 限定 fallback（他OSは③まで）。実機検証：$LANG未設定でも ja 自動／config で上書き／env が最優先、を確認
  - `snapshot` — ディスク使用量記録
  - `trend` — 時系列表示
  - `reports` — 保存済みレポート一覧（時刻・`[html]`印）。各スキャンは `~/.disksage/scans/<stamp>.md`/`.html`/`.findings.tsv` として蓄積＝時系列の"断面"
  - `top [N]` — home 配下の**大きいフォルダ順**（DaisyDisk/Google Drive的）。`du -shx` で $HOME直下＋Library各subdir＋主要隠しキャッシュを集計しサイズ順表示。`cmd_top`。読み取り専用。**高速化済み**：各ルートを**並列 du**（temp file 分離→cat→sort）＝実機 ~23秒（旧: 逐次で120秒超タイムアウト）
  - `df`（別名 `usage`）— **スキャンなしの即・空き容量**（`cmd_df`）。`render_disk_usage` を再利用しコンテナ単位の「X% full」＋**ローカルスナップショット数**を表示。スナップショット>0 なら「削除済みブロックを保持＝何もしなくても空きが減る主因」と説明（`com.apple.os.update-*` は OS更新完了で自動消滅、と明記）。i18n対応。ユーザーの「df -h / の機能ないの？」＋「みるみる減る」現象への回答。実機で OS更新の準備スナップショット3個が空きを握り→解放で ~12GB 戻る挙動を実測確認（＝この現象は連続漏れでなくOS更新準備の"波"）
  - flow-type に**メディア退避アドバイス ✅**：「最近増えたファイル」の各行を拡張子で判定し、写真/動画/音声/制作ファイル（mov/mp4/heic/jpg/png/wav/logicx/psd/als 等）に `← 外付けへ退避` マーク＋フッタ注記「キャッシュは削除OK・でも写真/動画/制作ファイルは二度と戻せない→USB/外付けへコピーしてから削除」。md は `render_flow_type_section`（bash 3.2互換の `tr`+case 判定）、HTML は `render_html` 内 python `endswith(MEDIA_EXT)`＋黄色バナー。VMディスク(rootfs.img)等の非メディアは無印。カタログ `flow_archive`/`flow_media_note`。ユーザー指摘「キャッシュは削除でいいが写真・動画は退避 or 削除のアドバイスを」への対応
- スキャン高速化 ✅：flow-type(`find_flow_type_files`) は `node_modules`/`.git`/`Caches`/`.cache` を **-prune** して探索（実機 120秒超→66秒）。それらは集計パターンで別途検出済＝除外で高速化かつ blob 誤検出も解消。`top` は並列 du 化（→23秒）。実利用で判明した「勝手に増える」正体は Claude VM img(rootfs.img 10GB)・Zoom録画等＝flow-type が正しく拾う
- pattern check 並列化 ✅：`cmd_scan` の check_* を**バックグラウンド並列実行**（各 `$cdir/<name>` に出力→`wait`→cat）。library_caches(33GBの du)等が重く逐次だと --quick でも ~46秒かかっていたのを **~22秒**に短縮。wall-time≈最遅チェック。desktop の初回ロード遅延を解消するため導入
  - `help` / `version`
- 検出パターン追記 ✅：`library_caches`（~/Library/Caches 集計 >5GB・safe）/ `user_cache`（~/.cache 集計 >5GB・safe）。実利用診断で判明した「最大の犯人＝キャッシュ33G/18G」を今まで見逃していたのを塞いだ（`electron_cache` はアプリ個別のみで集計を拾えていなかった）。action は tool純正clean（brew cleanup / yarn cache clean / uv cache clean）と `disksage top` へ誘導。削除UI(DELETABLE)には**未追加**（コンテナ丸ごと削除は大ハンマー・稼働アプリ影響のため report のみ）
- 検出パターン追記 ✅（npm/pnpm キャッシュ）：`npm_cache`（`~/.npm/_cacache` >5GB・safe・action `npm cache clean --force`）/ `pnpm_store`（mac `~/Library/pnpm/store`・linux `~/.local/share/pnpm/store` >5GB・safe・action `pnpm store prune`）。**動機**：実利用の棚卸しで `~/.npm/_cacache` が **15GB**（起動ディスク最大の回収先）だったのに従来スキャンが見逃していた＝`user_cache` は `~/.cache` しか見ず `~/.npm` を拾えていなかった穴を塞いだ。bash（`check_npm_cache`/`check_pnpm_store`＋i18n catalog desc/act_npmcache/pnpmstore）と Rust engine（`scan.rs` の `dir_pattern`・pnpm は mac/linux パス fallback）の**両方に parity 追加**。npm はダウンロードキャッシュ＝プロジェクトの node_modules に無影響と明記、pnpm は共有ストアのため prune（全削除しない）と明記。削除UI(DELETABLE)には**未追加**（clean/prune はツール純正コマンドが適切・コンテナ丸ごとゴミ箱移動は不適）。**検証**：bash は throwaway copy で pnpm 閾値を1GBに下げ実データ1.9GB を JA/EN 両方で検出→レポート描画を実測。Rust は build/clippy/test(9件) green＝同一 `dir_pattern` 実績プリミティブ（live 検出は npm 削除済・pnpm<5GB のため未発火＝正しい挙動）。**残（任意）**：yarn berry global cache、Windows の npm(`%LocalAppData%/npm-cache`)/pnpm(`%LOCALAPPDATA%/pnpm`) パス
- serve UX刷新 ✅（progressive + 左サイドバー + レポート履歴画面）：serve は**ポート即bind＋スキャンをバックグラウンド**（`trigger_scan`/`scan_state`）。レポート未完成の間は `overview_page()`＝ディスク使用量バー（`disk_usage_html`）＋「スキャン中」＋2秒自動リフレッシュ→完了で findings に自動切替（`scan_state.active` 中は report にも meta refresh 注入）。全ページに**左サイドバー**（`sidebar()`：🔍スキャン=`/` / 📁レポート=`/reports` / **⚙️設定=`/settings`**、`SHIFT_STYLE` で本文200px右寄せ）。`/reports`=`reports_page()` 履歴一覧画面（クリックで `/?report=<stamp>`）。/rescan・/delete も `trigger_scan()` で非ブロッキング化。ESET的ダッシュボード志向の第一歩。ユーザーUX指摘「初回22秒待ちで離脱／履歴を画面で見たい」への対応
- **定点観測（推移の定期サンプリング）✅（2026-11-21・engine）**：`/trend` は従来「スキャン時のみ1点記録」だったのを、**アプリ常駐中に定期サンプリング**するよう拡張。`serve::run` の `sampler_loop`（60秒tick・経過が間隔に達したら `trend::record(false)` を記録・config を毎tick再読込で Settings 変更が再起動不要で反映・off は待機のみ）。`trend::record(scan: bool)` に拡張＝TSV 4列目 `kind`（scan/auto）、レガシー3列行は後方互換で scan 扱い。チャートは **スキャン点を橙の◆マーカー＋凡例**で特別表示（ユーザー要望「スキャン時は特別なタイミングとして分かりやすく」）。**間隔と保持期間を分離**（ユーザー指摘「分数を変えると期間も変わるの？」＝旧500点上限だと 30分→約10日/1時間→約20日と連動していた）：`interval_minutes()`＝解像度（Off/15/30/60分・既定30）、`retention_days()`＝遡れる長さ（7/21/30/365日/無期限・**2026-11-23 に既定を無期限へ変更**。旧既定は21日＝「21日間ルール」。詳細は次項）。`record()` は**年齢ベース剪定**（保持日数より古い点を落とす・ts parse 失敗は保持）＋安全上限 `MAX_POINTS=100_000`（1行~30B＝無期限でも数MB）。Settings に「📈 推移の記録」節＝間隔ラジオ＋保持ラジオ＋**動的ヒント**（`trend_hint()`＝「≈ N点を保持（M分ごと × D日分）」で連動を可視化）。記録は「時刻＋free/totalバイト数」のみ（ファイル名/パス無し・ローカル保存）＝プライバシー不変。**実機検証**（throwaway HOME・port8799）：既定30/21＝「≈1008点」/60・365＝「≈8760点」/off＝「定期記録オフ」/ /trend に scan◆（レガシー+明示scanで2個＝正しい）。ユニット4件追加（後方互換・kind解析・不正行drop・ts解析）＝engine計37件 pass・clippy/fmt クリーン。**制約（正直）**：アプリ終了中は記録されない（常駐前提・透明性重視で launchd 常駐は未採用）／定期tickの実発火は15分+待ちのため live 未観測（loop ロジックは単純＋parse はユニット検証済）
- **定点観測の容量見積り＋無期限を既定化＋チャート軽量化 ✅（2026-11-23・engine・PR #131）**：ユーザー要望「通常は無期限にしたい・どれだけ容量を食うか目安が欲しい」への対応。**①Settings に容量見積り**＝`trend_hint()` が点数だけでなく**ディスク概算サイズ**も表示（`trend::BYTES_PER_POINT=56`＝1行 `YYYY-MM-DD HH:MM:SS\t<free>\t<total>\t<kind>\n` の実測~53B を切り上げ）。実機検証：30分×21日＝「≈1008点・約55.1KB」／15分×無期限＝「上限10万点・最大約5.3MB・約1041日で到達」。**②既定を無期限に変更**（旧既定は21日＝「21日間ルール」）：`retention_days()` の `"" | "forever" => None`、Settings ラジオ既定も `forever`。根拠＝**無期限でも生涯上限5.3MB**（`MAX_POINTS=100_000`×56B）で極小。**日次レートは既定30分で約2.6KB/日・15分でも約5.3KB/日**（5.3MB は「1日あたり」ではなく生涯の上限＝約2.85年で到達）。**③チャートのダウンサンプル**（`PLOT_CAP=800`）：従来 `svg_chart` は全点描画＝無期限で10万点に育つと巨大・潰れた SVG に。長い時は間引くが**◆スキャン点と最新点は必ず保持**（`downsample()`・`Point` に `derive(Clone)`）。ユニット2件追加（上限内に収めつつ◆/最新保持・上限未満は無変換）＝engine計45件 pass・clippy/fmt クリーン。**既知残債**：`settings.rs` 616行（>500・pre-existing／本変更は既存関数に ~8行）
- **Windows フルドライブスキャン ✅（#128・Phase A・2026-11-22／v0.1.25 同梱）**：「C: が 94% なのに検出ゼロ」の根治。quick スキャンは `~`（ユーザープロファイル）の中しか見ないため、ディスクの大半（`C:\Windows`/`Program Files`/`pagefile.sys`/WinSxS）がプロファイル外で不可視だった。解決＝Everything(voidtools) と同じく **NTFS の `$MFT` を1パスで読み**全ファイルを集計。`engine/src/drivescan.rs`（集計 `Aggregator`/`first_component` は**クロスプラットフォーム＝mac でユニットテスト**）＋`#[cfg(windows)]` `scan_system_drive`＝**`ntfs-reader` crate**（`Volume::new(r"\\.\C:")`→`Mft`→`files()`）。UI は `drivescan_ui.rs`（Scan 画面に「🔎 ドライブ全体をスキャン」ボタン＝Windows でのみ表示・結果レンダラは OS 非依存でテスト可能）、serve は `/drivescan` POST を背景スレッド実行。**管理者権限が必要**（生ボリューム読取り）＝無い時は `NeedsAdmin` を返し「管理者で実行」案内（勝手に何もしない原則維持）・読み取り専用・メタデータのみ（privacy 不変）。`ntfs-reader` は `[target.'cfg(windows)'.dependencies]`＝mac/Linux は pull しない。**⚠️ 検証の正直な範囲**：私（mac）は Windows 専用コードをビルドできない。**`ci.yml` の `engine-windows` ジョブ（build+clippy on windows-latest）が唯一の Windows コンパイル検証**。**実機ランタイム（管理者で C: 全体スキャン）はリリース後に Windows 実機で要確認（未検証）**。Phase B（将来）＝MFT の全ファイルで**既存パターンをドライブ全体に適用**（pagefile/hiberfil/WinSxS・`C:\…` 絶対パス対応）、Phase C＝USN journal で「最近増えたもの」検知
- **Windows quick（通常）スキャンの拡充 ✅（#125・v0.1.25 同梱）**：フルスキャンだけでなく**通常スキャンも Windows で「ある程度」見える**ように、`patterns/builtin.json` に Windows の store/cache パスを追記＝`npm_cache`(`~/AppData/Local/npm-cache/_cacache`)・`pnpm_store`(`~/AppData/Local/pnpm/store`)・`android_sdk`(`~/AppData/Local/Android/Sdk`)。**コード変更ゼロ**（JSON のみ＝#67 外出しの成果）。加えて `~/.ollama/models`・`~/.cache`・`~/Downloads`・`~/.gradle`・`~/.android/avd` 等の**クロスプラットフォーム `~/…` パターンは元々 Windows プロファイル配下で検出**される（patterns.rs の `~` 展開）。**正直な残課題**：mac ほど網羅していない（`~/Library/…` 相当の Windows 固有パスが未整備）。候補＝`%LOCALAPPDATA%\Temp`、ブラウザキャッシュ、Docker Desktop の WSL vhdx、`%LOCALAPPDATA%\Microsoft\Windows\INetCache` 等（公式パス確認後に追加）。※#125/#128 とも**このリリース作業セッションより前の別 PR で実装済**＝私がこのセッションで quick スキャンを追加で直したわけではない（マージ＋リリースを実施）
- **v0.1.25 正式リリース（GA・publish 済）✅（2026-11-23）**：#128（ドライブ全体スキャン）＋#124（定点観測サンプラー）を同梱。タグ `v0.1.25` → desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux）→**14 成果物＋`latest.json`**。**draft→publish（`--draft=false --latest`）**でユーザーが公開。**自動更新エンドポイント `releases/latest/download/latest.json` が HTTP 302（到達）を実測**＝旧版への更新配信が開通。**定点観測が v0.1.24 で動かなかった原因（git で確定）**：v0.1.24（c8a2e11・#121）は**サンプラー #124（87b4c84）より前**＝リリース済みバイナリに定期サンプラーが**そもそも入っていなかった**（スキャン時の1点しか記録しない）。コードのバグではなくバージョンの問題。v0.1.25 で解消（常駐中 30分ごと `/trend` に自動記録）。**要実機確認（未検証）**：旧→新の実**自動更新**（トレイ「Check for Updates…」）／Windows 管理者起動でのフルドライブスキャン実ランタイム
- **v0.1.26 正式リリース（GA・publish 済）✅（2026-11-23）**：#130（王道フォルダ pictures/videos/music/documents/applications＋Docker WSL2 data）＋#131（定点観測＝無期限既定・容量目安・チャート軽量化）＋#132（保存レポート→一覧の導線）を同梱。#133 で bump 0.1.25→0.1.26→タグ `v0.1.26` → desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux）→**14 成果物＋`latest.json`**→**draft→publish（`--draft=false --latest`）**で公開。**動作確認済**：Release `isDraft=false`/`isPrerelease=false`／GitHub API `latest`=**v0.1.26**／自動更新エンドポイント `releases/latest/download/latest.json` が **HTTP 200**（＝v0.1.25 ユーザーへの配信が開通）。**要実機確認（未検証）**：旧（v0.1.25）→v0.1.26 の実**自動更新**往復（トレイ「Check for Updates…」）＝署名・latest.json・endpoint 200 の部品は検証済みだが実 DL→インストール→再起動は未検証／Windows 管理者起動でのフルドライブスキャン実ランタイム
- **v0.1.27 正式リリース（GA・publish 済）✅（2026-11-27）**：#140（メモの AI 連携＝pull 型・マスク同梱）＋#141（`/ai-preview` から各 finding のメモ編集リンク＝送信前 redact 導線）＋#142（AI 接続ピルの role 別色分け＝provider 青/model 灰/state ランプ色/endpoint モノ）＋#143（プレビューからメモ編集→保存後プレビューに戻る `from=preview`）＋#144（読み取り専用 `snapshots` MCP ツール）を同梱。#145 で bump 0.1.26→0.1.27→タグ `v0.1.27` → desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux）→**14 成果物＋`latest.json`**→**draft→publish（`--draft=false --latest`）**で公開。**動作確認済**：build run `success`／Release `isDraft=false`/`isPrerelease=false`／GitHub API `releases/latest`=**v0.1.27**／自動更新エンドポイント `releases/latest/download/latest.json` が **HTTP 200**・`latest.json` の version=0.1.27・darwin/windows/linux 全プラットフォーム。**要実機確認（未検証）**：旧（v0.1.26）→v0.1.27 の実**自動更新**往復（トレイ「Check for Updates…」／署名・latest.json・endpoint 200 の部品は検証済だが実 DL→インストール→再起動は未検証）／Windows 管理者起動でのフルドライブスキャン実ランタイム。**備考**：推移グラフのホバー吹き出し（#146）は本リリース後に作成＝**v0.1.27 には未同梱**（次リリース予定）
- **v0.1.28 正式リリース（GA・publish 済）✅（2026-11-27）**：#146（推移グラフのホバー吹き出し＝各点に透明ヒット円、ホバーで正確な空き容量＋時刻、scan 点は ◆、SVG 内描画でレスポンシブ追従、`textContent` のみで XSS 安全、i18n JA/EN）を同梱。#148 で bump 0.1.27→0.1.28→タグ `v0.1.28` → desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux）→**14 成果物＋`latest.json`**→**draft→publish（`--draft=false --latest`）**で公開。**動作確認済**：build run `success`／Release `isDraft=false`/`isPrerelease=false`／GitHub API `releases/latest`=**v0.1.28**／自動更新エンドポイント `releases/latest/download/latest.json` が **HTTP 200**・`latest.json` version=0.1.28・13 プラットフォーム。**要実機確認（未検証・毎回同じ）**：旧（v0.1.27）→v0.1.28 の実**自動更新**往復／Windows 管理者フルドライブスキャン実ランタイム
- **v0.1.33 正式リリース（GA・publish 済）✅（2026-12-01）**：#165（**更新バナー→アプリ内updater（案B・Rust ブリッジ）**＝「新しいバージョンが公開されています」バナーを、従来の**ダウンロードページ誘導**から、アプリ内では「**今すぐ更新**」＝トレイ「アップデートを確認」と同じ in-app updater[確認→DL→インストール→再起動]に流す。ユーザー要望「ダウンロードページに飛ばされたくない・アップデートを確認フローに流したい」への対応。**なぜブリッジか**＝serve UI は `127.0.0.1:8765`＝バンドル外オリジンでページから Tauri IPC を直接呼べない[Tauri は API をデフォルトでバンドルコードのみに開く]。**案A[remote capabilities で localhost に updater/restart 権限付与]は Tauri 公式が "use this feature very carefully" と注意喚起のため不採用**[出典: https://v2.tauri.app/security/capabilities/]。**案B採用**＝ページは `/check-update` に POST→engine が desktop 起動時登録の trigger を呼ぶ→desktop が既存 `check_update(handle,true)`[トレイと同一]を実行。ページは IPC に触れず**新セキュリティ面ゼロ**・既存 `/reveal`・`/open-update` と同型。CLI 単体[trigger 未登録]は従来のダウンロードリンクにフォールバック。`update.rs`[`set_update_trigger`/`can_self_update`/`trigger` の OnceLock フック]・`page.rs`[`banner_html(tag,self_update)` で分岐＝アプリ内は「今すぐ更新」+「リリースノート」、CLI は「ダウンロード」]・`actions.rs`+`routes.rs`[POST `/check-update`→trigger or fallback→204]・`desktop/lib.rs`[setup で trigger 登録]。engine 80件 pass[+3]・clippy/fmt クリーン・**desktop `cargo check` クリーン**[CI は desktop を建てない＝タグビルド前にローカル check で検証]・CLI で `/check-update`→204 ライブ確認）。#167 で bump 0.1.32→0.1.33→タグ `v0.1.33` → desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux・今回は macOS ランナー取得も一発）→**14 成果物＋`latest.json`**→**draft→publish（`--draft=false --latest`）**で公開。**動作確認済**：build run `success`／Release `isDraft=false`/`isPrerelease=false`／GitHub API `releases/latest`=**v0.1.33**／自動更新エンドポイント `releases/latest/download/latest.json` が **HTTP 200**・`latest.json` version=0.1.33・13 プラットフォーム。**要実機確認（未検証・毎回同じ）**：旧（v0.1.32）→v0.1.33 の実**自動更新**往復（＝今回のバナー「今すぐ更新」フローの実挙動含む・部品は既存トレイフロー）／Windows 管理者フルドライブスキャン実ランタイム。**次（任意）**：推移グラフの期間別増減（直近1週間/1ヶ月）
- **v0.1.32 正式リリース（GA・publish 済）✅（2026-12-01）**：#163（**§5 /safety に per-finding provenance 一覧**＝設計 §5 後半「現在の findings について各アドバイスの出どころ」。/safety の read-only ガードレール表示（#150）に「**各検出項目のアドバイスの出どころ**」節を追加＝finding ごとに出どころチップ[🏛 built-in / 🌐 community＝§8.1 の検出／📘 guide＝Layer1 削除ガイド有無／📝 your note・✋ keep＝Layer2 個人]。AI(🧠)は opt-in・per-session のため**チップにせず intro で説明のみ**＝/safety を決定論的ソースの read-only な絵に保つ。`provenance.rs`＝pill スタイルを `pill()` に共通化＋`advice_chips(id,has_note,has_keep)`[レイヤーラベルの唯一の置き場・Scan カード/ai-preview/safety で一貫・per-user ストアに触れず caller が1回ロード]。`safety.rs`＝`safety_html(Option<&[Finding]>)`・`provenance_section` が notes/keep を1回ロードし行描画・空時はスキャン誘導。`routes.rs`＝/safety が state の findings を渡す[/ai-preview と同型]。read-only・新データモデル無し・削除無し。engine 77件 pass[+3]・clippy/fmt クリーン。実機 e2e[throwaway DISKSAGE_HOME＋community patterns.json＋seed した note/keep]＝built-in=🏛／community finding=🌐 community 📝 your note ✋ keep を EN/JA 両方で確認・ブラウザ目視[チップがインライン描画]。📘 は unit 検証[実機は recipe 付きパターンが閾値未満で未発火]。既知軽微＝safety.rs 380行[>300 soft・<500 hard・単一責務ゆえ分割せず]）。#164 で bump 0.1.31→0.1.32→タグ `v0.1.32` → desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux）→**14 成果物＋`latest.json`**→**draft→publish（`--draft=false --latest`）**で公開。**動作確認済**：build run `success`[※初回は macOS arm64 ランナーが GitHub 側キャパ不足で未取得→`gh run rerun --failed` で再実行し取得・成功＝コード問題ではない]／Release `isDraft=false`/`isPrerelease=false`／GitHub API `releases/latest`=**v0.1.32**／自動更新エンドポイント `releases/latest/download/latest.json` が **HTTP 200**・`latest.json` version=0.1.32・13 プラットフォーム。**要実機確認（未検証・毎回同じ）**：旧（v0.1.31）→v0.1.32 の実**自動更新**往復／Windows 管理者フルドライブスキャン実ランタイム。**次（任意・PR 進行中）**：#165 更新バナー→アプリ内updater（案B・Rust ブリッジ）、推移グラフの期間別増減
- **v0.1.31 正式リリース（GA・publish 済）✅（2026-12-01）**：#160（**§8.1 検出 provenance タグ**＝各 finding に「検出そのものの出どころ」を小さなピルで表示。note(📝)/keep(✋)/AI(🧠)/guide(📘) は既にアイコンで出どころが読めるので、**唯一欠けていた「検出の出どころ」**＝同梱 builtin か `$DISKSAGE_HOME/patterns.json`（ユーザー/コミュニティ追加）かを `🏛 built-in`／`🌐 community` ピル[title で説明・i18n JA/EN]で可視化。`patterns.rs` に `Origin`[BuiltIn/Community] を parse→compile で伝搬＋`origin_for(id)`[コード専用 bespoke=iphone_backup 等は JSON 非掲載→None→**built-in 扱い**＝バイナリ同梱だから正しい]。新規 `provenance.rs`[85行]＝`detection(id)`/`detection_badge(id)`。`findings.rs` カードの severity バッジ隣＋`ai_preview_page.rs` の各行に描画＝**マスキング不変条件に影響なし**[pattern id 由来のメタデータでユーザーデータ無し]。engine 74件 pass・clippy/fmt クリーン。実機 e2e[throwaway DISKSAGE_HOME に絶対パス指す community patterns.json]＝Scan と /ai-preview で EN=11 built-in+1 community／JA=11 標準+1 コミュニティ・ブラウザ目視[SAFE バッジ隣にピル]。既知軽微＝patterns.rs 316行[>300 soft・<500 hard]）。#161 で bump 0.1.30→0.1.31→タグ `v0.1.31` → desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux）→**14 成果物＋`latest.json`**→**draft→publish（`--draft=false --latest`）**で公開。**動作確認済**：build run `success`／Release `isDraft=false`/`isPrerelease=false`／GitHub API `releases/latest`=**v0.1.31**／自動更新エンドポイント `releases/latest/download/latest.json` が **HTTP 200**・`latest.json` version=0.1.31・13 プラットフォーム。**要実機確認（未検証・毎回同じ）**：旧（v0.1.30）→v0.1.31 の実**自動更新**往復／Windows 管理者フルドライブスキャン実ランタイム。**次（任意）**：§5 /safety ページに現 findings の provenance 一覧を出す拡張、または L1 コミュニティ recipe の PR 受け入れ態勢
- **v0.1.30 正式リリース（GA・publish 済）✅（2026-12-01）**：#155（**Scan 2カラム化**＝findings リストを1カラムに戻し、右に AI アシスタント[🧠判定＋💬チャット]を並べる左右ワークスペース。page.rs `SCAN_GRID_STYLE`＝`findings | 320px AI`・≤900px で縦積み／findings.rs CARDS_STYLE を1カラムへ／routes.rs scan_page が左右カラムを組む・削除フォームは左カラム内に閉じる・Full/drive scan は下に全幅。ユーザー指摘「リストは1カラムのまま AI質問を別カラムに」への対応）＋#157（**L2 standing「keep this kind」決定**＝この種類を常に残すとユーザー自身が登録。`keep.rs`＝`$DISKSAGE_HOME/keep.json`[`{pattern_id: reason}`・存在=残す・パターンid=種類をキー]・カードに緑 chip／リンク＋`/keep` 編集ページ・`patterns::label_for`・AI 連携は notes と同じ唯一マスキング源に `Row.masked_keep` を通し `standing_decision{keep,reason?}` を同梱[`ai.rs`/`chat.rs` prompt で「個人優先・尊重／Layer-0 安全は上書きしない」明記]・`/ai-preview`＋CLI プレビューに表示＝不変条件維持。reason 自由文は notes 同様 best-effort マスク＋送信前編集。**併せて `page_html`+`recipe_preview` を `ai_preview_page.rs` に分離**＝#152 で flag した ai_preview.rs 300行超債務を解消[270/新140]。engine 71件 pass・実機 e2e＋ブラウザ目視[緑 chip]）。#158 で bump 0.1.29→0.1.30→タグ `v0.1.30` → desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux）→**14 成果物＋`latest.json`**→**draft→publish（`--draft=false --latest`）**で公開。**動作確認済**：build run `success`／Release `isDraft=false`/`isPrerelease=false`／GitHub API `releases/latest`=**v0.1.30**／自動更新エンドポイント `releases/latest/download/latest.json` が **HTTP 200**・`latest.json` version=0.1.30・13 プラットフォーム。**要実機確認（未検証・毎回同じ）**：旧（v0.1.29）→v0.1.30 の実**自動更新**往復／Windows 管理者フルドライブスキャン実ランタイム。**次（任意）**：§8.1 provenance タグ（built-in/community/your note/AI 由来バッジ）
- **v0.1.29 正式リリース（GA・publish 済）✅（2026-11-28）**：将来構想「レイヤー化ナレッジ」の最初の3増分を同梱＝#150（**L0 Safety rules 透明化ページ** `/safety`＝安全ルールを read-only 描画・DELETABLE 一覧を実許可リストから反復描画）＋#151（**L1 2a 削除レシピ**＝patterns に任意 `recipe`[why_safe/reclaim/caveat/source]・finding カードに折りたたみ「📘 削除ガイド」・id 引きで Finding 非改変）＋#152（**L1 2b レシピを AI プロンプトへ**＝判定/チャットに provenance 付きで同梱・`/ai-preview` と CLI プレビューに「📘 guide sent/guide」で可視＝送信物一致の不変条件維持）。#153 で bump 0.1.28→0.1.29→タグ `v0.1.29` → desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux）→**14 成果物＋`latest.json`**→**draft→publish（`--draft=false --latest`）**で公開。**動作確認済**：build run `success`／Release `isDraft=false`/`isPrerelease=false`／GitHub API `releases/latest`=**v0.1.29**／自動更新エンドポイント `releases/latest/download/latest.json` が **HTTP 200**・`latest.json` version=0.1.29・13 プラットフォーム。**要実機確認（未検証・毎回同じ）**：旧（v0.1.28）→v0.1.29 の実**自動更新**往復／Windows 管理者フルドライブスキャン実ランタイム
- **推移グラフのホバー吹き出し ✅（2026-11-27・engine・#146／v0.1.28 で GA）**：`/trend` チャートは従来 first/last のタイムスタンプしか表示せず、任意の点の正確な値が読めなかった。各点に**透明なヒット円（`.ds-hit`・`data-ts`/`data-free`）**を置き、ホバーで**正確な空き容量＋時刻の吹き出し**を表示（scan 点は `◆` マーク）。吹き出しは **SVG 内に描画**（`<g>`＝`<rect>`＋2 `<tspan>`）＝レスポンシブ拡大に追従し画面座標マッピング不要、`getBBox` で背景を文字に合わせ、チャート幅に**クランプ**（端の点もはみ出さない）。文字は **`textContent` のみ**＝サーバ側 esc 済み i18n ラベルが markup 化しない（XSS 安全）・外部スクリプト無し。i18n＝`空き N`/`Free N`・`◆ スキャン時`/`◆ scan`。ユーザー提案「オンマウスで吹き出しに正確な容量」への対応。**検証**（fmt/clippy クリーン・engine 61件 pass）：seed 済み history で両ロケールの `data-free` を確認＋**ブラウザで実レンダリング目視**（中央 scan 点→「2026-11-21 00:00:00 ◆ スキャン時 / 空き 6.5 GB」・右端はクランプ）。ユーザー要望「日本語も海外も」＝i18n 済みで海外リリースでもそのまま動作
- **削除レシピを AI プロンプトに同梱 ✅（2026-11-28・engine・将来構想L1の 2b）**：2a で patterns に入れた `recipe`（why_safe/reclaim/caveat/source）を、**AI 判定・チャットの prompt に provenance 付きで同梱**（§8.2 後半）。実装＝`ai_preview::items_from_rows` に `recipe_value(pattern_id)`（`patterns::recipe_for` を id 引き）を追加し、JSON item に `recipe` オブジェクトを添付。判定（`ai::user_text`）もチャット（`chat::system_prompt`）も `finding_items()` 共有なので**両方に自動反映**。system prompt に「recipe は DiskSage パターンライブラリ由来の信頼できる参考情報・ただし最終判断は自分で」と明記（判定/チャット両方）。**不変条件「UIで見える＝実際に送る」を維持**：recipe は maintainer 製カタログ文（ユーザーデータ無し＝マスキング不要）だが、**`/ai-preview` の各行に「📘 guide sent: …」で必ず表示**（web）＋**CLI `ai` プレビューにも「📘 guide:」行**＋intro に「削除ガイドも同梱」を追記。**ユニット1件追加**（recipe を持つ pattern_id の item に `recipe`＋why_safe/source が付き、持たない id には付かない）＝engine 計67件 pass・clippy/fmt クリーン。**実機 e2e**（throwaway DISKSAGE_HOME・低閾値レシピ付き）：`ai --ai-log`（**非送信**）の request.json に `"recipe"`/`why_safe`/`source` を確認＝**実送信ペイロードに載る**／CLI プレビューに `📘 guide:` 行／`/ai-preview`（web）に「📘 guide sent: …」をブラウザ目視。**既知債**：`ai_preview.rs` が 325行（>300 soft・<500 hard）＝preview の UI 描画(`page_html`)を別モジュールに切り出す分割候補（本 PR では機能優先で据え置き）。**次（任意）**：§8.3 standing「keep this kind」決定（ユーザー著述・pull型）／§8.1 provenance タグ（built-in/community/your note/AI の由来バッジ）
- **削除レシピ（patterns の `recipe` ブロック）✅（2026-11-27・engine・将来構想L1の第一増分・2a）**：`patterns/builtin.json` のスキーマに**任意の `recipe`**（`why_safe_en/ja`・`reclaim`[ツール純正コマンド・表示のみ/実行しない]・`caveat_en/ja`・`source`[出典URL]）を追加＝レイヤー化ナレッジ設計（§8.2）の **L1＝集合知**（in-repo・CC-BY-SA・PR キュレーション＝"reviewed artifact"）の第一歩。finding カードに**折りたたみ `<details>`「📘 削除ガイド / Deletion guide」**で why_safe/回収コマンド（`<code>`）/注意/出典を描画。**設計の肝＝ドリフトしない構造**：recipe は Finding に複製せず `patterns::recipe_for(id)` で**id 引きで都度ルックアップ**（Finding 構造体・12箇所の literal を一切触らない）。後方互換（recipe 無しパターンは従来通りパース）。i18n（JA/EN）。**出典は公式を実確認**（anti-speculation 遵守）：npm `clean` は `--force` 必須（[docs.npmjs.com/cli/v10/commands/npm-cache](https://docs.npmjs.com/cli/v10/commands/npm-cache)）／pnpm `prune` は未参照パッケージのみ削除（[pnpm.io/cli/store](https://pnpm.io/cli/store)）。builtin に3例追加＝npm_cache・pnpm_store（出典あり）＋xcode_derived_data（出典/reclaim 無しの部分レシピ＝任意フィールドの実証）。**外部URLはテキスト表示**（`<a>` にしない＝Tauri webview が UI から離脱するのを回避・ユーザーは閲覧/コピー可）。**スコープ**：レンダリングのみ（2a）＝**AI プロンプトへの recipe 同梱（2b）はマスキング/`/ai-preview` 不変条件に触れるため次 PR に分離**（§8.2 後半）／provenance タグ（§8.1）も後続。**ユニット2件追加**（recipe 解析＋language 解決・部分レシピの任意フィールド／recipe 無しは None）＝engine 計66件 pass・clippy/fmt クリーン・patterns.rs 269行/findings.rs 254行（<300）。**実機 e2e**（throwaway DISKSAGE_HOME の patterns.json に低閾値レシピ付きパターンを定義→finding 描画を EN/JA で確認＋**ブラウザで `<details>` 展開目視**＝✅安全な理由/↩︎回収コマンド/⚠️注意/📄出典）。**次増分（2b）**：判定/チャット prompt に recipe を provenance 付きで同梱（`ai_preview::items_from_rows` に pattern_id 引きで追加・/ai-preview にも表示＝「UIで見える＝送る」不変条件を維持）
- **Safety rules 透明化ページ ✅（2026-11-27・engine・将来構想L0の第一増分）**：`/safety`＝DiskSage の安全ルール（never auto-delete／ゴミ箱経由・`rm` しない／削除ボタンが付くのは一部のみ／MCP に削除ツール無し／AIはマスク済みメタデータのみ）を**read-only で描画**。将来構想「レイヤー化ナレッジ」（`claudedocs/design/knowledge-layers.md` §5/§8）の **L0＝ガードレール透明化**＝「信じて」ではなく「読んで確認」に変える低リスク初手。ユーザー3択回答（①個人優先OK ②集合知 in-repo ③Safety ページから）を受けて着手。`safety.rs`＝`safety_html()`。**ドリフト防止が肝**：ワンクリック削除できる種類の一覧は `trash::DELETABLE`（実際の許可リスト）を**反復して描画**＝retype せず、将来 whitelist に id を足すとこのページにも自動で載る（載り損ねたらユニットテストが落ちる）。report-only の種類は代表例＋「手を出さない理由」（写真/動画等＝自分のデータ・退避／node_modules集計＝パスが~/Development全体・内訳から選ぶ／electron＝パスがアプリ本体／docker稼働中は危険／キャッシュ＝ツール純正clean／APFS・TMスナップショット/VMスワップ＝macOS管理）。サイドバーに「🛡 安全」追加・`/ai-preview` へのリンク。i18n（JA/EN）＝海外リリース対応。スコープは**読める描画のみ**＝provenance タグや per-finding 由来表示（§8.1 後半）は次増分に残す（最小で出す）。**ユニット3件**（DELETABLE 全 id がページに出る不変条件／核心ルール[MCP・Trash]の明記／未知 id は raw id にフォールバック）＝engine 計64件 pass・clippy/fmt クリーン・safety.rs 290行（<300 soft）。**実機検証**（throwaway HOME・両ロケール）：`/safety` が EN/JA でタイトル・全ルール・DELETABLE 6種・report-only・`/ai-preview` リンク・`<html lang>` を出力／Scan ページのサイドバーに `/safety` リンク／不明パス→404（既存ルーティング不変）／**ブラウザで実レンダリング目視**（カード・サイドバー active・下半分の一覧/フッタ）。**残（次増分候補）**：§8.2 patterns への `recipe` ブロック（why_safe/caveat/source）／§8.1 per-finding provenance タグ
- **finding ごとの手書きメモ ✅（2026-11-26・engine・pull型/安全版）**：レポート（自動検出）とは別に、ユーザー自身の注釈を各 finding に付けられる（「原因は○○」「開いたら去年のエクスポートだった」等）。`notes.rs`＝`$DISKSAGE_HOME/notes.json` に `{path: text}` で保存（**プレーンデータ・AI は書き換えない**・パスは不透明キーで FS 非接触＝traversal 無関係ゆえ whitelist 不要）。各カードに「📝 メモを書く/編集」→ 専用ページ `/note?path=`（GET=エディタ／POST=保存。findings は1つの delete フォームで包まれるため**入れ子フォーム回避で `/breakdown` と同じ委譲方式**）。`util::percent_encode` 追加（path を GET クエリへ安全に搭載＝`/`・`~`・空白・非ASCII を `%XX`）。findings は notes を**1回だけ**読む（N+1 回避）。i18n 対応。**透明性/privacy**：「このメモは自動送信されない」と画面明記＝**AI 連携は未実装（次段）**。**実機検証**（throwaway HOME・ja）：保存→notes.json→エディタ再表示でテキスト復元→空保存で削除／Scan 画面の各 finding に正しく percent-encode された `/note?path=` リンク（`%2F`・`%20`）。ユニット4件追加（percent_encode 往復・note_of の空白無視・handle_post no-path）＝engine 計49件 pass・clippy/fmt クリーン。**既知残債**：`serve.rs` 612行（>500 hard・**pre-existing**／本変更は +25 の最小ルート追加）＝ルーティングのテーブル化は別 cleanup。**ユーザー要望の新アイデア順（①メモ→②接続ステータス強化→③MCP）の①**。**次段**：AI 判定時に該当パスのメモを prompt に文脈として渡す（pull型・RAG 的／「学習」ではない＝中間設計禁止ルールに非抵触）
- **メモの AI 連携（pull 型）✅（2026-11-26・engine・ユーザー新アイデア順①の次段）**：finding ごとの手書きメモ（notes 機能）を **AI 判定/チャット時に文脈として渡す**。ユーザー要望「①メモ→AI 連携を pull 型で」への対応。**設計＝pull 型（中間設計禁止ルール非抵触）**：メモは判定の都度その場で読むだけ（`notes::for_path`）・AI が書き換えない・学習に使わない・保存し返さない（churn ゼロ・自己改善ループを作らない）。**プライバシー最優先**：メモは**既存マスキングと同じ alias でマスク**し、**`/ai-preview`（送信内容画面）に必ず表示**＝「UIで見える＝実際に送る」をコードで保証。実装の肝＝`ai_preview` に**唯一のマスキング源**として `finding_items()`（masked path/desc＋`user_note` を組む Value 配列）を新設し、**判定（`ai::user_text`）とチャット（`chat::system_prompt`）の両方がこれを共有**（重複解消＝メモが片方だけに乗る非対称を防止）。`Row` に `masked_note: Option<String>` 追加、`rows()` は notes を1回だけ読み（N+1 回避）、`rows_with_notes(findings, &map)` に分けて**ディスク非依存のユニットテスト**を可能に。system prompt に「`user_note` はユーザー自身の文脈＝有用だが検証済み事実ではない」と明記（判定・チャット両方）。CLI `ai` プレビューと `/ai-preview` ページにもメモ行を表示＋「メモは自由文なので送りたくない記述は送信前に編集を」と注記。**正直な限界（重要）**：`mask::mask_text` は**既にパス由来で登録された alias に一致する名前だけ**を消す＝メモ中の**新規の自由文トークン（どのパスにも無いユーザー名等）は消えない**。だから送信は opt-in（「AIに判定してもらう」を押すまで送らない）＋プレビュー必須＋編集導線、で**ユーザー自身が確認・redact できる**形に（メモは本人が書いたもの＝本人が送信前に見る）。i18n 対応。**ユニット3件追加**（メモがパスと同じ alias でマスクされ実名が漏れない／メモ無しは `None`＝`user_note` キー無し／メモ有りは `user_note` がマスク済みで present）＝engine 計60件 pass・clippy/fmt クリーン。**実機 e2e（throwaway DISKSAGE_HOME・notes.json）**：`[8] ~/Library/Application Support/<dir1>` のメモ `Claude cache…`→**`<dir1> cache…`**（パス成分 "Claude" と同 alias でマスク＝成功）／`[7] ~/Development` のメモ `ClientX…`→そのまま（新規自由文＝限界を実証＝プレビューで確認促す理由）。全バックエンド（Anthropic/OpenRouter/Ollama/claude-cli）に自動反映（system/user prompt 共有のため）。**残（任意）**：自由文メモの追加マスキング（新規トークンの検出は難＝opt-in＋プレビューで担保）／メモを判定の confidence に効かせる評価。
- **MCP サーバ（読み取り専用）✅（2026-11-26・engine・ユーザー新アイデア順③＝A案）**：ユーザー選択「DiskSage を MCP サーバにする」への対応。`disksage-engine mcp` で [Model Context Protocol](https://modelcontextprotocol.io) サーバを **stdio（newline 区切り JSON-RPC 2.0）**で起動＝Claude Desktop / Claude Code 等の MCP クライアントから「何がディスクを食ってる？」と呼べる。**公式仕様を context7 で確認**（2025-11-25 spec）してから実装：initialize（protocolVersion はクライアント値をエコー・fallback `2025-06-18`）/ notifications/initialized（id 無し＝無返信）/ ping / tools/list / tools/call、**tool 内エラーは `isError:true`・tool が見つからない等は JSON-RPC error**（spec 準拠）。**設計方針＝読み取り専用（最重要）**：公開ツールは **診断のみ・delete/trash ツールは一切出さない**。理由＝「絶対に自動削除しない」原則で、**自律 LLM が MCP 経由でユーザーのファイルを消せてはならない**（削除はアプリ内でユーザー承認＋ゴミ箱のまま）。プライバシー＝返すのはアプリと同じローカルのメタデータ（サイズ/パス）のみ・ファイル内容は送らない・stdio はローカルサブプロセスで外部送信なし。ツール3種＝`disk_usage`（コンテナ別の空き/使用＋スナップショット数・高速）/ `scan`（肥大・回収候補を severity＋action 付きで列挙＝`scan::collect()` 再利用）/ `largest_folders`（home 配下の大きいフォルダ・`limit` 既定15/最大50＝`top::biggest_folders()` 再利用）。出力は英語固定（`lang::init()` 非呼び出し＝LLM 消費＋CLI scan と同じ）。実装は **serde_json で手書き**（engine は tiny_http/ureq も手書き・tokio 非依存の方針＝`rmcp` SDK は tokio を引き込むため不採用）、`mcp.rs` 約250行。`lib.rs` に `pub mod mcp;`、`main.rs` に `mcp` サブコマンド＋usage 追加。**ユニット6件**（initialize のバージョンエコー／tools/list が read-only＝delete/trash/remove を含まない不変条件／通知は無返信／unknown method=-32601／unknown tool=-32602／bad json=-32700）＝engine 計57件 pass・clippy/fmt クリーン。`mcp.rs` は302行（ソフト上限300を2行超＝テスト約110行込み・単一責務ゆえ分割せず／ハード500未満）。**実機 e2e 検証（stdio ハンドシェイク）**：initialize→通知（無返信）→tools/list（3ツール＋inputSchema）→tools/call `disk_usage`→ping を newline 区切りで流し込み、全て spec 通りの応答を実測（`disk_usage` は実データ「起動ディスク 99% / 空き 2.1 GB · ローカルスナップショット1」を返す）。別途 `tools/call largest_folders`（limit=5）も protocol 経由で実測＝`~/Development 95.1GB` 筆頭の top5 を返却、不正ツール `nope` は `-32602 unknown tool` を実測。`scan` は実証済みコードパス（CLI の scan）の再利用でテキスト化のみ（protocol 経由の実行は満杯ディスクで遅いため未実行・tools 外枠は上記で実測済）。README（engine）に MCP 節＋クライアント登録例（`claude_desktop_config.json`）を追記。**残（任意）**：snapshots ツール追加／structuredContent+outputSchema 対応／デスクトップアプリから MCP サーバを起動するメニュー／実 MCP クライアント（Claude Desktop/Code）への登録実挙動は未検証（stdio プロトコルは実測済だが client 登録→ツール呼び出しの往復は要実機）。**次段候補**：メモ機能（①）の AI 連携＝判定時にパスのメモを文脈として渡す（pull型）。
- **AI 接続ステータスのピル強化 ✅（2026-11-26・engine・ユーザー新アイデア順②）**：従来のランプ（🟢/🟡/🔴）のラベルが「Ollama · 接続OK (N モデル)」止まりで**どのモデル・どこに繋がっているかが分からなかった**のを、画像モックアップ（`provider · model · 状態 · host:port`）に合わせて拡充。`ai_status.rs` の `status()` が ` · ` 区切りチップを返す：**Ollama**＝`Ollama · {model} · 接続OK/接続できません · {host:port}`（モデル未選択時は `N モデル`/`モデル未選択` にフォールバック）、**Claude Code**＝`Claude Code · {DISKSAGE_MODEL} · 利用可`（未設定時は既定モデルを推測せず `Claude Code 利用可`）、**BYOK**＝`{Anthropic|OpenRouter} · {model} · APIキー設定済み`。新ヘルパー `host_port()`（scheme/path を落として `localhost:11434` に）／`byok_provider_name()`（URL から判定）。`lamp_html()` の span を**チップ風の背景付き**に（textContent 注入のまま＝XSS 無し）。**正直性ルール厳守**：Ollama のみ `/api/tags` を実 probe（緑/赤）、BYOK・Claude Code は課金/遅延を避け**ライブ接続を主張せず**「設定済/利用可」。BYOK の `Provider.key` は一切表示/ログしない（url/model のみ使用）。i18n 対応。ユニット2件追加（host_port の scheme/path 除去・provider 名判定）＝engine 計51件 pass・clippy/fmt クリーン。**実機検証**（throwaway HOME・ローカル Ollama qwen2.5:0.5b）：`/ai-status` JSON で JA「🟢 Ollama · qwen2.5:0.5b · 接続OK · localhost:11434」／EN「connected」／カスタムポート（`localhost:11435`＝ユーザーのポートフォワードが実在して応答）／死にポート `localhost:11999` で「🔴 … 接続できません …」。**残（任意）**：ピルを HTML セグメント化（色分け）は textContent 維持のため未着手／Claude Code の実モデル名は `claude` 既定を推測しない方針で非表示
- **設定画面 ✅（`/settings`）**：`settings_page()`＝レポート言語の選択（自動/日本語/English、ラジオ）＋データ保存先表示＋「自動削除しない」明示。保存は POST `/settings`→`set_config_lang()` が `$DISKSAGE_HOME/config` の `lang=` を書換（値は en/ja/空 にホワイトリスト）→`?saved=1` で✅バナー。今日の `disksage config lang` と同じ config を GUI から操作＝CLI/GUI 一貫。**ユーザー指摘「以前サイドメニューにレポートと設定がある構成を伝えたのに、レポートしか出ていない」への対応**（サイドバーは既にあったが設定画面が未実装だった）。制約: 実行中 serve の UI 言語（SERVE_LANG）は起動時固定＝言語切替は新スキャン/再起動で全反映（画面に明記）
- serve レポート履歴 ✅：serve のツールバーに履歴 `<select>`（新しい順・「最新」タグ）。選ぶと `GET /?report=<stamp>` で過去レポート表示（stamp はサーバ側 `all_reports()` のホワイトリスト照合＝traversal防止）。過去レポートは読み取り専用（黄色バナー＋最新へ戻るリンク、削除パネル無し）。最新のみ削除パネル表示。`page(report_param)` / `toolbar()` / `old_banner()` / `friendly()`
- ディスク使用量表示 ✅改善：APFS は複数ボリュームが1コンテナの空きを共有するため、`df` の個別%は誤解を生む。`render_disk_usage`(md)/`render_html` を**サイズ(=コンテナ)でグルーピング**し、コンテナ単位で「使用/全体/実%/空き」を1本のバー＋ボリューム内訳（used順）で表示（`df -Pk` で数値取得、used=size-avail）。「起動ディスク」ラベルは `/` を含むコンテナ。i18n: lbl_startup/used/free/disk_volnote
- `desktop/` — **Tauri v2 デスクトップアプリ ✅（案A: engine の serve UI をネイティブ窓＋メニューバーで表示）**。`create-tauri-app`(vanilla) 生成→改変。**bash 非依存化 ✅**：`src-tauri/src/lib.rs` は起動時に **`disksage_engine::serve::run(8765)` をスレッドで in-process 起動**（旧: bash `disksage serve` を spawn＝廃止）。tray も engine を in-process 呼び出し＝**アプリ経路から bash が完全消滅**。`src/index.html` は `127.0.0.1:8765` を polling→到達で遷移。将来はネイティブUI(案B/v0.4)へ。`target/`/`node_modules` は gitignore 済
- **3OS リリースCI ✅（`.github/workflows/desktop.yml`・matrix）**：tag `v*` push で Tauri app を **macOS(universal .dmg/.app) / Linux(.deb/.AppImage) / Windows(.msi/.exe)** をビルド→同一 draft Release に添付。手動 dispatch はビルドのみ＝各OSのbundleをartifact化。`tauri-apps/tauri-action@v1`＋`checkout@v7`/`setup-bun@v2`/`rust-cache@v2`/`dtolnay/rust-toolchain@stable`。`fail-fast:false`。Linux は Tauri v2 前提を apt 導入（`libwebkit2gtk-4.1-dev`＋build-essential/curl/wget/file/libxdo-dev/libssl-dev/libayatana-appindicator3-dev/librsvg2-dev＝公式確認済み）。macOS のみ両arch target。旧 `desktop-macos.yml` は本ファイルに統合（削除）。desktop が bash 非依存化したため 3OS ビルドが解禁。**初回CIで各OSビルドを検証**
- `scripts/make-app.sh` — ダブルクリック起動の `DiskSage.app`（macOS）生成 ✅。薄いランチャ＝Terminalで `disksage serve` を起動→ブラウザUI。ネイティブ(Rust/Tauri v0.4)ではなく低コストの「.app化」ステップ。`.app` は成果物なので gitignore（コミットしない）。CLIパスをビルド時に埋め込み＋実行時 `command -v disksage` フォールバック
- README.md（OSSリリース品質）
- LICENSE（Apache-2.0）
- CONTRIBUTING.md、CI（GitHub Actions: bash 構文 + ShellCheck）

### 検出パターン（v0.1）

| ID | 対象 | Severity |
|---|---|---|
| `apfs_snapshots` | APFS スナップショット > 3個 | high |
| `iphone_backup` | iPhone バックアップ（Manifest.db 有無で破損判定） | high/medium |
| `docker_raw` | Docker.raw > 10GB | medium |
| `ollama_models` | Ollama モデル > 10GB | medium |
| `node_modules_aggregate` | `~/Development/` 配下合計 > 10GB | low |
| `vm_swap` | macOS スワップ > 5GB | medium |
| `electron_cache` | Electron 系 Cache/Code Cache/GPUCache > 500MB | safe |
| `xcode_derived_data` | Xcode DerivedData > 5GB | safe |
| `coresimulator_caches` | CoreSimulator/Caches > 1GB | safe |
| `coresimulator_devices` | CoreSimulator/Devices > 5GB（削除でシミュレータ状態消失） | medium |
| `ios_devicesupport` | Xcode iOS DeviceSupport > 3GB（接続時に再DL） | safe |
| `npm_cache` | `~/.npm/_cacache`（Win `~/AppData/Local/npm-cache/_cacache`）ダウンロードキャッシュ > 5GB（`npm cache clean --force`） | safe |
| `pnpm_store` | pnpm store（mac `~/Library/pnpm/store` / linux `~/.local/share/pnpm/store` / Win `~/AppData/Local/pnpm/store`）> 5GB（`pnpm store prune`） | safe |
| `android_sdk` | Android SDK（mac `~/Library/Android/sdk` / linux `~/Android/Sdk` / Win `~/AppData/Local/Android/Sdk`）> 5GB | low |
| `android_avd` | Android エミュレータ AVD（`~/.android/avd`・3OS 共通）> 3GB | medium |
| `gradle_cache` | Gradle キャッシュ（`~/.gradle`・3OS 共通）> 2GB | safe |
| `claude_vm` | Claude VM ランタイム（`~/Library/Application Support/Claude/vm_bundles`）> 5GB（既知バグ#65577・DiskSage は触らない） | info |
| `docker_wsl` | Docker Desktop の WSL2 データ（Win `~/AppData/Local/Docker/wsl`・版差吸収のため親フォルダ対象）> 10GB | medium |
| **`pictures_folder`** | 画像フォルダ（`~/Pictures`・3OS）> 10GB（退避のみ・削除厳禁） | info |
| **`videos_folder`** | 動画フォルダ（mac `~/Movies` / Win・Linux `~/Videos`）> 10GB（退避のみ） | info |
| **`music_folder`** | 音楽フォルダ（`~/Music`・3OS）> 10GB（退避のみ） | info |
| **`documents_folder`** | 書類・書籍フォルダ（`~/Documents`・3OS）> 10GB（退避のみ） | info |
| **`applications_folder`** | アプリ（mac `/Applications`・`~/Applications`）> 20GB（Win=Program Files/Linux=/usr はフルスキャン） | info |
| `photos_library` / `apple_mail` / `downloads_folder` | 写真ライブラリ/Mail/Downloads（report のみ・写真は削除厳禁） | info/low |
| `flow_type` | 30日以内に作成の 500MB 超ファイル（レポート欄） | info |

> **王道フォルダ（写真/動画/音楽/書類/アプリ）追加（2026-11-23）**：従来は開発者キャッシュ中心だったが、普通にディスクを埋めるのは**メディア・書類・アプリ**（3OS 共通の概念）。全て **`info`・report のみ・DELETABLE 非対象**（ユーザーデータ＝自動削除しない原則／特にメディアは「外付け/NAS へ退避」を促すだけ）。閾値は 10〜20GB で、肥大時のみ浮上（小さいフォルダはノイズにしない）。`videos_folder` は `["~/Movies","~/Videos"]`＝first-existing で mac/Win/Linux を1行で表現。`docker_wsl` は版で vhdx 位置が変わる（`wsl\disk\docker_data.vhdx` 新／`wsl\data\ext4.vhdx` 旧）ため**親 `~/AppData/Local/Docker/wsl` を対象**にして版差を吸収（出典: [Docker forums](https://forums.docker.com/t/docker-image-path-under-wsl2/95323)）。全て **コード変更ゼロ（JSON のみ）**。

> **クロスプラットフォーム注記**：quick（通常）スキャンのパスは `~/…` を**各 OS の home 配下**に展開する（[patterns.rs:73](engine/src/patterns.rs:73) `expand`）。よって `~/.foo`・`~/Downloads` 系は **Windows でもユーザープロファイル配下で検出**される。`~/Library/…`（mac 専用）は Windows では存在せず自然にスキップ。**quick スキャンはユーザープロファイル(`~`)の中しか見ない**＝`C:\Windows`・`Program Files`・`pagefile.sys` 等プロファイル外の肥大は**フルドライブスキャン**（下記 #128）でしか拾えない。

---

## 技術方針

### 現 Phase（0.1 / 0.2）: Bash で書く

- 理由：依存最小、ロジック固定のために手早く書く、OSS 受け入れやすい
- Python 3 は macOS 標準で入ってるのでJSONの読み書きに使用

### Phase B（進行中）: Rust エンジン化 PoC

- `engine/` — **Rust クロスプラットフォームエンジンの PoC ✅（ローカルビルド＆実行検証済）**。`disksage-engine df` が bash の `disksage df` 相当を再現。ディスク列挙は **`sysinfo`**（mac/win/linux 共通）、APFSスナップショット数は macOS 限定（`cfg(target_os="macos")` で tmutil、他OSは n/a）。`df`/`df --json` の2出力。将来 Tauri から in-process 呼び出し（bash spawn を廃止）する土台。
- **実測で判明した設計上の知見**：`sysinfo` は**コンテナ全体の「X% full」は概ね正確**だが、macOS APFS では **①ボリューム単位 used がコンテナ全体usedに潰れる ②一部ボリューム(xarts等)を列挙しない**。→ 忠実な内訳が要る箇所は Unix で `df`/statvfs 併用、`sysinfo` は可搬フォールバック（＆Windows経路）という方針。`cargo build` 7.8秒・target は gitignore（`target/`）
- **`scan` 移植 ✅（B-b・ローカル検証済）**：`engine/src/scan.rs`＋`util.rs` に分割（main.rs肥大回避）。OS非依存パターン2つを findings 化（id/path/size/severity/description/action、text/json 出力）：`ollama_models`(~/.ollama/models>10GB)・`node_modules_aggregate`(~/Development>10GB)。`dir_size` は **Unix で `st_blocks×512`（＝du相当）/ Windows は logical len** の cfg分岐、symlink非追従・権限エラー許容（bashの罠回避）。**fidelity検証**：初回は論理サイズで du より ~1.3GiB 過少→ブロック基準に修正で **Rust 17.6GiB vs bash du 17.4GiB（差~1%＝測定間の実変化）** に一致。ollama は実機で空(0B)＝両者とも非検出で一致。clippy クリーン
- **scan パターン量産 ✅（11パターン・bash照合済）**：`dir_pattern()`/`finding_if_over()`/`file_size()` ヘルパーで1行追加できる構造。**単純系8**＝`ollama_models`/`user_cache`(~/.cache)/`node_modules_aggregate`（クロスプラットフォーム）＋`library_caches`/`xcode_derived_data`/`ios_devicesupport`/`coresimulator_caches`/`docker_raw`（macパス＝不在OSで自然にスキップ）。**複雑系3**＝`iphone_backup`（複数ベンダー location＋`has_file_named` で Manifest.db 再帰探索＝有→medium/無→high の破損判定・DiskSage 看板機能）／`apfs_snapshots`（`cfg(macos)` で tmutil の TimeMachine 数>3）／`vm_swap`（`cfg(macos)` で /private/var/vm の swapfile*＋sleepimage 合計>5GB）。**bash 実機照合**：単純系は数値一致（node_modules 17.6/17.5 等）、複雑系3は当機で全て閾値未満→**Rustもbashも「検出なし」で一致**（TimeMachine 0・sleepimage 2GBのみ・backup空/86M）。実測で「なし」が正しいことまで確認（tmutil/vmdir/backup 生値を突合）
- **ファイル分割 ✅**：`scan.rs` が376行になったため走査ヘルパーを **`walk.rs`**（`entry_size`/`dir_size`/`node_modules_total`/`file_size`/`has_file_named`/`tildify`）に分離＝全ファイル300行以下（main167/scan270/util49/walk114）。300行ソフト規律に準拠
- 残る複雑系は無し（主要12パターン中 flow_type/electron_cache 以外は移植済＝ほぼ parity）。
- **engine ライブラリ化 ✅（in-process統合の第一歩）**：engine を lib+bin に分割（`lib.rs`＝`pub mod df/scan/util/walk`、`df.rs` にデータ関数＋トレイ用 `startup_free()`、`main.rs` は薄いCLI）。`scan::collect()` も pub 化＝desktop から呼べる。engine ビルド0.3秒・clippy クリーン・CLI回帰OK。**desktop トレイが engine を in-process 呼び出し**（`disksage_engine::df::startup_free()`＝lib.rs の sysinfo 直呼び重複を解消）。desktop 側の検証は Tauri ビルドが要るため**CIで検証**（ローカル2GBビルド回避）
- **Rust serve 化（本丸②）進行中**：`engine/src/serve.rs`＝純Rust HTTP（`tiny_http` 0.12・TLS無し/system依存なし）。`disksage-engine serve [--port N]`。**増分1 ✅**＝`/` にディスク使用量オーバービュー（`df::containers()` からバー生成＋スナップショット警告）＋左サイドバー（Scan/Reports/Settings、後2つは200スタブ）。実機で curl 検証（bash 不使用で UI 配信＝両コンテナの空き表示・404回避）。ビルド2.47秒・clippy クリーン・serve.rs 115行
- **serve Rust化の増分**：①オーバービュー ✅／**②findings 表示 ✅**（`Arc<Mutex<ScanState>>`＝背景スレッドで `scan::collect()`、`/` は即オーバービュー＋「Scanning…」＋2秒 meta refresh→完了で severity別カラーカード。実機で 即表示→~31秒後 findings 自動出現＝LOW node_modules・SAFE×2、CLIと一致を検証。serve.rs 224行）。**③/reports 履歴 ✅**（`reports.rs` 新設＝`$DISKSAGE_HOME/scans/*.html` を一覧・新しい順「latest」タグ、`/report?stamp=` で保存HTMLを配信、stamp は on-disk ホワイトリスト照合＝traversal を404で拒否・実機で `../../etc/passwd`→404 検証。`esc` を util へ共通化、serve.rs 231行に収め全ファイル300行以下維持）。**④/settings ✅**（`settings.rs` 新設＝言語ラジオ Auto/日本語/English、POST `/settings` で `$DISKSAGE_HOME/config` の `lang=` を書換=bash と同一ファイル・値は ""/ja/en ホワイトリスト、`?saved=1` で✅バナー、tiny_http の POST body は `req.as_reader()`＝ループ変数を `mut` に。実機で 表示/POST→303→config=lang=ja/空=lang行削除/ラジオ選択反映 を検証）。**⑤削除→ゴミ箱 ✅**（`trash.rs`＝`DELETABLE` ホワイトリスト[iphone_backup/ollama_models/xcode_derived_data/coresimulator_caches/coresimulator_devices/ios_devicesupport]・`to_trash` は mac=Finder/osascript / Linux=gio・trash-cli / 他=未対応・`expand_tilde` で ~ 展開。`findings.rs` に findings描画分離＝削除可パターンのみチェックボックス＋赤い「Move to Trash」フォーム(JS confirm付き)。POST `/delete` は **現findings由来の deletable パスのみ許可**＝任意パス削除を拒否、`percent_decode` でフォーム値復元、削除後 `trigger_scan`。設計原則[自動削除しない/ゴミ箱経由/ユーザー承認]を Rust でも死守。実機検証：削除可のみチェックボックス／不正パスPOST→ダミー生存（ホワイトリスト機能）／osascript でダミーが ~/.Trash へ移動＝ゴミ箱経由・復元可。全ファイル300行以下維持[serve233/findings81/trash75]）。**⑥a UI枠 i18n ✅**（`lang.rs`＝`OnceLock<bool>` に起動時解決[DISKSAGE_LANG→config→$LANG→AppleLocale→en]、`t(en,ja)` ヘルパー。serve/findings/reports/settings の**UI chrome**を日/英化＝サイドバー・見出し・空き/起動ディスク・検出結果・スキャン中バナー・削除ボタン/confirm/注記・設定各項目・レポート履歴・`<html lang>`。実機で JA=日本語／EN=英語 を検証。全ファイル300行以下[serve256/lang66]）。**⑥b findings本文 i18n ✅**：`scan.rs` の label/action を `lang::t(en,ja)`、複雑系(iphone_backup/apfs_snapshots/vm_swap)の description は `is_ja()` で日英分岐。serve は起動時 `lang::init()` → 背景スキャンが日本語findingsを生成。実機検証：serve(ja) で findings 本文も日本語（「~/Development 配下の node_modules 合計」等）／CLI `scan` は `init` 非呼び出しで英語のまま（開発ツール＝英語）。**＝serve の Rust 化が i18n 込みで bash serve と parity 到達 🎉**
- **serve ルーティング分離リファクタ ✅（2026-11-26・#136・動作不変）**：`serve.rs` が全 HTTP ルート（/ai・/chat・/rescan・/fullscan・/drivescan・/delete・/reveal・/open-update・/open-logs・/settings・/report・/breakdown・/note・/ollama-models・/ai-status・/disk-usage・/ai-preview＋GETページ）を `run()` ループ内にインライン展開していて **587行（500行ハード制限超過）** になっていたのを分離。**動機**＝ファイルサイズ規律（CLAUDE.md File Size Discipline）。分割＝**`serve.rs`（587→73行＝bind・背景スレッド spawn[初回スキャン/更新チェック/trend サンプラー]・リクエストループの**ブートストラップのみ**）／`routes.rs`（283行＝`handle()` が `(path, method)` で振り分け・POST は `actions` へ委譲・GET ページ描画と `scan_page`・共有レスポンスヘルパ `redirect`/`html`/`json`/`empty`）／`actions.rs`（260行＝POST 副作用ハンドラ 11個：ai/chat/rescan/fullscan/drivescan/delete/reveal/open_update/open_logs/settings_save/breakdown）／`state.rs`（61行＝`ScanState`・`State` エイリアス・`trigger_scan`）**＝全ファイル300行以内。**動作は一切不変**（303リダイレクト先・背景スレッド spawn・ロック規律[guard→spawn]・各ルートのステータスコードをそのまま保全）。外部公開 API は `serve::run` のみで不変。**#135（/note）とのコンフリクト解決**：このブランチは #134 ベースで切ったため、先にマージされた #135 の `/note` ルートと `serve.rs` が衝突。リファクタ構成を維持したまま `/note` を新レイアウトへ移植（POST→`actions::note`、GET エディタ→`routes::note_page`、`notes.rs`/`findings.rs`/`util.rs` は #135 のまま合流）。**検証**：`cargo fmt --check`／`clippy -D warnings`／`test`（51件）クリーン、`/note` を throwaway HOME + 別ポートで実動作確認（GET エディタ表示→POST 303→`notes.json` 保存→再GETで保存テキスト表示）。CI は Rust(fmt+clippy+test)/Bash構文/ShellCheck が pass（Windows ビルドチェックはマージ前に未完だが Windows 固有コードは未変更・必須チェックではない）。**残債（別途・未対応）**：`settings.rs` が618行（>500ハード制限）＝本リファクタの範囲外の既存債務。
- **本丸② desktop 切替 ✅（実装・CI検証）**：`lib.rs` の bash spawn（`start_serve`/`resolve_disksage`/`ServeProcess`）を全廃し、`std::thread::spawn(|| disksage_engine::serve::run(8765))` に置換。`.build().run(|_,_|{})`（子プロセス無し＝exit kill 不要）。**アプリは単一 Rust プロセス**（serve も tray も in-process）＝**bash 依存ゼロ**。desktop 変更は Tauri ビルド要のため CI で検証（ローカル2GB回避）
- **Win/Linux 解禁 ✅**：3OS CIマトリクス追加（上記 desktop.yml）＋**トレイに `.icon()` 追加**（`app.default_window_icon()` 流用）＝Win/Linux でトレイが可視化（`set_title` 非対応OSでもアイコンで見える）。**「ビルドできる ≠ 全機能」**の残タスク（増分）：**①Windows のゴミ箱 ✅**（`to_trash` に `cfg(windows)` 追加＝PowerShell `Microsoft.VisualBasic.FileIO.FileSystem::DeleteFile/DeleteDirectory(…,'SendToRecycleBin')` で Recycle Bin へ・ファイル/ディレクトリで method 分岐・single quote は `''` エスケープ。mac=osascript/Linux=gio・trash-cli と揃い3OS対応。**Windows実機のruntime未検証・コンパイルはCIのwindowsジョブで確認**）**②bind 失敗の Result 化 ✅**（`serve::run() -> Result<(),String>`、CLI は eprintln+exit(1)、desktop はログのみで継続＝ポート競合でアプリ落ちを回避。実機で同ポート2重起動→Err報告を検証）**③engine 自前 HTML レポート ✅**（`report.rs`＝スキャン完了時に `$DISKSAGE_HOME/scans/<stamp>.html` を書き出し＝bash 無しでも /reports に履歴が溜まる。stamp は `chrono` で `%Y-%m-%d_%H%M%S`（`date` シェルアウトは Win 不可のため crate 採用）。standalone HTML（disk usage＋severity別findings・i18n）。`reports::scans_dir` を pub 化して共用。実機で 空HOME→scan→html生成→/reports 表示→/report 配信 を検証）**④Linux trash 前提を明記 ✅**（engine/README に記載）。**＝本丸②の機能パリティも Win/Linux 向けにほぼ充足**（残: Windows のゴミ箱 runtime 実機確認、engine 側 `scan --html` 相当の CLI 化は任意）
- **v0.1.0 リリース ✅（draft）**：タグ `v0.1.0` push → desktop.yml が3OSビルド→**draft Release に7成果物**（mac universal .dmg/.app.tar.gz・Linux .deb/.AppImage/.rpm・Win .exe/.msi）。publish はユーザー判断（未署名/未notarize＝初回起動警告、Win/Linux runtime 未検証をリリースノートに明記推奨）
- **AI判定の Rust 移植（進行中・Phase 2 の scan --ai 相当）**：**①マスキング ✅**（`mask.rs`＝bash `ai_mask_findings` の忠実移植。SAFE 許可リスト＝既知コンポーネント保持／ユーザー固有dir→`<dirN>`安定エイリアス／数字・swapfileN/sleepimage/docker.raw 保持・`/`・`~` passthrough。**engine初のユニットテスト3件 pass**・clippy クリーン。プライバシー原則＝ファイル内容は一切扱わずパス/メタデータのみ）。**②aリクエスト構築＋レスポンス解析 ✅**（`ai.rs`＝`build_request`＝マスク済み findings＋system＋json_schema(recommendation enum safe_to_delete/archive_then_delete/review_first/keep・confidence high/med/low)で Messages API body 生成、`parse_response`＝error/refusal/content[0].text→judgments を解析。serde/serde_json 追加。**ユニットテスト3件**＝「実ユーザー名は body に出ない（マスク強制）」等を担保・clippy クリーン。純ロジック/ネットワーク無し）。**②b 実HTTP送信 ✅（実装・コンパイル/テスト検証／実送信は未検証）**：`ai.rs` に `resolve_provider`（優先: DISKSAGE_AI_PROVIDER>ANTHROPIC(x-api-key,anthropic-version:2023-06-01,claude-opus-4-8)>OPENROUTER(Bearer,anthropic/claude-opus-4.8)・DISKSAGE_MODEL/BASE_URL override）＋`analyze`（mask→build→ureq POST→parse、HTTP非2xxでも body 読んで API error を parse_response で整形）。`ureq`(rustls) 追加＝12秒ビルド・**ユニット計7件 pass**（provider優先/ヘッダ含む）。**実キー(BYOK)が要るため live 送信は未検証**（キーを平文で受け取らない方針）→ 3OSクロスコンパイルはCI検証。**③CLI 配線＋送信前プレビュー ✅**（`disksage-engine ai [--yes]`＝scan→**マスク済みメタデータのプレビュー表示**（＝実送信物、ファイル内容は送らないと明示）→ `--yes` で `ai::analyze` 送信→判定を index/recommendation/confidence/reasoning で出力。`--yes` 無し=プレビューのみ、キー無し=丁寧にエラー。`lang::init` で reasoning 言語も解決。実機で プレビュー（DeviceSupport→`<dir1>` 匿名化）／no-key 停止を検証）。**＝bash `scan --ai` の中核（mask/request/send/preview/判定）を engine CLI に移植完了**。**serve UI への AI 判定表示 ✅**（`/ai` POST で背景 `analyze`→findings 各行に 🧠 バッジ[推奨=safe_to_delete/archive_then_delete/review_first/keep を色分け・確信度・理由]、opt-inボタン＋「マスク済みのみ送信」注記、判定中バナー＋2秒refresh、API error 整形、no-key 案内。新scanで ai リセット。`Finding` に derive(Clone)、`overview_html` を `page.rs` へ分離し serve.rs 300行維持。実UI検証：no-key→案内／ダミーキー→button→判定中→401整形。成功バッジはコード実装＝実キーで確認）。**監査ログの Rust 移植 ✅**（`audit.rs`＝bash `--ai-log` 相当。`--ai-log` or `DISKSAGE_AI_LOG=1` で `$DISKSAGE_HOME/ai-logs/<stamp>/` に `request.json`（実POST body・マスク済）/`response.json`（生レスポンス＝成功でもHTTPエラーbodyでも）/`masking.tsv`（`real\tmasked\tanonymized`）を保存。`ai::analyze_with_audit` が **送信前に request+masking を書き**（＝ネットワーク失敗しても監査が残る）**送信後に response** を書く。ログ失敗は解析をブロックしない[`let _ =`]。`masking.tsv` は `build_request` と**同じ fresh Aliases・同一順序**で再計算＝モデルが見た内容の忠実な記録。`masking.tsv` は実パス含む＝ローカル限定・非共有。**ユニット2件**[real→masked対応・masked列に実名が出ない]＝計9件 pass・clippy クリーン。**実機検証（ダミーキー・throwaway DISKSAGE_HOME）**：3ファイル生成／request.json にマスク済`<dir1>`・APIキーは body 非混入（ヘッダのみ）／response.json に authentication_error JSON を捕捉。CLIは `ai --ai-log`、serve は `DISKSAGE_AI_LOG=1` で起動）。実送信は BYOK キー必須でユーザー実行

### メニューバー常駐 ✅: Tauri トレイ（SwiftBar 実験→撤去→自前トレイに置換）

**アイデア（ユーザー発案）**: 空き容量を右上メニューバーに常時表示し「0近くになる前に気づく」＝DiskSage の中核価値（未然察知）のアンビエント層。**この発想は正しい**（実験中に実機が 923MB まで落ちたのを `💾` が赤で即警告＝有効性を実証）。

**やったこと（記録）**: PoC として SwiftBar/xbar プラグイン `menubar/disksage.30s.sh` を作成（`disksage-engine df --json` を30秒毎→`💾 <free>`、85%橙/95%赤）。動作確認のため実機に `brew install --cask swiftbar` して起動・検証（PR #20 でマージ）。

**なぜ撤去したか（記録）**:
1. **Mac 専用**：SwiftBar/xbar は macOS 限定。プロジェクト方針は Tauri→**マルチプラットフォーム**なので方向がズレる。
2. **サードパーティに任意スクリプトを常駐自動実行させるモデル**が、DiskSage の「Privacy first / Transparent」原則と相性が悪い。初回に**オートメーション/カレンダー/リマインダー**権限を要求（他プラグイン用の宣言）し、ユーザーが「危険」と感じて拒否＝正しい判断。
3. SwiftBar 自体は MIT の正規 OSS で無害だが、上記2点で不採用。

**撤去内容**: `brew uninstall --cask swiftbar`＋プラグイン symlink＋`defaults delete com.ameba.SwiftBar`（2026-09-16 実施）。repo からも `menubar/` を削除。

**置換（実装済 ✅・ユーザー目視確認済）**: `desktop/src-tauri/src/lib.rs` に **Tauri トレイ**を実装。`setup_tray()`＝`TrayIconBuilder`（id=`disksage-tray`）で `set_title(free_title())` にバー表示、メニュー（Open DiskSage / Quit）、30秒毎に別スレッドから `tray_by_id().set_title()` で更新。空きは **`sysinfo` で in-process 取得**（`free_title()`＝起動ディスク`/`の available、fallback は最大disk）＝**サブプロセスも権限要求も無し**（SwiftBar の権限ダイアログ問題が消える）。Cargo に `tauri features=["tray-icon"]`＋`sysinfo`。`cargo build` 38秒で通過→起動・無クラッシュ→**ユーザーがメニューバーに `💾 <空き>` を目視確認**（2026-09-16）。`TrayIcon::set_title` は macOS対応/Win非対応/Linux部分（[APIリファレンス](https://docs.rs/tauri/latest/tauri/tray/struct.TrayIcon.html)）＝Win/Linux では将来アイコン＋tooltip＋メニューで空きを見せる。
- engine crate 統合 ✅：desktop の `free_title()` は `disksage_engine::df::startup_free()`＋`util::human()` を呼ぶ（sysinfo 直呼び重複を解消・CLI と同一ロジック）。desktop Cargo に `disksage-engine = { path = "../../engine" }`
- **トレイ恒久化 ✅（2026-09-25）**：`lib.rs` に3点実装＝①**窓を閉じても常駐**（`on_window_event` の `CloseRequested` で `window.hide()`＋`api.prevent_close()`＝quit しない・トレイに残る）②**Dockアイコン非表示**（macOS `set_activation_policy(ActivationPolicy::Accessory)`＝メニューバー専用）③**ログイン時自動起動トグル**（`tauri-plugin-autostart` v2・`Builder::new().app_name("DiskSage").build()`＝公式 v2 API を context7 で確認、旧 `init(MacosLauncher…)` は非推奨。トレイに opt-in `CheckMenuItem`「Start at Login」＝透明性重視で自動登録せずユーザー操作。`app.autolaunch().enable/disable/is_enabled`、capabilities に `autostart:default` 追加）。**検証**：dev ビルドで compile＋clippy クリーン（`set_activation_policy` は `()` 返り＝`let _` を clippy が指摘→修正）。**注意**：dev ではログイン項目が debug バイナリ(`target/debug/desktop`)を指す＝実自動起動はバンドル版で。GUI 実挙動（閉→隠れる/Dock消滅）はユーザー目視で確認。desktop は CI 非対象のためリリースビルド(desktop.yml 3OS)がクロス OS コンパイル検証を兼ねる
- 残（磨き込み）: 配布は #17 の .dmg CI に同梱／`:8765` を既存プロセスが掴んでいると in-process serve が bind 失敗（既存 UI にフォールバック＝機能はする）
- **言語切替を即時反映 ✅（2026-09-25）**：`lang.rs` を `OnceLock<bool>`（起動時固定・再設定不可）→ `AtomicBool` + `refresh()` に。`/settings` の POST で `write_lang` 後 `lang::refresh()` を呼ぶ＝**設定変更が次のリクエストで即反映**（旧: 再起動まで英語のまま＝ユーザーが「日本語にしたのに英語」で面食らう問題）。settings 注記も「再起動不要」に更新。**実サーバ検証**（throwaway HOME・env空）：default=設定(JA・AppleLocale ja_JP)／POST en→Settings 即時／POST ja→設定 即時／POST 空→AppleLocale で JA。clippy クリーン・9テスト pass。**根本原因メモ**：ユーザーが「英語で急に出る」と感じたのは、旧セッションの英語固定 bash serve が `:8765` を占有し desktop の engine serve(=AppleLocale で日本語)が bind できず英語UIにフォールバックしていたため（＝検出バグではなく状態）。engine serve は OS ロケールを正しく日本語に解決する
- **クロスプラットフォーム言語自動判定 ✅（2026-09-25・`sys-locale`）**：`lang.rs` の detect() を macOS 限定の `defaults read AppleLocale`（サブプロセス）→ **`sys-locale` crate**（`get_locale()`＝mac/Win/Linux 共通で "ja-JP" 等を返す）に置換。**動機**：旧実装は AppleLocale しか見ず、**Windows/Linux では自動デフォルトが英語**に落ちていた＝日本語ユーザーが英語で面食らう。precedence は DISKSAGE_LANG→config→LC_ALL/LANG→**OSロケール(sys-locale)**→en。実サーバ検証（env クリア・throwaway HOME）：sys-locale から `設定`(JA) を確認。clippy クリーン・9テスト pass。サブプロセス起動も不要に
- **保存レポートのナビ修正 ✅（2026-09-25）**：`/report?stamp=` が保存済み standalone HTML をそのまま返し**サイドバー消失＋戻る導線なし**だった不具合を修正。`reports::saved_report_body`（`body_inner` で `<body>` 内側を抽出）で本文だけ取り出し、serve の shell（サイドバー付き）に**読み取り専用バナー＋「← スキャンに戻る」**を添えて埋め込む。実サーバ検証：sidebar(position:fixed)／戻るリンク／本文／traversal 404 を確認。ユーザー指摘「レポートを開くとサイドメニューが消えて戻れない」への対応
- **AI トークン使用量の表示 ✅（2026-09-25）**：`ai.rs` に `Usage{input_tokens,output_tokens}`＋`Analysis{judgments,usage}` を追加。`parse_response` が API レスポンス top-level の `usage` を取り込み、`analyze`/`analyze_with_audit` が `Analysis` を返す。serve の AI パネルに **🪙 入力/出力トークン**を表示、CLI `ai` も判定後にトークン要約を出力。**コストの $ は出さない**（モデル別価格は変動＝憶測回避。トークン数は API 由来の事実のみ）。ユニットテストで usage 解析を担保（input10/output5）＝9件 pass・clippy クリーン。live 表示は BYOK 実キー必須のため未検証（他AI送信同様）。ユーザー質問「何を聞いて何が返ったか・トークンいくら」への回答＝監査ログ(--ai-log)＋この使用量表示
- **Quick / Full（じっくり）スキャン ✅（2026-09-25）**：Quick（既定・既知パターンを高速表示）に加え、**Full scan**（POST `/fullscan`）で深掘り2種を追加＝**`top.rs`**（大きいフォルダ＝$HOME直下＋Library各subdir＋隠しキャッシュを**並列 du**、bash `cmd_top` 移植）／**`flow.rs`**（最近増えたファイル＝500MB超・30日以内、node_modules/.git/Caches/.cache を prune、bash `find_flow_type_files` 移植・メディア拡張子は「外付けへ退避」マーク）。`deep.rs`＝`DeepScan{top,flow}`＋`run()`＋`section_html()`（トグルボタン/実行中バナー/結果2セクション）。serve は `ScanState.deep`/`deep_running`＋`/fullscan` を背景スレッドで実行（$HOME全走査のため）・新スキャンで deep もクリア・実行中は2秒 refresh。**engine 未移植だった top/flow をここで移植**＝bash とほぼ parity。**ファイル分割**：serve.rs が363行になったため `sidebar`/`shell`→`page.rs`、AIパネル(`ai_controls`/`ai_button`/`ai_configured`)→新 `ai_ui.rs`（ScanState 依存を外し `(ai, running)` 引数化）に抽出＝**全ファイル300行以下復帰**（serve252/deep130/page103/ai_ui78/flow73/top64）。実サーバ検証（throwaway HOME）：Quickに「じっくり」ボタン→POST→大きいフォルダ/最近増えたファイル出現。clippy クリーン・9テスト pass。ユーザー要望「パッと開きたい人と根掘り葉掘りしたい人」への対応
- **AI プロバイダに Claude CLI 追加 ✅（2026-09-25・BYOKキー不要）**：`claude_cli.rs`＝ユーザーが入れてログイン済みの **Claude Code を `claude -p` でサブプロセス実行**し AI 判定（API キー不要＝サブスク/ログインをそのまま利用）。**Claude Code のトークンを流用するのではなく `claude` を正規起動**する点が肝（規約/セキュリティOK）。**実測で仕様確定**（`claude -p "…" --output-format json --json-schema <inline>` < /dev/null）：返り値の **`structured_output.judgments`** に構造化判定、`usage`（input/output）＋**`total_cost_usd`**。→ `ai::build_prompt`（system+マスク済findings を1プロンプト化、`user_text`/`system_text` を HTTP経路と共有）＋`output_schema` を渡す。`resolve` 優先順位：`DISKSAGE_AI_PROVIDER=claude-cli` 明示 → 他明示provider → 自動（キー未設定 かつ `claude` が存在）。`available()` は spawn せず既知パス（`~/.local/bin/claude` 等・`DISKSAGE_CLAUDE_BIN` 上書き可）を探索＝GUI(.app) の狭い PATH 対策。`Analysis` に `cost_usd` 追加＝CLI 経路のみ **$ を正確表示**（HTTP は価格未知で $ 出さない方針は維持）。監査ログ(--ai-log)も CLI 経路対応（prompt=request / 生JSON=response）。ai_ui は `ai::available()`（key か claude）でボタン出し分け＋トークン/コスト表示。プライバシー不変＝マスク層を通したメタデータのみ。**⚠️ コスト注意**：`claude -p` は Claude Code 自身の巨大コンテキスト（cache_creation ~90k tokens）を毎回積むため **API 直叩きより1回が高い**（実測 $1.01/回）。サブスク運用なら実費ゼロ（使用枠消費）だが API 課金だと高額＝UIで cost 明示。**ユニット2件**（実エンベロープの parse・エラー）＝計11件 pass・clippy/fmt クリーン。**実 e2e（`ai --yes` 経由の統合送信）は追加 ~$1 課金回避のため未再実行**＝実測(1回)＋parse単体＋コードレビューで担保。ユーザー質問「Claude 入れてたら使ってくれる運用が嬉しい」への回答＝この claude-cli プロバイダ
- **AI プロバイダに Ollama 追加 ✅（2026-11-11・ローカルAI・キー不要）**：ユーザー要望「Ollama とつなぎたい・ポートフォワーディングでポートが変わるので URL 変更可に・接続テスト・モデル一覧取得も」への対応。`ollama.rs`＝端末上の Ollama で AI 判定（**APIキー不要**）。**公式 API を context7 で確認**（https://docs.ollama.com/api）してから実装：**native `POST /api/chat`** に `format`＝`ai::output_schema()`（JSON schema）で構造化出力・`stream:false`、**`GET /api/tags`** で導入済みモデル名を取得。**プロンプト/マスキングは既存と完全共有**＝`ai::system_text`/`ai::user_text` を `pub(crate)` 化して再利用＝送信はマスク済みメタデータのみ（`ai_preview::rows` 経由、ファイル内容は不送信）。token は `prompt_eval_count`/`eval_count` を `Usage` に、cost は None（ローカル＝無料・価格推測しない方針）。**設定の一本化**：provider 選択を `selected_provider()`（env `DISKSAGE_AI_PROVIDER` → config `ai_provider` → 自動）に集約＝env/CLI/GUI が一致。`use_ollama()`＝provider==ollama で `analyze` が `ollama::run` に分岐、`available()` にも追加（到達性チェックは送信時＝Scan 画面はブロックしない）。URL/モデルは **config `ollama_url`/`ollama_model`**（env `DISKSAGE_OLLAMA_URL`/`DISKSAGE_OLLAMA_MODEL` が優先・既定 `http://localhost:11434`・末尾 `/` 除去）。**Settings UI 拡張**（`settings.rs`）：①AI プロバイダ `<select>`（Auto/Anthropic/OpenRouter/Ollama/Claude Code）②Ollama 節＝URL 入力＋**モデル `<select>`（`/api/tags` から自動）＋「💾 保存してテスト」**＝保存→再読込で `list_models()` を叩き「✅ 接続OK · N モデル」/「⚠️ 接続できません: …」を表示（＝接続テスト兼モデル更新）、到達不可時はモデル free-text にフォールバック。BYOK キー節の provider 欄は `key_provider` に改名（新 provider 選択と名前衝突回避）。監査ログ(--ai-log)も Ollama 対応（request/masking/response を保存）。**実機 e2e 検証（ローカル Ollama 稼働・qwen2.5:0.5b）**：/settings で「接続OK · 1 モデル」＋qwen をドロップダウン表示／provider=ollama＋model 保存→config 書込確認／**実判定実行→6 件の構造化 judgment＋トークン 704/608 を取得**（build_request→/api/chat→format→parse→UIバッジの全経路をライブ確認）／bad URL→「接続できません」＋free-text フォールバック。**ユニット4件追加**（build_request マスク/format・正常 parse・error・tags parse）＝engine 計19件 pass・clippy/fmt クリーン・全ファイル300行以下。コスト実費ゼロ（ローカル）＝claude-cli の $1/回 や BYOK 課金の代替。**残（任意）**：OpenAI 互換 `/v1/chat/completions` 経路（現状は native `/api/chat` のみ）、Ollama cloud、think モデルの思考出力の扱い
- **集計ドリルダウン＋個別選択削除 ✅（2026-09-25）**：`node_modules_aggregate`/`library_caches` の**集計もの**（丸ごと削除は危険なので従来チェックボックス無し）を、**内訳に展開して個別に選んでゴミ箱へ**できるように。`breakdown.rs`＝`Kind`(NodeModules/LibraryCaches)・`items()`（NodeModules=~/Development 配下の各 node_modules を走査・nested内は二重計上回避／LibraryCaches=~/Library/Caches 直下の各アプリ）サイズ降順 top100・`is_deletable()`=**構造的検証**（スコープ＋形＋存在＝クライアントの任意パスを信用しない）・`page()`（個別チェックボックス＋赤い削除ボタン+JS confirm＋戻る）・`handle_post()`（parse→検証→to_trash→redirect）。findings に「🔍 内訳を見て選ぶ →」リンク（`Kind::for_finding`）。serve に GET/POST `/breakdown`。**実サーバ検証**：projA/projB の node_modules 列挙＋チェックボックス／不正kind→404／**範囲外パス(/etc/hosts)POST→ゴミ箱移動されず（構造検証OK）**／有効パス選択→source から消え未選択projAは残存。**安全性の再確認**：`to_trash` は osascript の Finder move-to-trash（rm しない）。**重要な学び**：`ls ~/.Trash` はシェルに Full Disk Access が無いと **TCC でブロックされ空に見える**（＝消えたのではない）。AppleScript 返り値 `…of item .Trash of folder <user>…` が `~/.Trash` 移動を明示＝復元可を確認。全ファイル300行以下（serve291/breakdown236/findings144）・clippy/fmt クリーン・11テスト pass。ユーザー要望「集計の中身を見て、実際にどのファイルが消えるか選んで確認して削除したい」への対応
- **AIツール実体の検出パターン追加 ✅（2026-10-16・JSONのみ）**：ユーザー気づき「昨今のAIツールがランタイムで結構容量を食う」（Claude desktop のストレージパネルで**ランタイム14.3GB**を目撃）への対応。実パス特定＝`~/Library/Application Support/Claude/vm_bundles/claudevm.bundle/`（`rootfs.img` 8.1GB＋`sessiondata.img` 3.4GB＋`rootfs.img.zst` 1.1GB＝約12.6GB＝Claude Code/Desktop のワークスペース VM）。`patterns/builtin.json` に **`claude_vm`**（`~/Library/Application Support/Claude/vm_bundles` >5GiB・**info**・action=当初「Claude が管理。設定→ストレージから整理」と記載）を追加＝**Rust 変更ゼロ**（#67 外出しの再実証）。**⚠️訂正（2026-11-20）**：当初 action 文言「設定→ストレージから整理」は**ハルシネーション（公式にそんな設定は無い）**。実際は既知の未解決バグ（[anthropics/claude-code#65577](https://github.com/anthropics/claude-code/issues/65577)＝rootfs.img が無制限に育ち自動回収されない）。正しい回収手順＝Claude 終了→`rootfs.img` だけ削除（`rootfs.img.zst` から再構築）→`sessiondata.img` は残す（非公式回避策）。**⚠️設計判断の再訂正（2026-11-21）**：当初の訂正では action に `rm rootfs.img` の具体手順を書いたが、ユーザー指摘「破壊的で非公式な手順を DiskSage が“指示”するのは行き過ぎ・基本安全なものが良い」で方針変更。**DiskSage の action は削除レシピを書かず**「既知バグ(#65577)で自動回収されない・公式整理機能無し・DiskSage は触らない・非公式回避策は Issue 参照（自己責任）」に留める（`photos_library` の "Do NOT delete" と同じ info の扱い＝消し方でなく事実と守り方を書く）。「再起動で直る」等の未検証推測は書かない。builtin.json / README も同方針に修正。教訓: アプリ挙動を未検証で断定しない＋**破壊的・非公式操作は DiskSage から指示しない**（never auto-delete／透明性／安全第一）。**severity は info・DELETABLE 非対象**＝手削除を促さず Claude 自身の整理へ誘導（ツールを壊さない／never auto-delete 原則）。実機 scan で `claude_vm 12.8GB info` 発火＝パネルと一致。13パターン・テスト13件 pass・clippy/fmt クリーン。プライマリ персона（Claude Code ヘビーユーザー）にど真ん中。**残（任意）**：Cursor/VSCode は electron_cache で Cache系は拾うが AppSupport 全体は非対象（設定/拡張含むため）／LM Studio・HF等は `~/.cache`(user_cache) で部分カバー
- **UIで「AIに渡す内容」を確認 ✅（2026-10-06・透明性C）**：serve に **`/ai-preview`** ページを追加＝現 findings の **実パス → 送信値(マスク後) → 送信される説明** を表で表示（送信ゼロ・常時確認可）。AIパネルに「🔒 送信される内容を確認」リンク。**`ai_preview.rs`** 新設＝`rows()` が**マスキングの唯一のソース**（path→同 alias で desc もマスク）で、**`ai::user_text` もこの rows から request を組む**＝「UIで見える内容」＝「実際に送る内容」を**コード上で保証**（ずれ得ない）。`page_html` は i18n・`✓ masked` マーク付き。ai.rs の inline マスクを rows 呼び出しに置換＝重複解消＋ `use crate::mask` 不要に。**実サーバ検証**（throwaway・Claude Cache 600MB）：`/ai-preview` に「`~/…/Claude`（ローカルのみ）→ `~/…/<dir1>` ✓masked → `<dir1> の Electron キャッシュ`」。clippy/fmt クリーン・13テスト。**既知**：ai.rs は 435行（300超＝分割候補・本PRで441→435に微減。pre-existing）
- **AIマスキング強化（説明文も）＋無料オフライン監査 ✅（2026-10-06）**：ユーザー「AIに何を渡したか・ちゃんとマスクされてるか知りたい」への対応で**穴を1つ発見・修正**。**A（説明文マスク）**：従来 path は `<dirN>` にマスクされるが **description にアプリ/ベンダー名が残っていた**（例 electron_cache の "Claude の Electron キャッシュ"＝path は `<dir2>` なのに説明で "Claude" が漏れる）。`mask.rs` に **`mask_text(text, aliases)`**（path masking と**同じ Aliases** で description 内の実名を同トークンに case-insensitive 置換・`replace_ci` は lowercase で byte長が変わる場合は exact-case fallback で安全側）を追加し、`ai.rs` の `user_text` で **path をマスク→その alias で description もマスク**（HTTP/CLI 両経路で有効＝`user_text` 共有）。**pattern_id は残す**ので AI は種類判定可能（判定品質は維持・漏れだけ封じる）。ローカル表示は実名のまま（AI 送信版のみマスク）。**B（送信せず無料監査）**：`ai --ai-log`（`--yes` 無し）で **送信せずに `request.json`＋`masking.tsv` を生成**（`write_preview_audit`＝`build_prompt`＋`write_masking`・`response.json` は書かない＝API キー不要・課金ゼロ）。プレビュー表示も description マスク済みに統一。**実機検証**：プレビューで `<dir2>/<dir3> の Electron キャッシュ`（Claude/obsidian 消失）／`ai --ai-log` で request.json＋masking.tsv のみ生成（response.json 無し＝未送信）／**request.json のアプリ名出現数=0**。mask_text 単体テスト追加＝計13件 pass・clippy/fmt クリーン。**＝CLAUDE.md 既知残課題「description にベンダー名残留」を解消**
- **新パターン3種を JSON だけで追加 ✅（2026-09-26・コード変更ゼロ）**：`patterns/builtin.json` に `photos_library`（~/Pictures/Photos Library.photoslibrary >10GiB・**info**・「二度と戻せない・削除するな・iCloud最適化 or 外付けへ」）／`apple_mail`（~/Library/Mail >5GiB・low・IMAP再同期／添付整理）／`downloads_folder`（~/Downloads >5GiB・low・古いインストーラ整理）を追記。**Rust は一切触らず**＝#67 の外出しの成果を実証。全て report のみ（DELETABLE 非対象＝ワンクリック削除不可・特に写真は info で誤削除防止）。実機 scan で `downloads_folder: 7.2 GB` 発火を確認（photos/mail は閾値未満で非発火＝正しい）。builtin パース単体テスト12件 pass・clippy/fmt クリーン。README 検出表にも追記
- **パターンの JSON 外出し ✅（2026-09-26）**：単純な「ディレクトリ×閾値」系9パターン（ollama_models/user_cache/npm_cache/pnpm_store/library_caches/xcode_derived_data/ios_devicesupport/coresimulator_caches/coresimulator_devices）を **`patterns/builtin.json`** に外出し＝コードのハードコードを廃止。`engine/src/patterns.rs`＝`include_str!("../../patterns/builtin.json")` で同梱＋`$DISKSAGE_HOME/patterns.json` でユーザー/コミュニティ追加（`OnceLock` で1回ロード）。`PatternJson`（id/path|paths/threshold_gib/severity/label_en,ja/action_en,ja）→ `compile()` で `Pattern`（id/severity は **1回だけ intern して `&'static str`**＝`Finding` の型は不変・毎スキャンのリークを回避、label/action は owned・is_ja で選択）。`scan.rs` は9個の `dir_pattern` 呼び出し→`patterns::all()` 汎用ループに置換、`dir_pattern` 削除。**特殊ロジックはコードのまま**（node_modules集計/docker_raw/iphone_backup/apfs_snapshots/vm_swap/electron_cache）。`paths` 配列で pnpm の mac/linux fallback を表現。severity は既知値へマップ（不明→info）。**検証**：builtin.json parse 単体テスト（+1＝12件）／実機 scan で JSON駆動の library_caches・ios_devicesupport が発火＝従来と同一 id／**ユーザー patterns.json 追加が再ビルド無しで反映**（custom_mytool 実証）。`patterns/README.md` にスキーマ＋CC-BY-SA 明記（コード=Apache-2.0／パターン=CC-BY-SA の方針に合致）。README の「declarative JSON」記述を実態に更新。clippy/fmt クリーン。ユーザー要望「パターンを JSON 外出し」への対応
- **engine パターン parity 完成 ✅（2026-09-26）**：bash にあって engine に未移植だった **`coresimulator_devices`**（~/Library/Developer/CoreSimulator/Devices >5GB・medium・DELETABLE 済＝削除でシミュレータ状態消失）と **`electron_cache`**（~/Library/Application Support/<app> の Cache/Code Cache/GPUCache 合計 >500MB・アプリ別 finding・safe・path=アプリ本体なので DELETABLE 非対象＝report のみ）を engine `scan.rs` に移植。`check_electron_cache`＝appsup 直下を走査し3キャッシュ合計。実機で Claude 1.1GB / obsidian 786MB を検出＝bash と一致。**＝engine の finding パターンが bash と完全 parity**（残る flow_type は engine では Full scan で対応済）。clippy/fmt クリーン・11テスト
- **AI キーの OS キーチェーン保存 ✅（2026-09-26・`keyring`）**：設定画面に **AI（BYOK）キー欄**を追加＝プロバイダ選択（Anthropic/OpenRouter）＋パスワード入力→**OS キーチェーン**（mac Keychain / Win Credential Manager / Linux Secret Service）に保存。`secret.rs`＝`keyring` crate ラッパ（service=`disksage`・account=env名 `ANTHROPIC_API_KEY`/`OPENROUTER_API_KEY`・get/has/set/delete）。Cargo `keyring = { version="3", features=["apple-native","windows-native","sync-secret-service","crypto-rust"] }`（crypto-rust で Linux も pure-Rust＝openssl/dbus 不要）。`ai::resolved_key` で **env → キーチェーン** の順に解決（`resolve_provider` と `use_claude_cli` の「キー有無」判定の両方に反映）。`settings::handle_post` が lang フォームと AI フォームを判別（AI キーは keychain のみ・**config には絶対書かない**＝設計原則「平文保存禁止」）。キー値は画面に一切表示せず「保存済み(プロバイダ名)」＋「保存キーを削除」だけ。**GUI(.app) からも BYOK キー設定可**＝Finder 起動で env が渡らない問題も解消（claude-cli と合わせAI が使える3経路：env / keychain / claude CLI）。**実機往復検証**：未保存表示→ダミー保存(303)→「キーチェーンに保存済み」読み戻し→**config に平文キー無し**→クリアで keychain 削除、を確認（ダイアログ無し）。keychain はグローバルで DISKSAGE_HOME 分離不可＝テストは security コマンドで後始末。ユニットテストは付けない（keychain バックエンドが要る＝CI headless で不可）。全ファイル300行以下・clippy/fmt クリーン・11テスト。ユーザー要望「BYOK キーを安全に設定したい」への対応
- **ドリルダウンに `~/.cache` 追加 ✅（2026-09-25）**：`Kind::UserCache`（`user_cache` finding）を追加＝`~/.cache` 直下の各開発ツールキャッシュ（uv/huggingface 等）を個別選択削除。cache系2種を `container_for()`＋`list_subdirs()` に共通化。findings リンクは `for_finding` 経由で自動対応（findings.rs 変更不要）。実サーバ検証：uv/huggingface 列挙＋範囲外パス拒否。clippy/fmt クリーン・11テスト
- **v0.1.1 公開 ✅（pre-release・2026-09-25）**：engine CI/#45・監査ログ/#44・npm/pnpm パターン/#46・トレイ恒久化/#47 を含む初の**世界公開**リリース。タグ `v0.1.1`→desktop.yml で3OSビルド成功→7成果物（mac .dmg/.app・Linux .deb/.AppImage/.rpm・**Win .exe/.msi**）。未署名・Win/Linux runtime 未検証のため **prerelease** ラベル＋リリースノートに SmartScreen/Gatekeeper 回避手順を明記。Windows 実機での runtime 検証が初回（未実施）

### 将来 Phase（0.3+）: Rust リライト

- スキャンエンジンを Rust (walkdir, tokio) に
- UIは Tauri 2.x (Rust + WebView) で GUI 化
- Electron を避ける理由：**容量管理アプリ自体が重い自己矛盾を回避**

詳細は `docs/企画書.md` 7.1節。

---

## 絶対に守る設計原則

1. **Never auto-delete.** DiskSage は「提案」のみ。削除は常にユーザー承認。`rm -rf` を自動実行する機能は絶対に追加しない。
2. **Safer than CleanMyMac.** 削除は常にゴミ箱経由。「完全削除」は追加の明示承認が必要。
3. **Privacy first.** `--ai` モードでも、送るのはファイル名・パス・メタデータのみ。**ファイル内容は絶対に送信しない**。
4. **BYOK default.** Claude API 使うなら自分のキー。マネージド API は Pro 版（将来）の差別化要素。
5. **Transparent.** OSS、判定ロジックは全部読める。ブラックボックスは作らない。

---

## リリース手順（標準ステップ・毎回この順で）

リリースのたびに踏む定型手順。**最後の「CLAUDE.md 追記」まで含めて1リリース**（省略しない）。

1. **feature ブランチで bump**：`desktop/src-tauri/{tauri.conf.json, Cargo.toml, Cargo.lock}` の version を上げる PR（例 #133）。main 直 push 禁止。
2. **マージ**：CI 緑を確認してマージ（desktop のみ変更だと ci.yml は path filter で走らず "no checks" になり得る＝正常）。
3. **タグ push**：`git tag -a vX.Y.Z -m ...` → push。desktop.yml が3OSビルド（署名・公証済み mac + Win + Linux）→ **draft Release に14成果物＋`latest.json`**。
4. **publish**：`gh release edit vX.Y.Z --draft=false --latest`（publish はユーザー操作が基本。私が叩くのはユーザーが「publish して」と言った時のみ）。
5. **公開の動作確認**：`isDraft=false`／GitHub API `releases/latest`=該当タグ／updater endpoint `releases/latest/download/latest.json` が **HTTP 200**。
6. **CLAUDE.md に GA 追記**：上の「現在のステータス」に `vX.Y.Z 正式リリース（GA・publish 済）✅` を1行追記（同梱 PR・動作確認済の事実・未検証項目を明記）。**この追記は feature ブランチ → PR で入れる**（main 直 push 禁止）。

> この6が「基本含めて欲しい機能」＝リリースを出したら必ず CLAUDE.md に記録を残す、を定型化したもの。

---

## 次にやること（優先順）

### すぐ（Phase 1）

- [ ] GitHub リポジトリ作成、disksage を push
- [ ] README の `<your-org>` を実際の組織名・ユーザー名に置換
- [ ] 実際の Mac で `disksage scan` を走らせて動作確認
- [ ] パターンの誤検出・見逃しを洗い出してチューニング
- [ ] CI（GitHub Actions で ShellCheck）
- [ ] `CONTRIBUTING.md` を書く

### 近い将来（Phase 2）

- [x] `--ai` モードの実装（Claude API 連携）✅ 完了（curl + structured outputs）
  - 入力：パス・サイズ・メタデータのみ（ファイル内容は送信しない）
  - **マスキング実装済み**：送信前に `$HOME`→`~`（ユーザー名除去）、ユーザー固有フォルダ名→`<dirN>` に匿名化。既知ツール/ベンダー名（iMobie/.ollama/node_modules 等）は判定精度維持のため保持
  - プレビュー＝実送信物（マスク済みパスを確認画面に表示）、レポートは実パス（index で突合）
  - 出力：判定（safe_to_delete / archive_then_delete / review_first / keep）+ confidence + 理由
  - BYOK・2プロバイダ対応（`ai_resolve` で自動判定）：`ANTHROPIC_API_KEY`（本家 / x-api-key）または `OPENROUTER_API_KEY`（OpenRouter / Bearer、`/api/v1/messages` が Anthropic 互換）。`DISKSAGE_AI_PROVIDER` / `DISKSAGE_AI_BASE_URL` で強制可
  - モデルは `DISKSAGE_MODEL`（既定 本家=`claude-opus-4-8` / OpenRouter=`anthropic/claude-opus-4.8`）
  - 送信前にプライバシープレビュー画面で確認（`--yes` でスキップ可）
  - 実装メモ：`ai_mask_findings` / `build_ai_request` / `parse_ai_response` / `ai_preview_and_confirm` / `run_ai_analysis` / `render_ai_section`（`disksage` 内）
  - 既知の残留：description 文に app/ベンダー名が残る（判定シグナルかつ低機微・プレビューで可視）。残課題：API キーの OS キーチェーン保管（現状は環境変数のみ）、flow-type ファイルの AI 判定対象化、description のマスキング強化
  - **監査ログ ✅**：`--ai-log`（or `DISKSAGE_AI_LOG=1`）で `~/.disksage/ai-logs/<日時>/` に `request.json`（実送信物・マスク済）/`response.json`（生レスポンス）/`masking.tsv`（real→masked 対応表＋anonymized列）を保存。`run_ai_analysis` 内で curl 後・rm 前に出力、`write_masking_log`（Python）で real/masked findings を index 突合。マスキング効果の定量確認に使える。`masking.tsv` は実パス含む＝ローカル限定・非共有。副産物: coresimulator_devices が `Developer/CoreSimulator` 未allowlistで過剰マスクと判明（今後 SAFE に追加検討）
- [ ] パターンを JSON に外出し（現在は bash にハードコード）
- [ ] より多くのパターン（Photos Library、Mail、iCloud Optimized、Time Machine local）
- [x] **署名不要の更新チェック（更新プランB）✅（2026-11-05）**：起動時に GitHub Releases を見て新版があれば Scan 画面に「⬆️ 新しいバージョン vX が公開されています → ダウンロード」バナー（リンクのみ・**自動DL/インストールはしない**）。`engine/src/update.rs`＝`check()` が公開 Releases API を UA付き GET→newest 非draft の `tag_name` を**数値比較**（`0.1.10>0.1.9` を文字列比較で誤らない）。現在版は**desktop が `DISKSAGE_VERSION` env で engine に共有**（packaged app のみ＝`disksage-engine serve` dev CLI は未設定で**チェックをスキップ**＝engine の 0.0.1 で誤検知しない）。**プライバシー/透明性**：ユーザーやファイルの情報は一切送らない公開ページ GET のみ・best-effort（offline/rate-limit/parse 失敗は黙って None）・**config `update_check`（既定ON／`off`で無効）**で opt-out、Settings にトグル＋「何も送らない」注記。serve は背景スレッドで1回チェック→`ScanState.update` に格納→Scan 画面が読む（overview 描画をブロックしない）。i18n 対応。**ユニット2件**（is_newer/parse）＝engine計15件 pass・clippy/fmt クリーン。**実機 e2e 検証**（throwaway HOME・port分離）：古い版(0.1.0)名乗り→GitHub の v0.1.9 を取得しバナー＋`releases/tag/v0.1.9` リンク／最新版(0.1.9)名乗り→バナー0件／トグルOFF→0件／POST で `update_check=off` 保存・ON で行削除（既定ON）。**残（任意・更新プランC）**：署名（`tauri signer generate`）＋`tauri-plugin-updater`＋`latest.json` による in-app 自動DL/インストール＝署名の仕組み整備とセット
- [x] **in-app 自動更新（更新プランC・トラックB）✅ 実装（2026-11-05）**：上の"通知だけ"を、**Tauri アップデータで本物の DL＋インストール＋再起動**に格上げ。`tauri-plugin-updater`＋`tauri-plugin-dialog` 追加、`tauri.conf.json` に `bundle.createUpdaterArtifacts=true`＋`plugins.updater`（**公開鍵**＝`tauri signer generate` 生成分を埋め込み／endpoints＝`releases/latest/download/latest.json`）、capabilities に `updater:default`/`dialog:default`。**トレイ駆動**＝「Check for Updates…」を追加（`check_update()` async：`app.updater()?.check()`→ありなら OkCancel ダイアログ→`download_and_install`→`app.restart()`／無しは「最新です」／失敗は整形表示）。**なぜトレイか**：UI は engine が `127.0.0.1:8765` 配信＝**別オリジンで Tauri JS API を呼べない**ため Rust 側から駆動。CI(`desktop.yml`)に `TAURI_SIGNING_PRIVATE_KEY`(+PASSWORD) env を追加＝`createUpdaterArtifacts` と合わせ tauri-action が bundle 署名＋`latest.json` 自動生成/アップロード（`uploadUpdaterJson` 既定true）。**検証**：desktop `cargo check`＋clippy クリーン＋`cargo fmt`。**⚠️ 重要な制約（要・次アクション）**：endpoint の `releases/latest/` は **GitHub が prerelease を除外**＝全リリースが prerelease の現状では **404 で更新を検知できない**。→ **自動更新の実解禁は、トラックA（署名＋公証）で prerelease を外して正式リリースにするのと同時**。それまでは updater はコードとして入っているが inert（鍵secret未投入なら署名もされず無害）。**ユーザー操作待ち**：GitHub Secrets に `TAURI_SIGNING_PRIVATE_KEY`（秘密鍵は `~/.tauri/disksage-updater.key`・空パスワード）投入／（任意）`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`。**実 e2e（旧版→新版の自動更新）は未検証**＝署名secret投入＋updater付き版を2つ出す必要があり、トラックA解禁と同時に実機確認する。出典: [updater](https://v2.tauri.app/plugin/updater/)・[macOS signing](https://v2.tauri.app/distribute/sign/macos/)
- [x] **更新プランC・トラックA（Apple 署名＋公証）＋ v0.1.11 初 GA ✅（2026-11-09）**：`desktop.yml` の tauri-action に Apple env を追加＝`APPLE_CERTIFICATE`/`APPLE_CERTIFICATE_PASSWORD`/`APPLE_SIGNING_IDENTITY`＋公証（Apple ID ルート）`APPLE_ID`/`APPLE_PASSWORD`(app用パスワード)/`APPLE_TEAM_ID`。tauri-action は **APPLE_CERTIFICATE があれば署名を有効化し Apple-ID 資格情報で公証**、全部空なら未署名ビルド（＝配線は安全）。Linux/Win では無視・`tauri.conf.json` は env 駆動のため signingIdentity 追記不要。**GitHub Secrets 7件投入済**（Apple 6＋updater 1・Developer ID 証明書は1枚で全アプリ使い回し可）。**v0.1.11 を正式リリース（prerelease 無し・`--latest`）で publish → B+A 同時解禁**。**実証（実測）**：3OS ビルド全 success（macOS 署名＋公証通過）／成果物14点（bundle＋`.sig`＋`latest.json`）／`latest.json` に darwin/windows/linux 署名付きエントリ／**GitHub API latest=v0.1.11**／**updater endpoint `releases/latest/download/latest.json` が HTTP 200**（＝prerelease 404 問題が GA 化で解消を実測）。**プロセス**：PR #78（Apple env 配線・空secretでも安全）→ #79（bump 0.1.11）→ tag→署名ビルド→ full release publish。**残（次回実証）**：旧→新の**実自動更新**は v0.1.12 を出したとき v0.1.11 のトレイ「Check for Updates…」で初実機確認（部品＝署名/latest.json/endpoint200/「最新です」経路は検証済）。**Windows/Linux は未署名のまま**（今回 Apple のみ・SmartScreen 残る）＝将来 Windows コード署名は別トラック。出典: [updater](https://v2.tauri.app/plugin/updater/)・[macOS signing](https://v2.tauri.app/distribute/sign/macos/)
- [ ] Homebrew tap 対応
- [ ] 外付けドライブへの退避ウィザード

### 中期（Phase 3）

- [ ] Rust リライト
- [ ] Windows 対応（WSL2 VHDX、Docker Desktop、Adobe等）
- [ ] Linux 対応（Flatpak、systemd journal、Docker）

### 長期（Phase 4）

- [ ] Tauri GUI 版
- [ ] Sudden Growth Detector（急増検知）
- [ ] パターンライブラリのコミュニティ化（PR 受け入れ態勢）
- [ ] Pro 版（マネージド API、複数端末、分析ダッシュボード）

---

## よくやりがちな罠（避ける）

### Bash スクリプトの罠

- `set -euo pipefail` は**使わない**。find/du/stat で permission denied が頻発するため、個別エラーは許容する必要がある。現状 `set -uo pipefail` のみ。
- `find | head -1` は `pipefail` 下で SIGPIPE エラーを起こす。`|| true` でガード。
- スペース入りパスは必ずクォート。`"$path"` で囲む。

### macOS 固有

- `df -h /` は**システムボリュームしか見えない**。`df -h` で全ボリューム、`diskutil apfs list` でコンテナ構造を確認。
- `tmutil listlocalsnapshots /` は Time Machine のみ。`diskutil apfs listSnapshots /` も必要。
- **フルディスクアクセス権限**がないと `~/Library/` 配下でダイアログ連発。README にセットアップガイド追加予定。

### プライバシー

- **ファイル名にも個人情報が含まれる場合がある**。AI モードに送る前に、ユーザーが確認できる画面が必要。
- **API キーは Keychain 保管**。平文保存は禁止。

---

## ユーザーペルソナ

### プライマリ

- **Tech Founder / CEO-Engineer**（30代後半〜40代）
- 10+ プロジェクト並走、Docker + Ollama + Claude Code で開発
- 200+ MVP の個人ポートフォリオ、Node/Bun/TypeScript 中心
- バックアップ戦略ゼロ、クラウド課金を避けたい、NAS は欲しいが買ってない
- 「整理する時間がない」が口癖
- CleanMyMac は「勝手に判断される感じが嫌」で離脱

### セカンダリ

- AI ネイティブ開発者（Whisper、SD、LLM モデル大量保持）
- プライバシー志向層（OSS・透明性重視）
- Claude Code / Codex ヘビーユーザー

---

## 関連ドキュメント

- `README.md` — ユーザー向け、OSS 公開用
- `docs/企画書.md` — 詳細な企画書（元々 docx）
- `docs/要件定義.md` — 機能要件・非機能要件
- `docs/セッション_20260420.md` — プロジェクト発端となった1日のログ
- `LICENSE` — Apache-2.0

---

## 開発者向けメモ

### テスト

現状ユニットテストはなし。MVP 完成後に bats-core で書く予定。

```bash
# 動作テスト（手動）
./disksage scan
./disksage snapshot
./disksage trend
```

### コーディング規約

- Bash: Google Shell Style Guide 準拠
- Python 3 embedded: PEP 8 準拠
- コメントは日本語 OK（国内ユーザー多数想定）だが、関数名・変数名は英語
- 将来の Rust: rustfmt + clippy

### パターン追加の手順（当面）

1. `disksage` の `scan_patterns()` 関数に検出ロジックを追加
2. `add_finding "$findings_file" <pattern_id> <path> <size_bytes> <severity> "<description>" "<action>"`
3. README の「What DiskSage Detects」テーブルに追記
4. PR 作成

将来（v0.2+）、パターンを `patterns/*.json` に外出しする計画。

---

## コミュニケーション

- リポジトリ: https://github.com/<your-org>/disksage（作成予定）
- Issues: バグ報告・機能要望
- Discussions: 設計議論、パターン提案
- 想定コミュニティチャネル: Discord（日英併記）

---

## ライセンスポリシー

- コード: **Apache License 2.0**
- パターンライブラリ: **CC-BY-SA 4.0**（コミュニティ知識の共有財産として）

---

_このプロジェクトは作者と Claude の共同作業で生まれました。記録としての会話ログは `docs/セッション_20260420.md`。_
