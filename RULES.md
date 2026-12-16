# Governing Rules & Working Agreements

Working summary of the Fireworks Ultra-fast Buildathon rules that govern this
project, plus the engineering guardrails we have committed to. Official pages
are authoritative; re-check them before submission.

Sources:
- <https://ultra-fast-buildathon.fireworks.ai/rules>
- <https://ultra-fast-buildathon.fireworks.ai/what-to-submit>
- <https://ultra-fast-buildathon.fireworks.ai/>
- <https://ultra-fast-buildathon.fireworks.ai/slides/12-14-26-kickoff>
- <https://www.hackersquad.io/events/fireworks-ultra-fast-buildathon>

Last reviewed: 2026-12-16.

## Event facts

- **Build window:** Dec 14–20, 2026 (online).
- **Hard deadline:** Monday, Dec 21, 2026 at 07:59 UTC. Judging begins Dec 21
  at 18:30 UTC.
- **Track:** **Indie** (chosen).
- **Model option:** **Nexus Auto** (`auto`), used via Claude Code. We continue
  building on `auto` only.
- **Nexus connection:** `nexus claude status` must show Connection on,
  Provider Fireworks, Model auto.
- **Submission portal:** HackerSquad. Saving a draft is not submitting — the
  project must show as submitted. Judges review the latest saved version.
- **Builder account:** the same email must be used for event registration,
  Fireworks Nexus, and the HackerSquad submission. Every teammate registers
  individually.

## Non-negotiable rules

1. **New project + Nexus.** Start a new project during the build window and
   build it with Fireworks Nexus. Nexus is required for both tracks and
   verified Nexus use is required for prize eligibility.
2. **Nexus proof.** Save redacted screenshots of the Analytics and Savings
   dashboards from the registered account showing models used, usage/spend
   during the build window, and estimated savings, plus a short note tying
   that activity to this project. Keep credentials, private prompts, payment
   details, and unrelated data out of the proof and the public repo.
3. **Prior work & AI disclosure.** Only use code, models, libraries,
   frameworks, and datasets we have permission to use and share. Identify and
   credit substantial prior work and third-party contributions, and state
   which parts were built during the event. AI coding assistants are allowed,
   but material AI assistance must be disclosed and we must be able to explain
   the implementation.
4. **Confidentiality & conduct.** No client/private files, credentials,
   private prompts, or unrelated data in the public repo or demo. Plagiarism,
   fabricated evidence, harassment, or interference with judging can
   disqualify the entry.
5. **Honest evidence.** Show real runs and save evidence. Distinguish measured
   results from estimates/targets. Fabricated usage, results, or contributions
   may disqualify an entry.
6. **Licensing.** Keep the repo under MIT OR Apache-2.0. Dependencies must be
   permissively licensed. Bundled fonts (Source Serif 4, Source Sans 3) are
   SIL OFL; their license texts live in `web/fonts/` and must ship alongside
   the font files.
7. **Demo video.** Recorded by the builder with a human speaker (any
   language; AI-generated voiceovers are prohibited and make the entry
   ineligible). Four sections, in order:
   1. The problem — who we built for and the task they struggle with.
   2. Walkthrough — what we built, how we designed it, and how Fireworks
      Nexus with our coding agent and model option contributed.
   3. Working demo — real input on screen and the result.
   4. Favorite feature — say "My favorite feature about Fireworks Nexus
      is…" and give an example from this build.
8. **Documentation.** Setup steps, dependencies, and model settings must be
   in the public repo for reproducibility.

## Judging criteria — Indie track

| Criterion | Weight |
| --- | ---: |
| User value | 40% |
| Technical execution | 30% |
| Presentation and demo | 25% |
| Documentation | 5% |

Nexus use is verified separately as a prize-eligibility requirement. Token
count, spend, and estimated savings earn no judging points.

## Project guardrails (from the plan)

- **Engine purity:** `crates/engine` performs zero filesystem, network, or
  browser calls. Operations are pure functions of `(&Document, ...)`.
- **Words only in the document:** `.omakase` v2 JSON never stores page breaks,
  marker numbers, or DOM/cursor coordinates; pages and markers are derived.
- **One operation surface:** `crates/wasm` and `crates/cli` call the exact
  same engine functions.
- **Write from scratch:** the private `omakase-v3` JS prototype is a
  behavioral/spec reference only; never copy its source, its `private/`
  client assets, or private study files into this repo or the demo. All demo
  and template content must be fictionalized.
- **Out of scope (hard no):** AI chatbot / runtime LLM dependency, custom font
  shaping or PDF binary generation, DOCX import, live Excel formulas,
  CRDT/auth/cloud database, Vim mode, Electron/Tauri desktop wrapper (the
  single `angstrom` binary opens the editor in the user's own browser).
- **DOCX export is in scope** (decided Dec 16): formatting only (named styles,
  marks, tables, page geometry, keep/widow rules, embedded fonts) so the file
  keeps editing cleanly in Word. No tracked changes, comments, or fields other
  than those needed for live page numbers.
- **Vertical slice first:** keep the end-to-end demo path working early
  (template parser → pages/flow → markers → WASM → minimal web editor →
  `angstrom serve` → one template → bench) before polishing assist/clipboard.
- **Keep the repo green:** `cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo fmt --check` must pass on every commit.
- **Keep docs current:** update `README.md` and this checklist as work lands.
  Label performance/size numbers as targets until measured, then replace them
  with measured results.

## Compliance checklist (living)

- [x] Public GitHub repo created during the build window
      (`github.com/itama8/angstrom-text`).
- [x] Nexus Auto connected via Claude Code (`nexus claude status`, Dec 16).
- [x] Indie track chosen; model option Nexus Auto recorded in README.
- [x] Prior work, AI assistance, and third-party assets disclosed in README.
- [x] OFL font license texts included in `web/fonts/`.
- [x] DOCX export shares one pure engine operation across CLI and WASM;
      ZIP parts, markers, sections, and folios are derived at export time.
- [x] No private/client files, credentials, or unrelated data in the repo.
- [ ] Confirm registration email == Nexus account == HackerSquad submission.
- [ ] Save redacted Nexus Analytics + Savings dashboard screenshots and
      linking note before judging.
- [ ] Complete README documentation (setup, dependencies, model settings, CLI
      usage, limitations) as features land.
- [ ] Replace target performance/size numbers with measured results.
- [ ] Demo video recorded (human speaker, no AI voice, four required sections
      including the favorite-feature line).
- [ ] Fresh-clone smoke test from the public repo README.
- [ ] Submit on HackerSquad with builder, track, coding agent, and Nexus model
      option metadata; confirm the project shows as submitted.
- [ ] Submit before Dec 21, 2026 at 07:59 UTC.
