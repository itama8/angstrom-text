# Governing Rules & Working Agreements

Working summary of the **Fireworks Ultra-fast Buildathon** rules that govern this repository, plus our engineering guardrails and living compliance checklist. Official event pages are authoritative; re-check them before final submission.

Sources:
- <https://ultra-fast-buildathon.fireworks.ai/rules>
- <https://ultra-fast-buildathon.fireworks.ai/what-to-submit>
- <https://ultra-fast-buildathon.fireworks.ai/>
- <https://ultra-fast-buildathon.fireworks.ai/slides/12-14-26-kickoff>
- <https://www.hackersquad.io/events/fireworks-ultra-fast-buildathon>

Last reviewed: 2026-12-17.

---

## Event facts

- **Build window:** Dec 14–20, 2026 (online).
- **Hard deadline:** Monday, Dec 21, 2026 at 07:59 UTC. Judging begins Dec 21 at 18:30 UTC.
- **Track:** **Indie** (chosen).
- **Coding agent & model option:** **Claude Code** and **Codex**, both connected to **Fireworks Nexus**, model option **Nexus Auto** (`auto`). We continue building on `auto` only.
- **Nexus connection check:** `nexus claude status` and `nexus codex status` must show `Connection: on`, `Provider: Fireworks`, `Model: auto`.
- **Submission portal:** HackerSquad. Saving a draft is **not** submitting — the entry must show as **Submitted**. Judges review the latest saved version.
- **Account consistency:** Use the exact same email for event registration, Fireworks Nexus, and HackerSquad. Every teammate registers individually.

---

## Non-negotiable rules

1. **New project + Nexus.** Start a new project during the build window and build it with Fireworks Nexus. Verified Nexus usage on the registered account is required for prize eligibility.
2. **Nexus usage proof.** Save redacted screenshots of the Fireworks Nexus **Analytics** and **Savings** dashboards from the registered account showing models used, usage/spend during the build window, and estimated savings, plus a short note linking that activity to this project. Keep credentials, private prompts, payment details, and unrelated data out of the proof and the public repo.
3. **Prior work & AI disclosure.** Only use code, models, libraries, frameworks, and datasets we have permission to use and share. Credit substantial prior work and third-party assets, state clearly what was built during the event, disclose material AI assistance, and be able to explain the implementation.
4. **Confidentiality & conduct.** No client/private files, credentials, private prompts, or unrelated data in the public repo or demo. Plagiarism, fabricated evidence, harassment, or interference with judging can disqualify the entry.
5. **Honest evidence.** Show real runs and keep evidence. Distinguish measured results from targets/estimates. Fabricated usage, results, or contributions may disqualify an entry.
6. **Licensing.** Keep the repository dual-licensed under `MIT OR Apache-2.0` with permissively licensed dependencies. Bundled fonts (Source Serif 4, Source Sans 3) are SIL OFL 1.1; their license texts live in `web/fonts/` and must ship alongside the font files.
7. **Demo video.** Recorded by the builder with a **human speaker** (any language; AI-generated voiceovers are strictly prohibited and make the entry ineligible). Four required sections, in order:
   1. **The problem** — who we built for and the task they struggle with.
   2. **Walkthrough** — what we built, how we designed it, and how Fireworks Nexus with our coding agent and model option contributed.
   3. **Working demo** — real input on screen and the result.
   4. **Favorite feature** — explicitly say *"My favorite feature about Fireworks Nexus is…"* and give a concrete example from this build.
8. **Documentation.** Setup steps, dependencies, and model settings must live in the public repo for reproducibility.

---

## Judging criteria — Indie track

| Criterion | Weight |
| --- | ---: |
| User value | 40% |
| Technical execution | 30% |
| Presentation and demo | 25% |
| Documentation | 5% |

Nexus usage is verified separately for prize eligibility. Token count, spend, and estimated savings earn no judging points.

---

## Project guardrails

