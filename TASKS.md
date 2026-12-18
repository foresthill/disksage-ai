# TASKS — DiskSage TODO トラッカー

> 作業の区切りで見返すための軽量 TODO リスト。詳細な実装履歴・設計背景は `CLAUDE.md` を正とする。
> ここには「まだ終わっていないこと」と「次にやる候補」だけを置く。完了したら消すか、CLAUDE.md の「現在のステータス」に移す。
>
> 記号: ⬜ 未着手 / 🔶 進行中 / 🧪 実機確認待ち（コードは入ったが未検証）

最終更新: 2026-12-18（v0.1.44＝#206 削除ログ／v0.1.45＝#208 規約正典＋初回ウェルカム／v0.1.46＝#212 直接削除で即回収 リリース済／#215 片付けプラン main 済・未リリース）

---

## 🧪 実機確認待ち（毎リリースで残る“未検証”項目）

コードは入っていて部品レベル（署名・latest.json・endpoint 200・compile）は検証済みだが、
実機の実挙動が未確認のもの。基本は森岡さんの手元でしか確認できない。

- ✅ **旧→新の実自動更新往復**（トレイ「Check for Updates…」）— **2026-12-02 達成**
  - v0.1.33 → v0.1.36 の自動更新を森岡さんが実機で成功。以降のリリースも同経路。
- 🧪 **ネイティブメニューの言語（#175 日本語化 ＋ #181 即時切替・v0.1.38 同梱）の画面目視**
  - #175：画面上部が `DiskSage / 編集 / ウィンドウ`（日本語）になっているか。
  - #181：設定で言語を 日本語↔English と切り替えると、**再起動せずメニューも一緒に**切り替わるか。
  - desktop は PR CI 非対象＝ローカル cargo check まで検証済・実機 GUI 目視が最終確認。
- 🧪 **Windows 管理者起動でのフルドライブスキャン実ランタイム**（#128）
  - `$MFT` 読み取りは管理者権限が要る。ci.yml の engine-windows はコンパイル検証のみ。
  - 実際に C: 全体をスキャンして結果が出るかは Windows 実機（森岡さん）で要確認。
- 🧪 **AI フォルダ精査の desktop アプリ上での実 GUI 挙動**（#191/#192/#193・v0.1.41）
  - engine serve 単体では throwaway HOME ＋ ブラウザで検証済（ホームゲート・メモ往復・ai-preview マスク・実 Ollama 判定）。
  - Tauri 窓越し（`/pick` → フォルダ選択 → 精査 → 🧠 AI 判定）の実挙動は森岡さんの手元で未目視。
- 🧪 **フォルダのドリルダウン（#199・v0.1.42）の desktop GUI 目視**
  - engine serve ＋ throwaway HOME のブラウザで検証済（大きいフォルダ→降下→パンくず→ホームゲート `/etc` リセット）。
  - Tauri 窓越し（じっくりスキャンの「大きいフォルダ」クリック → `/explore` 降下 → 「🧭 掘り下げ」サイドバー）は未目視。
- 🧪 **Windows の Claude VM クイック検出（#198・v0.1.42）の実機確認**
  - `~/AppData/Roaming/Claude/vm_bundles` が**クイックスキャンで**検出に出るか（実機じっくりスキャンでは既に 7.6GB+1.6GB を確認済・クイックは未）。
- 🧪 **`app_support_data`（#202・v0.1.43）の実機クイック検出**
  - 森岡さん実機なら VoiceInk 19GB クラスがクイックスキャンで info 行に出るはず（engine スモークで VoiceInk 発火・Claude 除外を確認済・アプリ上での目視は未）。
- 🧪 **ドリルダウン分類ラベル（#203・v0.1.43）の desktop GUI 目視**
  - `/explore` の各行に 📦/✅/🔴/🧰/⚠️ チップが出るか（engine serve ＋ ブラウザで確認済・Tauri 窓越しは未目視）。
