# theme68 Implementation Status

Last Updated: 2026-11-30

## Phase 1A — Rust Workspace, Core Engine, Native Tray, and Secure IPC (Completed)

### Implemented
- **Workspace & Shared Crates**:
  - `crates/common`: Shared DTOs, unified errors, atomic file writes (`write_atomic`), per-user path layout (`AppPaths`).
  - `crates/security`: Path traversal & reserved filename guards, archive bomb limits, SHA-256 verification, asset magic validation, current-user SID DACL builder (`PipeSecurityDescriptor`).
  - `crates/configuration`: TOML configuration schema for core, performance profiles, and all 8 modules with range clamping, atomic writes, and last-known-good (`config.lkg.toml`) automatic recovery.
  - `crates/module-api`: `CustomizationModule` trait and `ModuleRegistry` with lazy loading, dynamic unloading, and panic isolation.
  - `crates/windows-integration`: Win32 single-instance mutex, real system/process metrics collector (`GetSystemTimes`, `GlobalMemoryStatusEx`, `GetProcessMemoryInfo`, `GetSystemPowerStatus`, `GetIfTable2`, `GetDiskFreeSpaceExW`, DXGI adapter info + PDH GPU probe), OS build capability detection (`RtlGetVersion`), fullscreen detection, monitor enumeration, registry helpers, startup registration, and process launcher.
  - `crates/tray`: Native `Shell_NotifyIconW` controller, embedded multi-resolution `.ico`, Explorer `TaskbarCreated` recovery, and full Win32 context menu (`Open Dashboard`, `Quick Theme Switcher`, `Pause Animations`, `Resume Animations`, `Enable Performance Mode`, `Enable Gaming Mode`, `Restore Default Windows Appearance`, `Start with Windows`, `Settings`, `Exit theme68`).
  - `crates/ipc`: Framed bounded JSON over Windows Named Pipes restricted to current user SID + `PIPE_REJECT_REMOTE_CLIENTS`.
  - `apps/core` (`theme68-core.exe`): Console-free hidden Win32 message loop handling tray callbacks, `TaskbarCreated`, `WM_POWERBROADCAST`, `WM_WTSSESSION_CHANGE`, `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE`, IPC server, and single-instance enforcement.
- **Integration Tests**: `tests/integration/tests/core_lifecycle.rs` verifies real `theme68-core.exe` startup, Ping, duplicate instance exit, real snapshot metrics, and graceful IPC shutdown.

## Phase 1B — Separate Tauri 2 Dashboard (`theme68-ui.exe`) (Completed)

### Implemented
- **Separate Dashboard Process (`apps/dashboard`)**:
  - `apps/dashboard/src-tauri` (`theme68-ui.exe`): Tauri 2.13.0 host with single-instance mutex, auto-launch/connection to `theme68-core.exe` over secure Named Pipes, PID registration/unregistration, and full WebView2 termination on window close while `theme68-core.exe` survives.
  - `apps/dashboard/src`: React 19 + TypeScript strict + Tailwind CSS v4 interface implementing all 11 navigation views (Overview, Theme Library, Wallpapers, Desktop Companions, Widgets, Taskbar, Cursors, System Sounds, Desktop Effects, Performance, Settings), dark/light UI theme toggle, keyboard navigation, and live real-metric cards with honest `"Unavailable"` indicators.
- **Verification**:
  - Frontend `tsc --noEmit`, `vitest run` (2 passed), and `vite build` passed.
  - `tests/integration/tests/core_lifecycle.rs` verified real `theme68-ui.exe` launch, termination, and `theme68-core.exe` survival (`dashboard_running == false`).

## Phase 2 — Theme Engine, Restoration Journal, and System Modules (Completed)

### Implemented
- **`crates/theme-engine`**:
  - Declarative `ThemeManifest` validation (`schema_version`, semver checks, asset hashes, path traversal rejection) and schema `v0 -> v1` migration.
  - Secure `.theme68` ZIP import/export with `ArchiveSecurityLimits` (entry cap, byte caps, zip-bomb ratio detection, symlink/executable rejection, SHA-256 verification).
  - `WindowsChangeJournal` + `WindowsSettingsBackend` (`LiveWindowsBackend` and `InMemoryWindowsBackend`) recording first-seen pre-theme68 baselines for transactional rollback and default restoration.
  - `ThemeLibrary` supporting listing, import, export, creation from active config, duplication, deletion, and atomic switching with rollback.
