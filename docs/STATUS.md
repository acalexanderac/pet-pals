# Status

**Updated 2026-12-05.** Current state of **Pet Pals**, measured budgets, and what comes next. Keep this file current when shipping features or changing budgets (see [AGENTS.md](../AGENTS.md)).

## Measured baseline

- **Desktop binary (`petpal.exe`):** `415.5 KB` stripped release `.exe` (Windows x86_64 MSVC)
- **Desktop RAM:** `~2.27 MB` private memory idle (hard budget: `< 8 MB`)
- **Web Studio (`studio/dist/`):** `45.1 KB` gzipped JS + `3.0 KB` gzipped CSS, `0` runtime npm dependencies
- **Tests:** `7/7` Rust workspace unit tests, `3/3` Studio baker tests (`1,244,275` assertions)
- **Live site:** [acalexanderac.github.io/pet-pals](https://acalexanderac.github.io/pet-pals/) (auto-deployed from `main` via `.github/workflows/pages.yml`)
- **Branches:** `main` (protected via maintainer ruleset `#28841336` + `CODEOWNERS`) and `prerelease`

## Shipped

- **Native Win32 desktop runner (`crates/petpal-core`, `crates/petpal-win`, `crates/petpal`):**
  - Per-Monitor V2 DPI, EcoQoS, `SetCoalescableTimer`, out-of-context `SetWinEventHook`
  - Active-window top-border perching with taskbar fallback, monitor-edge clamping, and Alt+Tab topmost & fullscreen handling
  - 5 actions (`sit`, `idle`, `sleep`, `play`, `zoomin`) + autonomous strolls + springy gallop arc & turnaround skid physics + zero-alloc pixel particles
  - Single-toy desktop system (`Tennis Ball`, `Yarn Ball`, `Dog Bone`, `Fish Plush`) on a tiny second layered window (`PetPalsToyWindow_v1`): drag & fling velocity physics, chase/bat/carry-fetch loop, middle-click quick-toss, and auto-chill
  - Drag & drop `.petpal` / PNG Trading Cards (`pPAL` chunk), single-instance `WM_COPYDATA` forwarding, `WDA_EXCLUDEFROMCAPTURE` ("Hide from Screen Share")
- **100% offline Web Pet Studio (`studio/`):**
  - Minimalist Neo-Brutalist landing + live Studio UI with interactive animated hero mascot tile and GitHub Star / Release CTAs
  - Client-side photo → palette extractor (reticle crop, fur-gamut prior, OKLab k-means++, 5×5 median eyedropper, right-click background exclusion)
  - 3 Stardew-tier 16-bit 48×48 semantic-indexed base rigs (`fluffy_dog`, `sleek_dog`, `cat`) × 9 patterns × 5 accessories + OKLCH dark-theme-proof shading
  - `.petpal` stored-ZIP export, PNG Trading Card export (`pPAL`), zero-backend URL `#p=` share links, custom sheet import, and optional consent-gated BYO AI Mode A
- **OSS & Security infrastructure:**
  - MIT License, `CONTRIBUTING.md`, `SECURITY.md`, `AGENTS.md`, `CLAUDE.md`, `.coderabbit.yaml`, `CODEOWNERS`, issue/PR templates, Dependabot (`cargo`, `bun`, `github-actions`)
  - GitHub Actions: `ci.yml`, `audit.yml` (`cargo-audit`, `bun audit`, offline/privacy grep guard), `pages.yml`, `release.yml` (prerelease & stable release channel)
  - GitHub Private Vulnerability Reporting, Dependabot Security Updates, Secret Scanning, and Push Protection enabled

## Next / Roadmap

1. **Commit & push latest local changes** (Minimalist Brutalist Studio redesign + gallop running physics + AI handoff docs) to `main` (which auto-updates GitHub Pages) and `prerelease`.
2. **Cut first pre-release (`v0.1.0-alpha.1`)** from `prerelease` to publish the first downloadable `pet-pals-v0.1.0-alpha.1-windows-x86_64.zip` + `SHA256SUMS.txt`.
3. **macOS support (`crates/petpal-mac`):** Thin AppKit (`objc2-app-kit`) shell reusing 100% of `petpal-core`, zero-permission Dock/Notch default perching + opt-in Accessibility active-window perching, `macos-latest` CI build & `.app` release packaging.
4. **Desktop polish (Phase 2):** `%LOCALAPPDATA%\PetPals\pets\` library + hot-reload (`FindFirstChangeNotificationW`), per-user HKCU `.petpal` file association, optional Studio live folder sync (`showDirectoryPicker()`).
5. **Studio cleanup & BYO AI Mode B:** Wire `studio/src/cleaner.ts` into the opt-in BYO AI tab for bespoke sprite-sheet cleaning, and remove legacy unused ASCII rig files (`studio/src/rigs/{canvas,cat,dog}.ts`).

## Known quirks & environment notes

- **Windows Rust toolchain:** Always build with `cargo +stable-x86_64-pc-windows-msvc` if default GNU toolchain uses LLVM-MinGW lacking `-lgcc_eh`.
- **Windows shell:** Default Windows PowerShell 5.1 does not support `&&`; use `; if ($LASTEXITCODE -eq 0) { ... }`. Use `bun` instead of `npm` if PowerShell blocks `npm.ps1`.
- **Git signing:** Non-interactive agent shells should check whether `commit.gpgsign` hangs pinentry; use `git commit --no-gpg-sign` only when requested by the local maintainer environment.
