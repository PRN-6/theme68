# Development Handoff — theme68

Prepared for engineering review. Last verified: 2026-11-30 on Windows 11 Build 26300 (`rustc 1.99.1`, `node v24.22.1`).

## 1. Completed Features

- **Core Background Engine (`apps/core` -> `theme68-core.exe`)**:
  - Single-instance per-user mutex (`Local\theme68-core-<SID>`), console-free hidden top-level Win32 message loop (`theme68_CoreHiddenWindow`), `TaskbarCreated` Explorer recovery, `WM_POWERBROADCAST`, `WM_WTSSESSION_CHANGE`, `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE`, and `--restore-defaults-and-exit`.
- **Native System Tray (`crates/tray`)**:
  - Embedded multi-resolution icon (`assets/icons/theme68.ico`) loaded via `CreateIconFromResourceEx`, dynamic tooltip, and native Win32 menu containing all 10 required actions + dynamic `Quick Theme Switcher` submenu.
- **Secure Named Pipe IPC (`crates/ipc`, `crates/security`)**:
  - `\\.\pipe\theme68-core-<SID>` with `PIPE_REJECT_REMOTE_CLIENTS` and SDDL `D:P(A;;GA;;;SY)(A;;GA;;;<SID>)`, bounded 1 MiB length-prefixed JSON protocol (`v1`).
- **Separate Tauri 2 Dashboard (`apps/dashboard` -> `theme68-ui.exe`)**:
  - React 19 + TypeScript strict + Tailwind CSS v4, 11 navigation views, dark/light UI toggle, real metrics with `"Unavailable"` handling, terminates completely on window close (`CloseRequested` -> `exit(0)`) freeing all WebView2 processes while `theme68-core.exe` survives.
- **Theme Pack Engine & Restoration Journal (`crates/theme-engine`)**:
  - `.theme68` ZIP import/export with `ArchiveSecurityLimits`, SHA-256 verification, `v0 -> v1` migration, `ThemeLibrary` CRUD, atomic theme switching with rollback, and first-write-wins `WindowsChangeJournal` (`windows_journal.json`).
  - Built-in sample packs: `nord-midnight`, `solar-daylight`, `cyber-slate` under `assets/themes/`.
- **All 8 Customization Modules (`modules/*`)**:
  - `wallpaper`, `appearance`, `taskbar`, `cursor`, `sounds`, `desktop-companions`, `widgets`, `desktop-effects`.
- **Native Renderer & Lazy Overlay Host (`crates/renderer`, `apps/core/src/overlay_host.rs`)**:
  - D3D11 (with WARP fallback), Direct2D 1.1, DirectWrite, WIC bounded 16 MiB `TextureCache`, `LayeredOverlaySurface` (`UpdateLayeredWindow`), and `AdaptiveFrameScheduler`.
- **Performance Manager (`crates/performance`)**:
  - `Eco`, `Balanced`, `Ultra`, `Gaming` profiles with CPU/RAM hysteresis and configurable debounce.
- **Packaging & Scripts**:
  - `installer/theme68.nsi`, `scripts/build_portable.ps1`, `benchmarks/run_benchmarks.ps1`.

## 2. Incomplete / Manual Items

1. **NSIS Installer Compilation**: `installer/theme68.nsi` is written and complete, but `makensis.exe` is not installed in this environment, so producing the `.exe` setup installer requires running `makensis installer\theme68.nsi` on a machine with NSIS 3.x installed.
2. **Experimental Animated Video/Shader Wallpaper Loop**: `probe_workerw_host()` safely detects `WorkerW` availability and `WallpaperModule` falls back to static wallpapers safely; full continuous video decoding inside `WorkerW` was intentionally omitted to avoid adding FFmpeg/media-foundation bloat or breaking Windows 11 24H2+ `Progman` behavior without explicit hardware testing.
3. **Interactive Visual Verification**: Automated tests verified all Win32/D2D/IPC/Tauri process lifecycles headlessly; interactive desktop visual placement of tray popup menu, companions, and widgets should be visually spot-checked in an interactive Windows desktop session.

## 3. Architectural Decisions & Rationale

- **Dual-Binary Split (`theme68-core.exe` vs `theme68-ui.exe`)**: Keeping Tauri/WebView2 out of `theme68-core.exe` holds background memory at ~11.86 MB Working Set / ~1.97 MB Private Bytes vs ~340 MB combined when WebView2 is open.
- **Hidden Top-Level Window vs `HWND_MESSAGE`**: `CreateWindowExW` uses a hidden `WS_EX_TOOLWINDOW` top-level window rather than `HWND_MESSAGE` because Windows only broadcasts `TaskbarCreated`, `WM_POWERBROADCAST`, and `WM_SETTINGCHANGE` to top-level windows.
- **D2D `ID2D1DCRenderTarget` + `UpdateLayeredWindow`**: Chosen for transparent per-pixel alpha overlays (`widgets`, `companions`, `effects`) because it guarantees reliable transparency and click-through across both D3D11 hardware and WARP software environments without DWM swap-chain artifacts.
- **Lazy DXGI/PDH Initialization**: Deferring `CreateDXGIFactory1` and `PdhOpenQueryW` out of `CoreRuntime::initialize()` reduced tray-only startup working set from ~16.7 MB to ~11.86 MB.

## 4. Important Files

- Root workspace: `Cargo.toml`, `.gitignore`, `LICENSE`, `README.md`
- Core engine: `apps/core/src/{main.rs, engine.rs, window.rs, overlay_host.rs}`
- Dashboard: `apps/dashboard/src-tauri/src/main.rs`, `apps/dashboard/src/{App.tsx, api/coreClient.ts, types/theme68.ts}`
- Core crates: `crates/{common, security, configuration, module-api, windows-integration, tray, ipc, theme-engine, renderer, performance}/src/`
- Modules: `modules/{wallpaper, desktop-companions, widgets, taskbar, cursor, sounds, desktop-effects, appearance}/src/lib.rs`
- Tests & Packaging: `tests/{integration, security, performance}/`, `apps/dashboard/{src/App.test.tsx, e2e/dashboard.spec.ts}`, `installer/theme68.nsi`, `scripts/build_portable.ps1`, `benchmarks/run_benchmarks.ps1`

## 5. Exact Verification Commands

```powershell
# Rust formatting, lints, build, and all Rust unit/integration/security/performance tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build --bin theme68-core --bin theme68-ui
cargo test --workspace

# Frontend typecheck, Vitest unit tests, production bundle, and Playwright E2E
cd apps/dashboard
npm run typecheck
npm run test
npm run build
npm run test:e2e
cd ../..

# Release binaries, performance benchmarks, and portable package
cargo build --release --bin theme68-core --bin theme68-ui
powershell -ExecutionPolicy Bypass -File benchmarks/run_benchmarks.ps1
powershell -ExecutionPolicy Bypass -File scripts/build_portable.ps1
```
