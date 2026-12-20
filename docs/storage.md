# Documents, Templates, and Editing Across Devices

## Decision: one writer at a time, no silent overwrites

Angstrom’s LAN editor is built for **one person moving between a laptop and a phone** on the same Wi-Fi.

- The computer running `angstrom serve --workspace <dir>` holds the shared copy.
- Open the active document on your phone by scanning the QR link in the editor.
- An idle, clean tab polls for newer saves (every 5 seconds while visible, plus when returning to the foreground).
- Every save is **conditional**: it names the revision it started from. If another tab or device saved first, Angstrom refuses to overwrite it, keeps your local draft intact, and asks how to proceed (`Retry`, `Save a copy`, `Open saved version`, or `Save .angst`). It never silently picks a winner or tries to merge prose and typesetting rules.

### Why this model

During design we evaluated local checkouts of **Jot** (WebSockets + real-time editor), **tldraw** (`sync` / `sync-core`), **LocalSend** (LAN discovery and file transfer), and **copyparty** (file serving and WebDAV). Jot and tldraw solve simultaneous coauthoring; LocalSend and copyparty move or expose files without owning editor revision decisions. Keeping the existing Rust HTTP server, QR code, and JSON document model — and adding conditional saves plus a lightweight foreground poll — gives reliable single-writer handoff without a CRDT, WebSocket server, user accounts, or discovery stack.

**Explicit non-goals:** real-time coauthoring, remote internet access, and automatic offline merge. Other devices pair through the LAN link or QR code, which carries a per-run access key (stored as a cookie); the server also checks the Host and Origin headers and serves requests from a fixed worker pool. Run **one server process per shared workspace**.

---

## Three storage modes at a glance

`--workspace` and `--file` are mutually exclusive (`angstrom serve` rejects passing both).

| Mode | Command | Where files live | Shared across devices? | Notes |
| --- | --- | --- | --- | --- |
| **Browser-only** | `angstrom` *(or `angstrom serve`)* | Current browser’s `localStorage` for that address & port | No | Creates no files on disk. Use the **Download `.angst`** arrow to keep a portable copy and the **Open document** folder icon to load it again as a new document. |
| **Shared workspace** *(recommended)* | `angstrom serve --workspace ./writing` | `./writing/documents/<document-id>.angst` and `./writing/templates.json` *(relative to startup CWD)* | Yes (laptop + phone on same Wi-Fi) | Supports document links, foreground refresh, shared template library, conditional saves, and durable shared history. Use `--port N` for a stable URL. |
| **Single-file compatibility** | `angstrom serve --file report.angst` | The specified `.angst` file | Single file only | Detects stale file versions on save; avoid editing the same file from another process or older client while serving. Prefer `--workspace` for multi-device use. |

---

## Native format, copies, and internal history

- **`.angst` is the native document:** readable v2 JSON containing text, tables, inline marks, and a self-contained copy of its typesetting rules. The schema is documented in [docs/format.md](format.md).
- **Self-contained rendering:** Documents never depend on the template library to render. A library template can be edited in place independently; only built-in starter templates carry a factory original for compare/reset. Resetting a library template does not alter documents already using an earlier copy.
- **Private revision metadata (`_angstrom`):** Workspace `.angst` files are readable by the CLI and also carry internal `_angstrom` revision metadata. Clicking **Download `.angst`** in the editor exports a clean copy **without** that history. Back up the whole workspace directory to preserve history and `templates.json`.
- **Bounded reverse history:** Internal history begins with the first save made by this version of Angstrom and is separate from the current tab’s Undo stack (it records bounded reverse changes per save, not keystrokes):
  - **Shared workspace (server):** up to **50** reverse changes, capped at **512 KiB** per record (`crates/cli/src/workspace.rs`).
  - **Browser-only (`localStorage`):** up to **30** changes, capped at **~200 KB** (`web/app.js`), subject to browser storage quotas.
  - Large saves or storage limits can shorten the retained chain. Internal history is not a substitute for file backups.
- **Unapplied typesetting drafts:** Unfinished or invalid rule edits stay in the browser that created them until applied, so you can iterate on half-typed rules without breaking a shared library.

---

## Migrating an earlier browser draft

1. In the original browser, click **Download `.angst`** (arrow icon in the left rail).
2. Start Angstrom with a shared workspace: `angstrom serve --workspace ./writing`.
3. Click **Open document** (folder icon) and choose the downloaded `.angst` file.

Starting a workspace does not overwrite or delete existing browser-local drafts. On the first shared template edit, a brand-new workspace library is seeded from the browser; an existing `templates.json` is never overwritten automatically.

---

## Smoke check

1. **Unit & contract tests** (revision checks, workspace persistence, document invariants):
   ```bash
   cargo test --workspace
   ```
2. **Browser multi-device smoke check:** Start a **disposable**, LAN-bound workspace and pass its local URL to `scripts/check-storage.cjs`:
   ```bash
   angstrom serve --workspace /tmp/angstrom-smoke --port 3000 --no-open
   node scripts/check-storage.cjs http://127.0.0.1:3000/
   ```
   Requires `playwright-core` (on `NODE_PATH` if not installed locally) and Chromium (`CHROMIUM` overrides `/bin/chromium`). Exercises desktop and phone-sized Chromium contexts (not physical devices).
