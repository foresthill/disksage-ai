# README demo section — drop-in draft (English)

> Draft only. Paste near the top of the repo README (after the one-line tagline,
> before installation). Replace the GIF placeholders with real recordings.
> A strong GIF above the fold is the single biggest lever on GitHub stars.

---

<!-- ==== paste from here ==== -->

## Why DiskSage

Most disk tools do one of two things: **show you sizes and leave you to it**, or
**decide for you and delete**. DiskSage is the missing middle — it tells you
*what* each big thing is, *whether it's safe to remove*, and lets **you** decide.
It never deletes on its own, and when you do remove something it goes to the
Trash (never `rm`).

![DiskSage scan — findings with safety ratings](docs/media/scan.gif)
<!-- GIF 1: run a scan → findings list with safety badges (safe / low / medium / high / info) -->

- **Never auto-deletes.** Suggestions only. Every deletion is your click, to the Trash.
- **Privacy-first AI (optional).** Ask for an AI judgment and it sends *metadata
  only* — masked paths and sizes, never file contents — and shows you the exact
  masked payload first. BYOK, local **Ollama**, or your logged-in **Claude Code**.
  No key needed to use the rest of the app.
- **Explains the mysteries.** Deleted files but free space didn't come back?
  DiskSage finds the pinned APFS / Time Machine snapshot that's holding it.
- **Trend over time.** Watch free space rise and fall; hover any point for the
  exact figure and timestamp.
- **MCP-ready.** Run it as a read-only MCP server and ask your assistant
  "what's eating my disk?" — no delete tool exposed, by design.
- **Light.** Rust engine + Tauri app — the disk tool isn't itself a huge Electron app.

![DiskSage trend — hover for the exact free space](docs/media/trend-tooltip.gif)
<!-- GIF 2: hover points on the trend chart → tooltip with exact free space + timestamp -->

### What it detects

Caches (npm/pnpm/yarn, `~/Library/Caches`, `~/.cache`), old iPhone/device backups
(flags the corrupt, unrestorable ones), Xcode DerivedData & simulators, Docker.raw,
Ollama models, VM swap, Electron app caches, big media/Downloads folders, APFS &
Time Machine snapshots, and more. Patterns live in a JSON file — adding one is a PR.

### Privacy, in one paragraph

No telemetry. The only network calls are the AI request **you** trigger (to the
provider **you** chose) and an opt-out GitHub release check. The AI never receives
file contents — only masked metadata you can inspect before it's sent.

> **Platform note:** macOS builds are signed & notarized. Windows/Linux builds are
> currently **unsigned** (you may see SmartScreen/Gatekeeper warnings).

<!-- ==== to here ==== -->

---

## GIF capture notes (for you, not the README)

- Record at the app's own window size, light mode, 2–3 s loops, < 2 MB each.
- GIF 1 (scan): open → scan completes → scroll the findings showing the colored
  safety badges → hover one "📝 Add a note" / the AI panel.
- GIF 2 (trend): the `/trend` view, mouse moving across points so the tooltip
  bubble follows with exact `Free N GB` values. (This is the feature from #146.)
- Put files under `docs/media/` so the relative paths above resolve on GitHub.
- Tools: macOS screen record → `ffmpeg`/`gifski`, or Kap.
