# Development Handoff — theme68

Last verified: **2026-11-30** on **Windows 11 (`10.0.26300.0`, 12 logical CPUs)** (`rustc 1.99.1`, `cargo 1.99.1`, `node v24.22.1`, `npm 11.19.1`).

## 1. Completed & Verified Implementation

- **Background Core Engine (`apps/core` -> `theme68-core.exe`, 4,482,048 bytes release)**:
  - Per-user single instance (`Local\theme68-core-<SID>`), hidden top-level Win32 message loop (`theme68_CoreHiddenWindow`), `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)`, dynamic `TIMER_ENV_CHECK_ID` (`KillTimer` when idle/static), `TaskbarCreated` tray recovery, `GUID_SESSION_DISPLAY_STATUS` monitor power broadcast handling, deferred `WM_SETTINGCHANGE`, and `--restore-defaults-and-exit`.
- **Native Tray & Secure IPC (`crates/tray`, `crates/ipc`, `crates/security`)**:
  - Embedded multi-res `.ico`, Win32 popup context menu with profile labels (`Enable Eco/Balanced/Ultra/Gaming Mode`), dynamic `Quick Theme Switcher`, and `Restore Windows Appearance`.
  - Secured per-user Named Pipe (`FILE_FLAG_FIRST_PIPE_INSTANCE`, `PIPE_REJECT_REMOTE_CLIENTS`, SID DACL, bounded 1 MiB frames, capped at 16 concurrent worker threads) handling `Ping`, `GetSnapshot`, `GetMetrics`, `GetConfig`, `UpdateConfig`, `ApplyTheme`, `PreviewTheme`, `RevertPreview`, `EditTheme`, `ImportTheme`, `ExportTheme`, `CreateThemeFromCurrent`, `DuplicateTheme`, `DeleteTheme`, `RestoreWindowsDefaults`, `SetStartupEnabled`, `PreviewSound`, `ShutdownCore`.
- **On-Demand Tauri 2 Dashboard (`apps/dashboard` -> `theme68-ui.exe`, 9,671,168 bytes release with `custom-protocol`)**:
  - React 19 + TypeScript strict + Tailwind v4 across all 11 views, light/dark UI toggle, `prefers-reduced-motion` support, theme preview/revert banner, inline user theme metadata editing, full widget/companion/multi-monitor/cursor/sound/effect/settings controls, and complete WebView2 cleanup on window close (`ObservedWebViewsStillAlive = 0`).
- **Rendering & Resource Optimizations (`crates/renderer`, `apps/core/src/overlay_host.rs`, `crates/windows-integration/src/metrics.rs`)**:
  - Pre-decode WIC texture budget enforcement (`decode_with_budget`), fixed `AdaptiveFrameScheduler::set_paused(false)` transition bug, static widget dirty-frame skipping, non-modal Win32 desktop dragging/click handling (`OverlayInteraction` + `WM_CORE_APPLY_OVERLAY_MOVES`), opt-in `WorkerW` animated wallpaper hosting behind `enable_experimental_features`, and `release_heavy_probes()` + `EmptyWorkingSet` trimming (`PostCloseCoreWorkingSetMiB = 1.77 MiB`).
- **Transactional Theme Engine (`crates/theme-engine`)**:
  - Streaming SHA-256 export without holding archives in RAM, `File::create_new` duplicate/alias prevention, `reject_link` symlink + NTFS junction (`0x400`) rejection, `.previous-<id>` replacement backup, `ThemeLibrary::edit_theme`, and `WindowsChangeJournal::rollback_added_since` atomic switch rollback + `before-restore.json` safety backup.
- **Packaging**:
  - `dist\theme68-0.1.0-portable-win64.zip` (`4.78 MB`) built via `scripts/build_portable.ps1`.
  - `installer/theme68.nsi` updated with running-binary retry check, clean HKCU Run key checks, and explicit file removals.

## 2. Known Limitations & Manual Verification Items

1. **NSIS Compiler Not Installed**: `makensis.exe` is absent in this environment, so `installer/theme68.nsi` could not be compiled to a setup `.exe` here; compile on a machine with NSIS 3.x via `makensis installer\theme68.nsi`.
2. **Non-Interactive Desktop Session Constraints**: Agent execution runs in a session without an active Explorer taskbar (`FindWindow("Shell_TrayWnd") == 0`), so `Shell_NotifyIconW` cleanly defers tray registration until `TaskbarCreated`. Visual tray popup menu inspection, live desktop dragging of widgets/companions, and `WorkerW` visual compositing should be spot-checked manually in an interactive logged-in Windows desktop session.
3. **Animated Wallpaper Scope**: `WorkerW` opt-in animated wallpaper (`WallpaperMode::AnimatedExperimental`) renders D2D image drift/ambient lighting behind desktop icons when `probe_workerw_host()` succeeds and falls back safely to static wallpapers when unsupported or disabled; heavy continuous video codec playback (MediaFoundation/FFmpeg) is intentionally excluded to preserve zero-bloat size and idle stability.

## 3. Verification Commands

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release --workspace --features theme68-ui/custom-protocol
Push-Location apps\dashboard; npm run typecheck; npm run test; npm run build; npm run test:e2e; Pop-Location
powershell -ExecutionPolicy Bypass -File benchmarks\measure_tray.ps1 -Seconds 15 -Dashboard
powershell -ExecutionPolicy Bypass -File scripts\build_portable.ps1
```
