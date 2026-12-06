# Agent Handoff

Use this file to pass active context cleanly between AI coding sessions (Claude Code, Codex, Cursor, Antigravity, etc.). Overwrite the **Latest Handoff** section at the end of a session; keep it short and factual.

---

## Latest Handoff

- **Date:** 2026-12-05
- **Branch:** `feat/brutalist-studio-gallop-handoffs` (rebased onto `main` `bb35f14` after Dependabot PRs #1, #2, #3)
- **What changed in this PR:**
  - `studio/index.html`, `studio/src/style.css`, `studio/src/main.ts` — Minimalist Neo-Brutalist Studio redesign (cream `#FAF4EB` + hairline borders + mint `#5CE8A6` CTAs + live animated hero mascot tile + dark pine `#0B1A18` Studio band + "Star this repo" CTAs).
  - `crates/petpal-core/src/fsm.rs`, `studio/src/preview.ts`, `studio/src/rigs.ts`, `studio/src/main.ts` — Gallop running physics upgrade (`[0, -3, -1, 0]` integer bounce arc, stride velocity surge, momentum acceleration & double-dust turnaround skid, `[95, 115, 95, 105]` ms hang-time cadence, ease-out stroll trot).
  - `CLAUDE.md`, `AGENTS.md`, `.github/copilot-instructions.md`, `docs/STATUS.md`, `docs/HANDOFF.md` — Cross-agent handoff & status docs.
- **Verification run:**
  - `cargo +stable-x86_64-pc-windows-msvc test --workspace` → **7/7 passed** (with `png 0.18` & `windows-sys 0.61`)
  - `cargo +stable-x86_64-pc-windows-msvc build --release --bin petpal` → **passed** (`~415 KB`, live `petpal.exe` at `2.27 MB` private memory)
  - `cd studio; bunx tsc --noEmit; bun test; bun run build` → **3/3 passed** (`1,244,275` assertions), Vite 8 `dist/` built cleanly (`44.35 KB` gzipped JS in `77ms`)
- **Needs manual QA from maintainer:**
  - Visual review of the new Minimalist Brutalist Studio at `http://127.0.0.1:5179/`
  - Feel-check of the new gallop Zoomies & stroll motion in live `petpal.exe`
- **Recommended next steps:**
  1. Apply any visual or running-speed tweaks from maintainer feedback.
  2. Commit and push to `main` (triggers `ci.yml` + GitHub Pages deploy) and fast-forward `prerelease`.
  3. Optionally tag `v0.1.0-alpha.1` on `prerelease` to publish the first pre-release binary on GitHub.
  4. Decide next major track: `crates/petpal-mac` (macOS AppKit runner) vs. Studio BYO AI Mode B vs. Windows Phase 2 polish.

---

## Handoff Template (copy when handing off)

```markdown
## Latest Handoff

- **Date:** YYYY-MM-DD
- **Branch:** `<branch>` (HEAD `<sha>`)
- **What changed:**
  - `<path>` — short summary
- **Verification run:**
  - [ ] `cargo +stable-x86_64-pc-windows-msvc test --workspace`
  - [ ] `cargo +stable-x86_64-pc-windows-msvc build --release --bin petpal`
  - [ ] `cd studio && bunx tsc --noEmit && bun test && bun run build`
- **Open questions / manual QA needed:**
  - ...
- **Exact next step:**
  1. ...
```
