# Security Policy

## Reporting a vulnerability

Please do **not** open a public GitHub issue for security vulnerabilities.

Instead, report security issues privately using GitHub's **Security → Advisories → Report a vulnerability** flow on this repository. Include what you found, steps to reproduce, and your OS / version.

## Supported versions

Only the latest release on `main` receives security fixes.

## Security & privacy model

Useful context when evaluating reports:

- **Desktop runner (`petpal.exe`):**
  - Makes **zero network requests** and links no HTTP/TLS libraries.
  - Parses user-supplied `.petpal` files (stored-only ZIP) and PNG Trading Cards (`pPAL` chunk) in `crates/petpal-core/src/format.rs` with strict archive size caps, filename validation, and PNG `IHDR` dimension guards before allocating pixel buffers.
  - Uses out-of-context `SetWinEventHook` (`WINEVENT_OUTOFCONTEXT`, zero DLL injection) and never reads keyboard input, clipboard contents, or screen pixels.
  - Supports `WDA_EXCLUDEFROMCAPTURE` ("Hide from Screen Share") for both pet and toy windows.
- **Web Pet Studio (`studio/`):**
  - Runs 100% client-side in the browser; pet photos stay on your device.
  - Optional BYO AI trait extraction is disabled by default, requires explicit user opt-in, talks directly to the user-chosen provider endpoint, and never persists API keys to `localStorage` or any Pet Pals server.

Examples of issues worth reporting: a malformed `.petpal` or PNG file causing an out-of-bounds panic, excessive memory allocation (decompression bomb / uncapped image dimensions), path traversal, or unexpected outbound network traffic.
