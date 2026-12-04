# TASKS — DiskSage TODO トラッカー

> 作業の区切りで見返すための軽量 TODO リスト。詳細な実装履歴・設計背景は `CLAUDE.md` を正とする。
> ここには「まだ終わっていないこと」と「次にやる候補」だけを置く。完了したら消すか、CLAUDE.md の「現在のステータス」に移す。
>
> 記号: ⬜ 未着手 / 🔶 進行中 / 🧪 実機確認待ち（コードは入ったが未検証）

最終更新: 2026-12-04（v0.1.39 リリース時）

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

> **補足（v0.1.37）**：アプリのバージョンは、**サイドバー下部**と**設定→情報**で常時見えるようになった（#178）。
> macOS メニュー「DiskSage について」とトレイ「Check for Updates…」でも従来どおり確認可。
>
> **補足（v0.1.38）**：設定で言語を変えると、ネイティブメニューも**再起動なしで即切替**（#181）。

---

## ⬜ 次の任意タスク（機能バックログ）

CLAUDE.md の各所に散っている「次（任意）」をここに集約。優先度は未確定。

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
- ⭐ **【最優先・アプリの心臓部】AI フォルダ精査（pull 型）** — 任意の大きいフォルダ（例: `~/Downloads`）を
  ユーザーが選ぶ → その直下のファイル一覧（**名前・サイズ・種別・更新日のみ。ファイル内容は送らない**）を
  AI に渡す → **行ごとの提案**を返す：`keep`（録音・写真・制作物＝再取得不可→保全/外付け退避）/
  `duplicate`（同名 zip とフォルダ等＝重複候補）/ `re-downloadable`（Drive 書き出し・インストーラ＝再取得可）/
  `review`（要確認）。keep_guide / recipe / notes / keep の knowledge を文脈に載せれば、まさに Dify 的な
  「knowledge 付属の判断」になる。**なぜ心臓部か**：いま人間（Opus）が手でやっている「中身を読み解いて
  保全 vs 回収を見分ける」知性的な精査こそ、既存の「フォルダ×閾値」パターンでは届かない価値。
  **設計の鉄則**：①pull 型に振り切る（選んだ時だけ AI が読む・結果を保存して自己改善ループを作らない＝
  中間設計の破綻を回避）②削除は従来どおりゴミ箱経由・ユーザー承認・自動削除しない ③プライバシー＝
  メタデータのみ（内容は不送信）・`/ai-preview` 相当の送信前確認を必ず通す ④「消す」より「外付けへ退避」を
  第一提案に（特にメディア・録音・書類）。背景＝2026-12-04 の実機セッション（空き 318MB → 復旧の棚卸しで、
  `~/Downloads` 5.2GB がほぼ全部データ＝録音/写真/Drive書き出しで、安全枠は重複 zip＋再DL可の ~0.5GB のみ、
  という判断を人手で行った実例）。memory `ai-folder-triage-vision` 参照。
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