- 🧪 **削除ログ `/actions`（#206・v0.1.44）の desktop GUI 目視**
  - サイドバー「🧾 削除ログ」→ 削除を実行すると行が増えるか（engine serve ＋ throwaway HOME の実削除で検証済・Tauri 窓越しは未目視）。
- 🧪 **⚡今すぐ削除＝直接削除で即回収（#212・v0.1.46）の desktop GUI 目視**
  - 内訳（/breakdown）の 🗑ゴミ箱の横に ⚡今すぐ削除が出て、確認の上で即時に空きが戻るか／`/actions` に ⚠️直接削除で記録されるか（engine serve ＋ throwaway HOME で検証済・Tauri 窓越しは未目視）。
- 🧪 **初回起動ウェルカム＋規約（#208・v0.1.45）の desktop GUI 目視**
  - 初回起動で 👋 ウェルカムが出て「分かりました」で消えるか／🛡 安全（/safety）がユーザー向け規約として読めるか（engine serve で JA/EN 検証済・Tauri 窓越しは未目視）。

> **補足（v0.1.37）**：アプリのバージョンは、**サイドバー下部**と**設定→情報**で常時見えるようになった（#178）。
> macOS メニュー「DiskSage について」とトレイ「Check for Updates…」でも従来どおり確認可。
>
> **補足（v0.1.38）**：設定で言語を変えると、ネイティブメニューも**再起動なしで即切替**（#181）。

---

## ⬜ 次の任意タスク（機能バックログ）

CLAUDE.md の各所に散っている「次（任意）」をここに集約。優先度は未確定。

### ⭐ 実用機能（森岡さん要望・高優先）
- ✅ **再帰ドリルダウン（DaisyDisk 的・interactive ナビゲータ）** — **#199・v0.1.42 でリリース済**。`/explore`＝ホームゲートしたフォルダの直下をサイズ降順表示、サブフォルダ＝リンクで降下、パンくずでドリルアップ、各階層から AI 精査へ橋渡し。じっくりスキャンの「大きいフォルダ」行＋サイドバー「🧭 掘り下げ」が入口。読み取り専用・削除は出さない（回収は breakdown/triage）。背景計算＋ローディング。実機ライブスモーク済・**Tauri 窓越しの GUI 目視は未**（下記 実機確認待ち）。
  - ✅ **葉の分類ラベル**（2026-12-13・engine・`/explore`）— 各行に規約ベースのチップ：📦node_modules（再インストール可）/✅Cache・.cache（通常削除OK）/🔴メディア file（退避・戻せない）/🧰 `.app`（アプリ本体）/⚠️ claude vm_bundles（既知バグ#65577・触らない）。**推測しない**＝確実な規約（名前・拡張子）のときだけラベル、曖昧なら無印。読み取り専用のまま（削除導線なし）。`classify()`＋`chip_html()`・ユニット2件・実サーバ目視済。
  - ⬜ **残（任意の深掘り）**：大物への**自動降下提案**（最大ノードを辿る）／分類の `patterns severity＋recipe＋keep_guide` 連携（現状は名前・拡張子の規約ベース）。詳細 memory `drilldown-breakdown-vision`。
- ✅ **（軽量・すぐ）Application Support 大容量データ検出**（2026-12-13・engine・`app_support_data`）— `~/Library/Application Support/<app>` 単体が > 5GiB の肥大を **info・退避のみ**で検出（`scan.rs` の `check_app_support_data`／テスト可能な `app_support_findings(appsup, threshold)`）。ユーザーデータ想定ゆえ DELETABLE 非対象・action は「中身を開いて確認／メディアは外付けへ退避／削除しない」。**Claude（claude_vm）・iPhone バックアップ系ベンダー（MobileSync/iMobie/AnyTrans/3uTools/DearMob/iMazing）は除外**＝二重計上防止。実機スモーク＝**VoiceInk 19.2GB が発火・Claude 17GB は除外・Dia/Google/Arc/zoom(<5GiB) は無発火**（低ノイズ）。ユニット2件（閾値超＋除外＋小規模／ディレクトリ不在）＝engine 計106件 pass・clippy/fmt クリーン。森岡さん実機で VoiceInk 19GB がどのパターンにも当たらずクイックで見えなかった穴を塞いだ。

