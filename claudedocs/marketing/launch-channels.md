# Launch channels & blurbs — draft

> Draft only. Nothing here is posted. These are one-shot launch actions (no
> automation, no "post daily" cadence). Do them yourself when ready.
> Positioning one-liner to reuse everywhere:
>
>   **"CleanMyMac, but it never deletes without you — open source, BYOK, privacy-first."**

---

## Priority order (highest leverage first)

1. **Show HN** — see `show-hn.md`. The big one for an OSS, privacy-first dev tool.
2. **MCP angle** — it's timely. "DiskSage as a read-only MCP server."
3. **awesome-list PRs** — durable, keep sending traffic long after launch.
4. **Reddit** — a few targeted subs, not a blast.
5. **Product Hunt** — optional, lower priority for a dev tool; needs assets + a day of presence.

---

## awesome-list entries (open a PR to each; use the repo's CONTRIBUTING format)

**awesome-tauri** (Applications → Utilities):
```
- [DiskSage](https://github.com/foresthill/disksage-ai) - Privacy-first disk-space tool that suggests what to clean (never auto-deletes) with optional BYOK/local-AI judgment.
```

**awesome-mcp-servers** (Utilities / System):
```
- [DiskSage](https://github.com/foresthill/disksage-ai) - Read-only MCP server that reports what's using disk space (disk usage, reclaimable items, largest folders, snapshots). No delete tool, by design.
```

**awesome-selfhosted / awesome-mac** (macOS utilities):
```
- [DiskSage](https://github.com/foresthill/disksage-ai) - Open-source disk cleaner that proposes instead of deleting; moves to Trash, no telemetry, BYOK AI. `Apache-2.0`
```

> Check each list's exact entry rules (alphabetical order, license tag, demo/screenshot
> requirement) before opening the PR — they reject on format.

---

## Reddit blurbs (title + first line; post to ONE sub at a time, space them out)

**r/macapps**
> Title: DiskSage — an open-source disk cleaner that suggests instead of deleting
> I got tired of tools that either just show sizes or delete things for me, so I
> built one that classifies what's safe and lets me decide (to Trash, never rm).
> Optional AI judgment sends masked metadata only. Feedback welcome.

**r/rust**
> Title: DiskSage — disk-space tool with a Rust engine + Tauri UI (no Electron)
> Hand-rolled HTTP/MCP/JSON, no tokio; the engine is a lib the app calls in-process.
> Would love eyes on the masking + the MCP stdio server.

**r/ClaudeAI** (lead with the MCP angle)
> Title: I made my disk-cleanup tool a read-only MCP server — ask Claude "what's eating my disk?"
> It exposes diagnosis tools only (no delete), returns local metadata (sizes/paths,
> never file contents). BYOK or your logged-in Claude Code also works for judgments.

**r/opensource / r/commandline** — reuse the macapps blurb, emphasize Apache-2.0 + no telemetry.

> Reddit etiquette: read each sub's self-promo rules, don't cross-post the same day,
> reply to every comment, don't link-drop and leave.

---

## Product Hunt (if/when you do it)

- Tagline: "Find what's eating your disk — it suggests, you decide."
- Need: logo, 3–5 gallery images (scan, trend tooltip, AI preview, MCP), a 30–60s
  video. Launch 12:01am PT, be present all day.
- First-comment = the origin story (reuse from `show-hn.md`).

---

## Honest caveats to keep in mind (don't oversell)

- **Windows/Linux are unsigned** → SmartScreen/Gatekeeper warnings. Lead with macOS;
  be upfront about the others. (Code-signing Windows is a separate future task.)
- **Windows whole-drive scan** compiles in CI but isn't runtime-verified on real
  Windows hardware yet. Don't claim it works until it's tested.
- **Real auto-update round-trip** (old→new) is not yet verified end-to-end.
- No fake numbers. No "blazingly fast", no "100% safe". Let the design speak.

---

## Assets checklist before any launch

- [ ] README demo GIFs in `docs/media/` (see `readme-demo-section.md`)
- [ ] A clear 1-line description + topics set on the GitHub repo
- [ ] Release notes for v0.1.27 readable to a newcomer
- [ ] A short FAQ in the README (telemetry? safe? why not du? — see show-hn.md)
