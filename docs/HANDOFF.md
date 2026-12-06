# Agent Handoff

Use this file to pass active context cleanly between AI coding sessions (Claude Code, Codex, Cursor, Antigravity, etc.). Overwrite the **Latest Handoff** section at the end of a session; keep it short and factual.

---

## Latest Handoff

- **Date:** 2026-12-06
- **Branch:** `main` & `prerelease` (pre-release tag `v0.1.0-alpha.1`)
- **What changed:**
  - `studio/public/og-card.png` + `studio/index.html` — 1200×630 Minimalist Neo-Brutalist OG / X social card with live pixel pets, full Open Graph + `twitter:card` meta tags, and inline pixel favicon.
  - `README.md`, `studio/src/main.ts`, `studio/src/style.css`, `docs/STATUS.md` — added hero banner, live Studio link, and platform roadmap note (Windows x64 ready today; macOS & Linux aimed for next week, before Dec 31).
- **Verification run:**
  - `cargo +stable-x86_64-pc-windows-msvc test --workspace` → **7/7 passed**
  - `cd studio; bunx tsc --noEmit; bun test; bun run build` → **3/3 passed** (`og-card.png` copied cleanly into `studio/dist/og-card.png`)
- **Recommended next steps:**
  1. Plan & record/build the short X launch video or banner clip.
  2. Start macOS (`crates/petpal-mac`) & Linux support next week (before Dec 31).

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