- ⬜ **【将来構想・森岡さん要望 2026-12-18】文脈つきエージェント片付けプランナー** — 今 Claude が会話でやる「スキャン結果を読む→このユーザーの状況で仕分け（stale/active・保全/回収・金融系/仕事データ判定）→具体的な片付け計画→**バッチ承認**→実行→報告→次の一手」を DiskSage 内のループに。`ai-folder-triage-vision`（フォルダ/file 単位）の**次レイヤー**＝スキャン全体を会話文脈ごと片付けまで運ぶ。設計の折り合い＝**AI は計画・確定は人**／満杯時はゴミ箱が無力なので**再生成可カテゴリ（caches/node_modules/DELETABLE）に限り「直接削除で即回収」オプション**（「復元不可だが再インストール/再生成で戻る」と明示・ユーザー承認つき。never auto-delete は "自動で" の禁止＝明示承認の直接削除は可、という整理）／メタデータのみ・`/ai-preview` 必須／中間設計は作らず on-demand プル型。**方向性の段階・未着手**（森岡さん「いったんこれでよい」）。小スライスで（triage の #191→#192→#193 のように）。memory `agentic-cleanup-planner-vision` 参照。
  - **核心（2026-12-18 森岡さん明確化）**＝価値は助言でなく**「承認つきでエージェントが削除まで実行」**。機構＝①ボタンで削除／②承認を得たら削除。安全の鍵＝**削除ログ（アクション監査）**で「何を・いつ・サイズ・方法（ゴミ箱/直接）・再生成可否」を追記型で残す（最悪あとから追える＝ never auto-delete の不安を "承認つき実行＋全ログ" で埋める）。
  - ✅ **第一スライス＝削除ログ（アクション監査）**（2026-12-18・engine）— **`action_log.rs`**＝`$DISKSAGE_HOME/action-log.tsv` に追記型（日時／方法／結果／サイズ／パス／詳細。パスと詳細は percent-encode でタブ・改行安全／整形・パースは純関数でユニットテスト）。**単一チョークポイント `trash::to_trash_logged`**（削除前にサイズ計測→`to_trash`→`record`）に findings/breakdown/triage の3経路を集約＝漏れなし。`/actions` ページ＋サイドバー「🧾 削除ログ」（i18n JA/EN・新しい順・🗑ゴミ箱=復元可/⚠️直接=不可のバッジ・空状態・ローカル限定の注記）。ログ失敗は削除をブロックしない（best-effort）。engine 111件 pass（+3）・clippy/fmt クリーン。**実 e2e**＝throwaway HOME で `/breakdown` 実削除→node_modules が実際にゴミ箱へ→ログに `trash ok` 行追記→`/actions` 表示、を確認（JA/EN・空状態・新しい順も目視）。**手動削除にも効く独立スライス**＝エージェント実行（上記プランナー）の土台。
  - ✅ **第二スライス＝直接削除で即回収（method="direct"・承認つき）**（2026-12-18・engine・#212）— breakdown ドリルダウン（node_modules / Library Caches / ~/.cache ＝ charter §2 の例示する純・再生成可能クラス）に opt-in の **⚡ 今すぐ削除**ボタンを追加（Trash が既定・direct は amber＋強い confirm＋「復元不可だが再生成/再インストール可」注記）。`trash::delete_now_logged`＝`remove_dir_all`/`remove_file`・**symlink 拒否**・`method="direct"` でログ（サイズ先測）。既存 `breakdown::is_deletable` の構造スコープ check が**両モードの安全ゲート**＝直接削除でも範囲外パスに当たれない。`/actions`（#206）が ⚠️直接削除バッジを描画＝全アカウンタビリティ。i18n JA/EN・engine のみ。engine 116件 pass（+3：実dir削除・symlink拒否・parse_mode 既定Trash）・clippy/fmt クリーン。**実 e2e**＝throwaway HOME で直接削除→node_modules がディスクから即消失→`direct ok` ログ→`/actions` 表示、crafted 範囲外パスは無視、を確認。**スコープ外（追補候補）**＝findings 白リスト（iphone_backup=バックアップ永久消失・coresimulator_devices=状態消失を含むため per-id の "真に再生成可" 分類が要る）／folder triage。
  - ✅ **第三スライス＝片付けプラン（計画→バッチ承認→実行→報告の第一片）**（2026-12-18・engine・#215）— AI 判定（🧠）が走った後、Scan 画面に **🧹 片付けプラン**を全幅表示。findings を推奨でグループ化し、**safe_to_delete かつ one-click-deletable** を**未チェックのチェックリスト**で提示→1回の確認→**既存 `/delete` ゲート**（現 findings の削除可能パスのみ・全削除をログ）へ POST。**charter §1 厳守＝"全部クリーン"ボタンではない**（初期選択なし・自動削除なし・削除は必ずチェックボックス＋クリック＋confirm）。safe の**集計もの**（node_modules/caches）は delete でなく**内訳（/breakdown）へのリンク**、archive_then_delete / review_first / keep は文脈表示のみ（実行しない）。報告＝削除ログ（/actions）。i18n JA/EN・engine のみ。森岡さん選択「実行まで（レビュー付きバッチ・未チェック既定）」。engine 120件 pass（+4：判定なし空／deletable-safe→未チェック checkbox／集計-safe→内訳リンク／keep・review→削除導線なし）・clippy/fmt クリーン。**実 e2e**（実HOME・ローカル Ollama・読み取り専用）＝プランが実シェルに描画・推奨でグループ化・各行に 🧠理由＋サイズ・DELETABLE 無しの HOME ではバッチフォーム非表示（正しい）。バッチフォームの形は unit test、実行は既存 /delete e2e（#206）で担保。**バッチ直接削除（グループ一括の即時回収）は未搭載＝追補候補**（per-item 直接は #212 済）。**次**：バッチ直接削除オプション／findings 白リストの per-id 再生成可分類／triage への展開／計画の「次の一手」提案。

