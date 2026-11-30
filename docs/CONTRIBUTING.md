# Contributing to theme68

Thank you for contributing to **theme68**.

## Development Setup

1. Install stable Rust (`rustup toolchain install stable`) and Node.js 22+.
2. Build the dashboard frontend before building `theme68-ui.exe`:
   ```powershell
   cd apps/dashboard
   npm install
   npm run build
   ```
3. Verify formatting, lints, and tests before opening a pull request:
   ```powershell
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cd apps/dashboard
   npm run typecheck
   npm run test
   npm run test:e2e
   ```

## Coding Standards

- **Zero Bloat**: Never add background polling loops, heavy runtime frameworks, or eager GPU allocations during tray-only idle.
- **Safety & Isolation**: Isolate all `unsafe` Win32/COM calls inside `crates/windows-integration`, `crates/renderer`, `crates/tray`, `crates/ipc`, or `crates/security` behind RAII wrappers.
- **No Unapproved OS Hacks**: Never inject DLLs, patch OS binaries, or require UAC elevation for normal customization.
- **Journal All OS Mutations**: Any new system setting modified by a module must record its pre-theme68 baseline in `WindowsChangeJournal`.
- **Honest Telemetry**: Never fabricate metrics or OS capability checks; return `None` / `"Unavailable"` when unsupported.
