# Coding guidelines

- Edition 2024, stable toolchain (`rust-toolchain.toml`). Formatting and lint are enforced by `cargo fmt` and `cargo clippy -D warnings`; do not hand-format. Lint levels live in `[workspace.lints]` in the root `Cargo.toml`.
- No `unwrap()`/`expect()` in non-test code: return `Result`, or `expect` only with a message that states why it cannot fail. One error type per crate (enum + `Display` + `From`); add `thiserror`/`anyhow` only after asking.
- `unsafe` only at an FFI/OS boundary, in a small wrapper with a `// SAFETY:` comment; the rest of the code stays safe. Wrap raw handles (HANDLE, HKEY, HDC) in a type that frees them in `Drop`.
- Validate all external input (config file, device and driver responses, registry values) at the boundary and turn it into typed values; no panics on bad input.
- Business logic in plain modules with no OS calls (pure, testable); OS access (Win32, WinRT, files) behind thin modules or traits.
- Thresholds, intervals and limits come from config, not constants.
- User-facing texts live in one resource module or file, never inline in logic.
- Dependencies: prefer `std` and crates already in `Cargo.lock`; ask before adding a crate. Keep the default features off unless needed (binary size).
- Windows GUI/tray apps: `#![windows_subsystem = "windows"]` in release builds; log to a file, not to the console.
- Names: English, descriptive, standard Rust casing. Comments explain why, not what.
- Before publishing, add `cargo-deny` (licenses, advisories) and `cargo-dist` (installer, releases); not part of the default checks.