- ✅ **規約（charter）を正典化＋初回表示**（2026-12-18・engine＋docs）— `docs/PRINCIPLES.md`（5原則＋アカウンタビリティ＝削除ログ・never auto-delete は "自動で" の禁止＝承認つき削除は可、を明文化・contributor 向け節あり）。アプリ内のユーザー向け版は既存 `/safety`（🛡 安全）。**初回起動ウェルカム** `welcome.rs`＝Scan 画面に一度だけ核心5約束＋`/safety` 導線、「分かりました」で config `welcomed=1`（`should_show` は純関数テスト）。POST `/welcome-dismiss`。README の Contributing から PRINCIPLES.md へ導線。engine 113件 pass・実 e2e（初回表示→dismiss→再訪で非表示・JA/EN）。森岡さん要望「規約をどこかに／アプリで見られるか／初回に出す」への対応。

### パターン / 検出
- ⬜ Windows 固有パスの拡充（quick スキャン）: `%LOCALAPPDATA%\Temp`、ブラウザキャッシュ、
  `%LOCALAPPDATA%\Microsoft\Windows\INetCache` 等。**公式パス確認後に** builtin.json へ追記。
- ⬜ yarn berry のグローバルキャッシュパターン。
- ⬜ Windows フルドライブスキャン Phase B/C（MFT 全ファイルに既存パターン適用 / USN journal で「最近増えたもの」）。

### AI / MCP
- ⬜ Ollama の OpenAI 互換経路（`/v1/chat/completions`）。現状は native `/api/chat` のみ。
- ⬜ MCP: `structuredContent` + `outputSchema` 対応、デスクトップアプリから MCP サーバを起動するメニュー。
- 🧪 MCP: 実クライアント（Claude Desktop / Code）への登録→ツール呼び出しの往復（stdio プロトコルは実測済、client 登録は未検証）。

