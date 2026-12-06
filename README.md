# Pet Pals

[![CI](https://github.com/acalexanderac/pet-pals/actions/workflows/ci.yml/badge.svg)](https://github.com/acalexanderac/pet-pals/actions/workflows/ci.yml)
[![GNU AGPL-3.0 License](https://img.shields.io/badge/license-AGPL--3.0-5ce8a6?labelColor=171717)](LICENSE)
[![CodeRabbit Pull Request Reviews](https://img.shields.io/coderabbit/prs/github/acalexanderac/pet-pals?utm_source=oss&utm_medium=github&utm_campaign=acalexanderac%2Fpet-pals&labelColor=171717&color=FF570A&link=https%3A%2F%2Fcoderabbit.ai&label=CodeRabbit+Reviews)](https://coderabbit.ai)

![Pet Pals — 2.3 MB Desktop Pets & 100% Offline Pixel Studio](studio/public/og-card.png)

Ultra-lightweight open-source desktop pets (`~2.3 MB` RAM, `~415 KB` single `.exe`) + a 100% offline [**Web Pet Studio**](https://acalexanderac.github.io/pet-pals/) to turn your real pet into a pixel-art companion.

No Electron. No WebView. No telemetry. No background network traffic.

> **Platforms:** Windows x64 is ready today ([Releases](https://github.com/acalexanderac/pet-pals/releases)). **macOS & Linux support** is aimed for next week *(before Dec 31, I promise)* — `petpal-core` is already 100% OS-independent Rust.

## Highlights

- **Tiny native Rust Win32 runner (`crates/petpal`)**: Pure `windows-sys` layered transparent overlay (`WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`), Per-Monitor V2 DPI, Windows 11 EcoQoS, and `SetCoalescableTimer` (~`2.3 MB` private memory, `0` wakeups when paused or locked).
- **Perches on your windows & taskbar**: Sits right on the active window's top border (avoiding titlebar buttons and rounded corners) and drops cleanly onto the taskbar when windows are maximized. Auto-hides during exclusive fullscreen games or presentation mode.
- **Interactive desktop toys**: Throw a **Tennis Ball**, **Yarn Ball**, **Dog Bone**, or **Fish Plush** — grab and fling it with mouse velocity while your pet sprints after it, bats it back across the bar, or carries it to your cursor (`♥`), then auto-chills cleanly.
- **100% offline Web Pet Studio (`studio/`)**: Upload a photo of your pet locally in the browser to extract its fur palette (OKLab k-means++ + eyedropper), customize Stardew-style 48×48 pixel-art rigs (3 species × 9 coat patterns × 5 accessories), preview on a dark/light window border, and export `.petpal` bundles or shareable **PNG Trading Cards** (`pPAL` chunk).
- **Open `.petpal` format**: Stored-only ZIP containing `manifest.json` + `atlas.png`, or embedded inside a PNG Trading Card — drag and drop either straight onto your pet to swap companions instantly.

## Starter Pets (`pets/`)

- `pets/mochi-fluffy.petpal` — shaggy black dog
- `pets/maple-pup.petpal` — warm brown pup
- `pets/cream-cat.petpal` — cream cat

## Controls

| Action | Control |
| --- | --- |
| Move / drop pet | Left-drag pet |
| Pet (trigger hearts) | Hover cursor back & forth over pet |
| Zoomies | Double-click pet (or double-click tray icon) |
| Quick-toss toy | Middle-click pet |
| Fling / bounce toy | Left-drag & fling toy, or click / double-click it |
| Swap pet | Drag & drop a `.petpal` or PNG Pet Card onto the pet |
| Menu (Toys, Actions, Perch, Size, Hide from Screen Share) | Right-click pet, toy, or system tray icon |

## Build from source

### Desktop runner (Windows, Rust MSVC)

```powershell
cargo test --workspace
cargo build --release --bin petpal
.\target\release\petpal.exe .\pets\mochi-fluffy.petpal
```

### Offline Web Studio (`studio/`)

Requires [Bun](https://bun.sh/) (or Node 20+ / pnpm). Zero runtime dependencies.

```powershell
cd studio
bun install
bun test
bun run dev      # http://127.0.0.1:5179
bun run build    # static bundle in studio/dist/
```

## Architecture

```text
crates/
  petpal-core/   # Pure, OS-independent engine: FSM, shelf solver, toy physics, DIB blitter, .petpal ZIP/PNG loader
  petpal-win/    # Thin Win32 layered-window shell: pet + toy HWNDs, WinEvent hooks, tray icon, drag & drop
  petpal/        # Tiny binary entrypoint (CLI .petpal arg + --dump-sheet)
studio/          # 100% client-side Vite + TypeScript + Canvas Pet Studio
pets/            # Ready-to-drop starter .petpal bundles
```

## Privacy & Security

- `petpal.exe` makes **zero network requests** and contains no HTTP/TLS crates.
- The Web Studio runs **100% locally** in your browser. Optional BYO AI trait extraction is disabled by default, requires explicit opt-in, and keeps API keys in session memory only.
- See [SECURITY.md](SECURITY.md) for threat model details and private vulnerability reporting.

## Contributing

Bug reports, new `.petpal` rigs/accessories, docs, and pull requests are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md).

## License

[GNU AGPL-3.0](LICENSE) — free to use, fork, and modify anywhere; any distributed or hosted modifications must stay open source under AGPL-3.0 too.
