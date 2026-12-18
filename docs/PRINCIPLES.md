# DiskSage Principles (the charter)

These are the promises DiskSage makes to you. They are not marketing — they are
enforced in the code, and you can read every line (DiskSage is open source,
Apache-2.0). This file is the canonical statement; the app shows a plain-language,
localized version of the same rules in **🛡 Safety** (`/safety`), and surfaces a
short form on first launch.

If a feature can't be built without breaking one of these, the feature is wrong,
not the principle.

---

## 1. Never auto-delete

DiskSage only ever **proposes** what could be removed. Every deletion is your own
explicit action. Nothing is deleted automatically, on a schedule, or in the
background — ever. There is no "clean everything" button.

"Never auto-delete" forbids *automatic* deletion. It does **not** forbid an agent
or a button deleting on your behalf once you've approved it — that's you acting
through the tool. The line is: **the tool proposes, a human confirms.**

## 2. Trash, never `rm`

When you do remove something, it goes to the Trash (macOS Finder / Windows Recycle
Bin / Linux trash) and stays recoverable. There is no permanent `rm` path for your
files in the code.

The one exception is *explicit, per-batch, clearly-labelled* reclaim of
regenerable classes (caches, `node_modules`, and the one-click-deletable
whitelist) when direct removal is the only thing that frees space immediately —
and even then it is labelled "not recoverable from the Trash (but regenerated /
reinstallable)" and requires your approval. When this exists, it is opt-in, never
the default.

## 3. Privacy first

The optional AI judgment sends **metadata only** — masked paths and sizes. It
never sends file **contents**, and in folder triage it does not even send
**file names** (they're masked to `<dirN>`). You can see the exact payload before
anything leaves the machine (`/ai-preview`). Logs that contain real paths (the AI
audit log, the deletion log) are **local-only and never shared.**

## 4. Bring your own key (BYOK)

If you use a cloud model, you use your own API key, stored in the OS keychain —
never in plaintext, never in our config file. Local models (Ollama) and your
already-signed-in Claude Code work with no key at all. There is no DiskSage server
in the loop.

## 5. Transparent / accountable

Everything is open source and the detection logic is readable. Advice carries its
**provenance** (built-in vs community vs your own note vs AI). And whatever gets
removed is written to an **append-only deletion log** (`/actions`) — so, even in
the worst case, you can always see afterwards *what* was removed, *when*, *how
much*, and *how* (Trash = recoverable, direct = not).

Accountability is what lets an assistant safely delete *for* you under your
approval (principle 1): approved action + a complete log, never silent automation.

---

## How the principles show up in the product

| Principle | Where you can see / verify it |
|---|---|
| Never auto-delete | No "clean all" control; every delete is a checkbox + your click |
| Trash, never `rm` | 🛡 Safety page; items reappear in the system Trash |
| Privacy first | `/ai-preview` (exact payload); masking in the AI audit log |
| BYOK | Settings → AI key goes to the OS keychain, not the config file |
| Transparent / accountable | Open source; provenance tags; the `/actions` deletion log |

## For contributors

A change that would let DiskSage delete without an explicit human confirmation,
send file contents or names to any model, store a key in plaintext, hide the
reasoning behind a judgment, or remove something without logging it — is a
regression against this charter, regardless of how useful it is. Raise it as a
design question first.

Localized, user-facing wording lives in the app's `/safety` page
(`engine/src/safety.rs`), read from the real code (e.g. the deletable whitelist),
so it can't drift from what the code actually allows.
