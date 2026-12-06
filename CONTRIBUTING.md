# Contributing to Pet Pals

Thanks for helping out! Bug reports, pixel-art improvements, Studio polish, docs fixes, and pull requests are all welcome. Short, focused PRs are the easiest to review.

Using a coding agent? Read [AGENTS.md](AGENTS.md) first so it respects the RAM budget, Win32 re-entrancy rules, and offline privacy guarantees.

## Before you start

- **Bugs:** open a bug report using the issue template (Windows version, monitor count/DPI, and repro steps help a ton).
- **Larger features:** open an issue first to align on the design before writing a big PR.
- **Security issues:** never open a public issue; see [SECURITY.md](SECURITY.md).

## Local setup & tests

### Rust workspace (Windows MSVC)

```powershell
cargo test --workspace
cargo build --release --bin petpal
```

> Note: On Windows, use the `x86_64-pc-windows-msvc` toolchain (e.g. `cargo +stable-x86_64-pc-windows-msvc test --workspace`).

### Offline Web Studio (`studio/`)

```powershell
cd studio
bun install
bun test
bun run build
```

Run both test suites before opening a pull request.

## Where things live

- `crates/petpal-core/`: Pure, testable simulation engine — animation FSM (`fsm.rs`), monitor/window shelf solver (`perch.rs`), throwable toy physics & sprites (`toy.rs`), CPU nearest-neighbor DIB blitter (`blit.rs`), particles (`particles.rs`), and `.petpal` / PNG Trading Card parser (`format.rs`).
- `crates/petpal-win/`: Thin Win32 shell — layered windows for pet and toy, out-of-context WinEvent hooks, tray icon, native context menu, drag & drop, and single-instance forwarding.
- `crates/petpal/`: Thin CLI binary (`petpal.exe`).
- `studio/`: Static Vite + TypeScript Web Studio (palette extraction, Stardew-tier semantic rigs, sprite cleaner, `.petpal` & PNG Trading Card export).
- `pets/`: Starter `.petpal` bundles.

## Hard invariants (please don't break these)

1. **Keep `petpal.exe` ultra-light (`< 8 MB` RAM, zero bloat):** Never add WebView, GPU frameworks, async runtimes, or HTTP/TLS crates to `crates/petpal*`.
2. **Zero network access in the desktop runner:** `petpal.exe` must stay 100% offline.
3. **Keep core logic in `petpal-core`:** Put state machines, clamping, physics, and parsing in `petpal-core` with unit tests, and keep `petpal-win` a thin OS adapter.
4. **Win32 `RefCell` re-entrancy safety:** Never hold an `APP.borrow_mut()` across Win32 calls that synchronously re-enter `wnd_proc` (`SetCapture`, `ReleaseCapture`, `TrackPopupMenu`, `SetForegroundWindow`, `GetOpenFileNameW`). Use `try_borrow_mut()` and defer those calls via `PostAction`.
5. **100% offline Studio privacy:** Default Studio flows must never upload user photos or depend on external servers. Any optional BYO AI feature must stay strictly opt-in with session-only keys.
6. **Zero runtime npm dependencies in `studio/`:** Keep `studio/package.json` `dependencies` empty (dev tooling only).

## Code style & commits

- Rust: standard `cargo fmt`, zero compiler warnings.
- TypeScript: strict mode (`tsc --noEmit`), clean small modules.
- Add or update unit tests for any behavior change.
- Use clear, concise commit messages (e.g. `feat: ...`, `fix: ...`). If you use AI tools, keep commit messages clean without `Co-authored-by` lines crediting AI bots.
