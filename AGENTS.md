# AGENTS.md

Project guide and hard invariants for coding agents working on **Pet Pals**.

## Repo map

- `crates/petpal-core/` — Pure, deterministic, OS-independent Rust engine (`fsm.rs`, `perch.rs`, `toy.rs`, `blit.rs`, `particles.rs`, `format.rs`, `dawg.rs`, `types.rs`). All simulation, clamping, physics, and format parsing belongs here with unit tests.
- `crates/petpal-win/` — Thin pure-`windows-sys` Win32 overlay shell (`lib.rs`). Owns the pet layered window (`PetPalsOverlayWindow_v1`), toy layered window (`PetPalsToyWindow_v1`), out-of-context `SetWinEventHook` hooks, tray icon, native popup menu, `WM_DROPFILES`, and `WM_COPYDATA` single-instance forwarding.
- `crates/petpal/` — Thin executable entrypoint (`main.rs`).
- `studio/` — 100% client-side Vite + TypeScript Web Pet Studio (`src/rigs.ts`, `src/rigs/stardewData.ts`, `src/cleaner.ts`, `src/photo.ts`, `src/color.ts`, `src/preview.ts`, `src/export.ts`, `src/ai.ts`, `src/main.ts`).
- `pets/` — Exported starter `.petpal` bundles (`mochi-fluffy.petpal`, `maple-pup.petpal`, `cream-cat.petpal`).

## Non-negotiable invariants

1. **Desktop RAM & dependency budget:** Keep `petpal.exe` strictly under `8 MB` private memory (currently `~2.3 MB` idle, `~415 KB` stripped binary). Do **not** add WebView, Chromium, winit/wgpu/egui, tokio, or any HTTP/TLS crates to `crates/`.
2. **Zero network access in `petpal.exe`:** The native runner is strictly offline.
3. **Win32 re-entrancy (`panic = "abort"`):** `APP` is a thread-local `RefCell`. Never hold `APP.borrow_mut()` across Win32 calls that re-enter `wnd_proc` or run modal loops (`SetCapture`, `ReleaseCapture`, `TrackPopupMenu`, `SetForegroundWindow`, `GetOpenFileNameW`). Always use `try_borrow_mut()` and execute those calls after dropping the borrow via `PostAction`.
4. **Screen & taskbar clamping:** Pets and toys must never leave the active monitor's visible work area or sink into the taskbar (`apply_sink = false` on `ShelfKind::Taskbar`). Always verify `win.frame.top <= mon.work.bottom`.
5. **Alt+Tab & fullscreen behavior:** Only hide on real exclusive fullscreen (`QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_PRESENTATION_MODE`, or non-maximized, non-resizable `(style & (WS_CAPTION | WS_THICKFRAME)) == 0` windows covering the full monitor including taskbar). Never hide on `QUNS_BUSY`. Re-assert `HWND_TOPMOST` on foreground transitions and visibility restore.
6. **Zero idle CPU pressure:** Only run 33ms timers while actively moving (zoomies, stroll, fall, active toy fetch). Drop back to lazy animation/idle wakeups once resting (auto-chill), and `None` (0 wakeups) when paused or session-locked.
7. **Studio privacy & zero runtime deps:** `studio/package.json` must stay free of runtime `dependencies`. Default photo palette extraction and rig baking must remain 100% client-side; BYO AI stays strictly opt-in behind explicit consent with session-only keys.
8. **Untrusted `.petpal` / PNG guards:** Preserve strict byte limits, stored-ZIP bounds checks, and PNG `IHDR` dimension caps in `crates/petpal-core/src/format.rs`.

## Verification commands

Run these before finishing any code change:

```powershell
# Rust core + Win32 tests and release build (Windows MSVC)
cargo test --workspace
cargo build --release --bin petpal

# Web Studio tests and production build
cd studio
bun test
bun run build
```
