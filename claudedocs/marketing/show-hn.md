# Show HN draft — DiskSage

> Draft only. Nothing here is posted. Review/edit before you submit it yourself.
> Best day/time for Show HN: a weekday morning US-Eastern. Be around to answer
> comments for the first few hours — that matters more than the title.

---

## Title options (pick one, ≤ 80 chars)

1. **Show HN: DiskSage – AI-assisted disk cleanup that never auto-deletes (OSS)**
2. Show HN: DiskSage – find what's eating your disk; it suggests, you decide (BYOK)
3. Show HN: An open-source, privacy-first disk cleaner (Rust/Tauri, MCP-ready)

Recommendation: **#1.** "never auto-deletes" + "OSS" are the two things the HN
crowd cares about and the two things that separate it from CleanMyMac.

## URL

https://github.com/foresthill/disksage-ai

---

## Body (the text box — keep it short; the story goes in the first comment)

DiskSage is an open-source disk-space tool for macOS (Linux/Windows builds too).
It finds the big, reclaimable stuff — caches, old device backups, build
artifacts, VM disks, pinned APFS snapshots — rates each by safety, and **suggests**
what to remove. It never deletes on its own: you pick, and it moves things to the
Trash (never `rm`).

Design constraints it sticks to:

- **Never auto-delete.** It only proposes; every deletion is your click, to the Trash.
- **Privacy-first.** The optional AI judgment sends *metadata only* (masked paths,
  sizes) — never file contents — and shows you the exact masked payload before
  anything leaves the machine. Bring your own key, or run a local model (Ollama),
  or use your logged-in Claude Code. No key? It still works without AI.
- **Transparent.** OSS (Apache-2.0), hand-rolled, no telemetry.

It can also run as a read-only MCP server, so you can ask an MCP client
("what's eating my disk?") and it answers from the same local metadata — with no
delete tool exposed, on purpose.

Engine is Rust; the app is Tauri (so the disk tool isn't itself a 300 MB Electron
app). Feedback on the detection heuristics and the AI-masking approach especially
welcome.

---

## First comment (post this yourself right after submitting — the origin story)

I built this after my Mac (460 GB SSD) hit near-zero free space for the Nth time.
Digging in, I found a 39 GB *orphaned* iPhone backup from a third-party tool —
no `Manifest.db`, so it couldn't even be restored, just 39 GB of dead weight.
Plus 22 GB of VM swap, 53 GB under /Library I never looked at, Ollama models,
a Docker.raw, Electron caches…

What bugged me: every existing tool either *showed me sizes and left me to it*,
or *decided for me and deleted things*. Nothing sat in the middle and said
"here's what this is, here's whether it's safe, you decide." That middle is the
whole point of DiskSage.

Honest status: macOS builds are signed + notarized; **Windows/Linux builds are
unsigned** right now (you'll see SmartScreen/Gatekeeper warnings there). The
Windows whole-drive (NTFS MFT) scan works in CI but I haven't runtime-verified it
on real Windows hardware yet — flagging that rather than pretending. Issues/PRs
on the detection patterns welcome; they live in a JSON file so adding one is easy.

---

## Answers to predictable HN questions (prep, don't pre-post)

- **"Why not just `du`/ncdu/DaisyDisk?"** Those show sizes. DiskSage classifies
  *what* each thing is and whether it's safe (e.g. a pinned `os.update` snapshot
  you must NOT delete by hand vs. a thinnable Time Machine local snapshot), and
  explains *why free space didn't come back after you deleted files*.
- **"AI for disk cleanup, really?"** It's optional and off by default. The AI only
  ever sees masked metadata, shown to you first. The heuristics work with no AI.
- **"Telemetry?"** None. The only network calls are: the AI call you trigger
  (to your chosen provider), and a GitHub release check for updates (opt-out).
- **"Is it safe?"** It never runs `rm`; it moves to Trash. No auto-delete path
  exists in the code, including over MCP (no delete tool is exposed there).