- **Customization Modules**:
  - `modules/wallpaper`: Static, slideshow, light/dark auto-switch, multi-monitor `IDesktopWallpaper`, Fit/Fill/Stretch/Center/Tile/Span, and safe static fallback when experimental animated mode is not enabled.
  - `modules/appearance`: Light/dark apps & shell mode, DWM accent color, transparency, and desktop icon visibility.
  - `modules/taskbar`: Supported Windows transparency and `ColorPrevalence` toggles, explicitly reporting unsupported/experimental blur without Explorer hooking.
  - `modules/cursor`: Validated `.cur` / `.ani` role mapping + `SPI_SETCURSORS` reload.
  - `modules/sounds`: Validated `.wav` scheme mapping + async `PlaySoundW` preview.
- **Sample Theme Packs (`assets/themes/`)**: Built `nord-midnight`, `solar-daylight`, and `cyber-slate` with original PNG wallpapers, `.cur` cursor, `.wav` chime, and `.theme68` archives.

## Phase 3 — Native Direct2D/D3D11/WIC Renderer, Companions, Widgets, and Effects (Completed)

### Implemented
- **`crates/renderer`**:
  - `GraphicsContext`: Lazily initializes D3D11 (with automatic WARP fallback), Direct2D 1.1, and DirectWrite, plus GPU device-loss recovery (`GetDeviceRemovedReason`).
  - `wic::TextureCache`: Windows Imaging Component (`IWICImagingFactory`) image decoding into `32bppPBGRA` with a bounded 16 MiB LRU memory cache.
  - `LayeredOverlaySurface`: Transparent `WS_EX_LAYERED` per-pixel alpha Win32 windows driven by `ID2D1DCRenderTarget` + `UpdateLayeredWindow`, supporting rounded Fluent panels, DirectWrite typography, sprite sheet sub-rectangle rendering, and particles.
  - `AdaptiveFrameScheduler`: Completely suspends frame rendering (`next_wait() == None`) when paused or at 0 FPS, and tracks skipped frames when behind budget.
  - `workerw`: Safe opt-in `WorkerW` probe behind desktop icons with static fallback.
- **Visual Modules**:
  - `modules/desktop-companions`: State machine (`Idle`, `Walking`, `Running`, `Sleeping`, `Dragging`), cursor interaction, work-area confinement, per-character FPS limits, click-through mode, and built-in `assets/characters/pixel-fox.png` sprite sheet.
  - `modules/widgets`: All 11 widget kinds (`Clock`, `Date`, `Calendar`, `Cpu`, `Ram`, `Gpu`, `Battery`, `Storage`, `Network`, `CustomText`, `Weather`) fed from a single shared `SystemMetrics` snapshot, grid snapping, and honest `"Unavailable"` / offline states.
  - `modules/desktop-effects`: Pre-allocated zero-allocation particle pool (`MouseParticles`, `CursorTrails`, `AmbientDust`, `SeasonalSnow`, `SeasonalSakura`) with quality scaling and battery pause.
- **`apps/core/src/overlay_host.rs`**: Lazy overlay thread created only when visual modules are active and completely torn down (releasing D2D/D3D11/WIC resources) when disabled or paused.

## Phase 4 — Intelligent Performance Manager & Resource Optimization (Completed)

### Implemented
- **`crates/performance`**:
  - `PerformanceManager` evaluating `Eco`, `Balanced`, `Ultra`, and `Gaming` profiles against live `EnvironmentSignals` (fullscreen foreground app, battery saver, AC vs battery power, display off, session lock, desktop visibility, CPU/RAM pressure).
  - Hysteresis on CPU/RAM pressure (`-10%` CPU / `-6%` RAM exit band) and configurable debouncing (`debounce_ms`) to prevent rapid mode flapping.
- **Optimization & Real Profiling (`scripts/measure_performance.ps1`)**:
  - Deferred DXGI and PDH GPU probe loading until full telemetry (`GetSnapshot` / `GetMetrics`) is requested, and added `sample_lightweight()` for background checks.
  - Measured release `theme68-core.exe` on Windows 11 (12 logical CPUs): **11.85 MB Working Set** (**1.96 MB Private Bytes**), **0% idle CPU**, and **11.98 MB** after `theme68-ui.exe` closes and releases WebView2.

### Remaining Phases
- **Phase 1B**: Separate Tauri 2 + React + TypeScript + Tailwind CSS dashboard (`theme68-ui.exe`) with clean termination on close while core continues running.
- **Phase 2**: `.theme68` archive theme engine, transactional Windows restoration journal, static/slideshow/light-dark wallpapers, appearance, cursors, sounds, and taskbar modules.
- **Phase 3**: Direct2D / D3D11 / WIC native rendering subsystem, desktop companions, lightweight widgets, desktop effects, and opt-in animated wallpaper host.
- **Phase 4**: Intelligent performance manager with hysteresis/debounce, gaming mode, battery optimizations, and resource profiling.
- **Phase 5**: Full security/performance/Playwright test suites, NSIS installer, and complete documentation suite.
