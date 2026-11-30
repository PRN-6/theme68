# theme68 Testing Guide

## Automated Test Suites

### 1. Rust Workspace Unit, Integration, Security & Performance Tests

Build the core and dashboard binaries first so `tests/integration` can spawn the real executables:

```powershell
cargo build --bin theme68-core --bin theme68-ui
cargo test --workspace
```

Test coverage across crates:
- `theme68-common`: Atomic file writes (`write_atomic`).
- `theme68-configuration`: TOML schema sanitization/clamping and automatic last-known-good (`config.lkg.toml`) recovery when `config.toml` is corrupted.
- `theme68-security`: Path traversal & reserved filename rejection, ID slug validation, zip-bomb ratio limits, SHA-256 verification, magic-byte asset checks, and current-user SID Pipe DACL creation.
- `theme68-ipc`: Protocol validation, length-prefixed framing, and real Named Pipe roundtrips.
- `theme68-module-api`: Lazy loading and dynamic unloading of modules.
- `theme68-windows-integration`: Single-instance Win32 mutex enforcement, real system/process metric collection, Windows build/monitor detection, startup command parsing, and accent color conversion.
- `theme68-tray`: Embedded multi-resolution `.ico` loading via `CreateIconFromResourceEx`.
- `theme68-theme-engine`: Schema `v0 -> v1` migration, valid `.theme68` archive import & traversal rejection, and `WindowsChangeJournal` baseline retention/rollback.
- `theme68-renderer`: `AdaptiveFrameScheduler` idle pause, WIC PNG decoding & LRU cache budgeting, D3D11/D2D1/DirectWrite device init, and real `LayeredOverlaySurface` `UpdateLayeredWindow` rendering.
- `theme68-performance`: Fullscreen debounce and CPU/RAM hysteresis verification.
- `modules/*`: Companion state machine & boundary clamping, widget grid snapping & honest `"Unavailable"` GPU display, particle pool capping, validated static wallpaper journaling, and invalid `.cur` rejection.
- `tests/integration/tests/core_lifecycle.rs`: Spawns real `theme68-core.exe`, verifies `Ping`, duplicate instance exit, real `GetSnapshot`, spawns and closes real `theme68-ui.exe` confirming core survival (`dashboard_running == false`), lists built-in themes, duplicates/exports/deletes/re-imports a `.theme68` pack, pauses/resumes animations, and verifies graceful `ShutdownCore`.
- `tests/security/tests/security_suite.rs`: Malicious manifests, future `min_app_version`, 512 KiB zip bomb, PE executable spoofed as `.png`, oversized/malformed IPC frames.
- `tests/performance/tests/perf_suite.rs`: 2,000-frame bounded particle simulation, Gaming mode zero-FPS teardown, and repeated theme listing latency.

### 2. Frontend Unit & Playwright E2E Tests

```powershell
cd apps/dashboard
npm run typecheck
npm run test
npm run build
npm run test:e2e
```

- **Vitest (`src/App.test.tsx`)**: 3 unit/component tests covering real metrics display, `"Unavailable"` sensor handling, navigation across all 11 sections, keyboard ArrowDown navigation, module toggles, profile switching, startup checkbox, UI light/dark toggle, and error alert rendering.
- **Playwright (`e2e/dashboard.spec.ts`)**: Runs headless Microsoft Edge (`channel: "msedge"`) against built `vite preview`, exercising Overview, Theme Library, Performance profile switching, and Settings OS compatibility display via mocked `__TAURI_INTERNALS__`.

### 3. Release Benchmark Harness

```powershell
cargo build --release --bin theme68-core --bin theme68-ui
powershell -ExecutionPolicy Bypass -File benchmarks/run_benchmarks.ps1
```

## Manual / Interactive Verification Notes

- **Interactive Desktop Tray Context Menu**: Because automated agent sessions run in a non-taskbar desktop context (`FindWindow("Shell_TrayWnd") == 0`), visual right-click menu rendering and live desktop wallpaper/overlay visual inspection on the interactive desktop must be performed manually by launching `theme68-core.exe` in a logged-in desktop session.
- **NSIS Installer Compilation (`installer/theme68.nsi`)**: `makensis.exe` was not installed in the build environment; compile manually with NSIS 3.x (`makensis installer\theme68.nsi`) once NSIS is installed.