### ナレッジレイヤー（knowledge・Dify 的な「knowledge 付属」構想）
- ✅ **L1「なぜ残すべきか」ガイド（描画）** — info/消すな系 finding に `📘 なぜ残すべきか`（why_keep/risk/source）を表示。
  `recipe`（削除ガイド）の don't-touch 版。claude_vm(#65577)・photos_library に同梱。**#184・v0.1.39 でリリース済**。
- ✅ **Phase 2：keep_guide を AI プロンプトへ同梱** — recipe の #152 と同型。判定/チャットに
  provenance 付きで渡し、`/ai-preview`・CLI プレビューにも表示（「UIで見える＝送る」不変条件を維持）。
  **#187・v0.1.40 でリリース済**。
- ✅ **【最優先・アプリの心臓部】AI フォルダ精査（pull 型）** — **3スライス着地・#191/#192/#193・v0.1.41 でリリース済**。
  任意の大きいフォルダ（ホーム配下）を `/pick` で選ぶ → 直下のファイル一覧（**名前・サイズ・種別・更新日のみ。
  ファイル内容もファイル名も送らない**＝合成 finding の leaf を `<dirN>` にマスク）を AI に渡す → **行ごとの提案**：
  `keep`（録音・写真・制作物＝再取得不可→保全/外付け退避）/ `duplicate`（重複候補）/ `re-downloadable`（再取得可）/
  `review`（要確認）。notes(L2) を文脈に pull。設計の鉄則堅持＝pull 型（自己改善ループ無し）・ゴミ箱経由/ユーザー承認/
  自動削除しない・メタデータのみ・「提案は AI・確定は人」。memory `ai-folder-triage-vision` 参照。
  **次（将来構想）**：L1.5 role/persona ナレッジ（engineer/designer/writer/general で既定ヒントを変える）。
- ⬜ **Dify 的な「knowledge 付属」** — パターン/finding に知識ベース（集合知 L1 + 個人 L2 + 出典）を
  アタッチし、AI 判定の文脈として RAG 的に渡す構想。既存の recipe / keep_guide / notes / keep が土台。
  上の「AI フォルダ精査」はこの構想の具体像の第一号。
  中間設計（自動生成＋人手レビュー）は避け、pull 型・キュレーション PR 型で段階実装する。
  背景は memory `knowledge-layers-vision` / `claude-vm-storage`。

### 配布 / エコシステム
- ⬜ Homebrew tap 対応。
- ⬜ Windows コード署名（SmartScreen 対策・Apple とは別トラック）。
- ⬜ 外付けドライブへの退避ウィザード（メディア退避の実行支援）。

### 診断機能
- ⬜ `snapshots` 診断機能（APFS/TM スナップショットの一覧・容量・安全な制御案内）。
  背景は memory `snapshot-consulting` 参照。

---

## ⬜ 中長期（Phase 3+）

- ⬜ Tauri ネイティブ UI（案B / v0.4）— 現状は engine の serve UI をネイティブ窓で表示（案A）。
- ⬜ Linux trash の前提整理（gio / trash-cli）と実機ランタイム確認。
- ⬜ Sudden Growth Detector（急増検知）。
- ⬜ パターンライブラリのコミュニティ化（L1 recipe の PR 受け入れ態勢）。
- ⬜ Pro 版（マネージド API・複数端末・分析ダッシュボード）。

---

## リリース手順メモ（毎回この順）

1. feature ブランチで bump（`tauri.conf.json` / `Cargo.toml` / `Cargo.lock`）→ PR → マージ
2. タグ push → desktop.yml が3OSビルド（署名・公証済み）→ draft Release に14成果物＋`latest.json`
3. publish は **ユーザー操作が基本**（`gh release edit vX.Y.Z --draft=false --latest`）
4. 公開確認（isDraft=false / API latest=該当タグ / updater endpoint HTTP 200）
5. **CLAUDE.md に GA 追記 + この TASKS.md 更新**（feature PR で。main 直 push 禁止）

詳細は `CLAUDE.md` の「リリース手順（標準ステップ）」を正とする。
