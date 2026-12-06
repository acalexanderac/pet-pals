## What and why

<!-- What does this change, and what problem does it solve? Link any issue: "Fixes #123". -->

## How I tested it

- [ ] `cargo test --workspace`
- [ ] `cargo build --release --bin petpal` (if `crates/` changed)
- [ ] `cd studio && bun test && bun run build` (if `studio/` changed)
- [ ] Verified live in `petpal.exe` / Studio (if UI or desktop behavior changed)

## Invariants check

- [ ] Desktop runner stays offline (zero HTTP/TLS/WebView crates) and under the 8 MB RAM budget
- [ ] No `APP.borrow_mut()` held across re-entrant Win32 calls (if `petpal-win` changed)
- [ ] Offline Web Studio stays 100% client-side with zero runtime npm dependencies (if `studio/` changed)

## Notes

<!-- Screenshots/recordings for visual changes, follow-ups, or areas you want reviewed closely. -->