- **Engine purity:** `crates/engine` performs zero filesystem, network, or browser calls. Every operation is a pure function of `(&Document, ...)`.
- **Words only in the document:** `.angst` v2 JSON never stores page breaks, marker numbers, or DOM/cursor coordinates; pages and markers are derived.
- **One operation surface:** `crates/wasm` and `crates/cli` call the exact same engine functions (including DOCX export).
- **Write from scratch:** The private `omakase-v3` JS prototype is a behavioral/spec reference only; never copy its source, its `private/` client assets, or private study files into this repo or the demo. All demo and template content must be fictionalized.
- **In scope (decided Dec 16–17):**
  - **DOCX export:** Formatting only (named styles, inline marks, tables, page geometry, keep/widow rules, embedded fonts, live page-number fields) so files keep editing cleanly in Word. No tracked changes, comments, or other fields.
  - **Dual-format `.angst` (decided Dec 17):** A saved `.angst` is a Word package with the native JSON stored inside (`angst/document.json`, uncompressed), so the default file opens in Word and reopens in Angstrom losslessly. Plain JSON `.angst` files still open; workspace storage stays plain JSON.
  - **Single-writer LAN workspace (`--workspace`):** Conditional saves by revision, foreground refresh, shared template library, and bounded internal revision history for one person moving between laptop and phone ([docs/storage.md](docs/storage.md)).
- **Out of scope (hard no):** AI chatbot / runtime LLM dependency, custom font shaping or PDF binary generation, DOCX import, live Excel formulas, CRDT / real-time coauthoring / auth / cloud database, Vim mode, Electron/Tauri desktop wrapper (the single `angstrom` binary opens the editor in the user's own browser).
- **Keep the repo green:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo fmt --check` must pass on every commit.
- **Keep docs honest and current:** Update `README.md`, `docs/`, and this checklist as work lands. Label performance/size numbers as targets until measured, then replace with dated measured runs.

---

## Compliance checklist (living)

### Completed
- [x] Public GitHub repo created during the build window (`github.com/itama8/angstrom-text`).
- [x] Nexus Auto connected via Claude Code and Codex (`nexus claude status`, `nexus codex status`, Dec 16–17).
- [x] Indie track chosen; coding agents (Claude Code, Codex) and Nexus Auto model option recorded in `README.md`.
- [x] Prior work, AI assistance, and third-party assets disclosed in `README.md`.
- [x] SIL OFL 1.1 font license texts included in `web/fonts/`.
- [x] DOCX export shares one pure engine operation across CLI and WASM; ZIP parts, markers, sections, and folios are derived at export time.
- [x] Single-writer LAN workspace (`--workspace`) and storage model documented in `docs/storage.md` without CRDT/auth/cloud scope creep.
- [x] Target performance and size numbers replaced with real dated measurements in `README.md` (Dec 17 at commit `2f5d348`; note: WASM gzipped ~217.2 KiB and initial web payload ~280.5 KiB are currently over their < 200 KiB / < 250 KiB targets — measured, not yet met).
- [x] Fresh-clone smoke test run on Dec 17 (`cargo test --workspace`, `cargo build --release`, `angstrom bench 1000`, `angstrom serve --workspace`): all passed.
- [x] No private/client files, credentials, or unrelated data in the repo.

### Remaining before submission (Dec 21, 2026 at 07:59 UTC)
- [ ] Confirm identical email across event registration, Fireworks Nexus, and HackerSquad.
- [ ] Save redacted Fireworks Nexus **Analytics** and **Savings** dashboard screenshots plus a short note linking that usage to `angstrom-text`.
- [ ] Record the demo video (human speaker, no AI voiceover, all four required sections including the *"My favorite feature about Fireworks Nexus is…"* line).
- [ ] Submit on HackerSquad with builder, track, coding agent, and Nexus model option metadata; verify status shows **Submitted** (not Draft) before `2026-12-21 07:59 UTC`.
