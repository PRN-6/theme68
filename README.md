# theme68

**Your Windows. Your Style. Zero Bloat.**

`theme68` is a native Windows 10/11 desktop personalization engine written in Rust with a separate, on-demand Tauri 2 + React + TypeScript dashboard.

## Highlights

- **Decoupled Dual-Process Design**:
  - `theme68-core.exe` (`apps/core`) runs silently in the Windows system tray using a native Win32 event loop (`GetMessageW`, `SetWinEventHook`, dynamic `WM_TIMER`) at **6.11 MiB Working Set** / **2.04 MiB Private Bytes** (**1.77 MiB Working Set** trimmed after dashboard close) and **0% idle CPU**.
  - `theme68-ui.exe` (`apps/dashboard`) hosts the Tauri 2 + WebView2 UI strictly on demand and terminates completely on close (`UnregisterDashboardPid` -> `exit(0)`), releasing all 6 `msedgewebview2.exe` child processes while `theme68-core.exe` keeps running.
- **Native Customization Modules (`modules/*`)**:
  - **Wallpaper Engine**: Static (`IDesktopWallpaper` COM + `SPI_SETDESKWALLPAPER`), slideshow, light/dark auto-switching, per-monitor overrides, Fit/Fill/Stretch/Center/Tile/Span, and opt-in experimental `WorkerW` animated wallpaper hosting with safe static fallback.
  - **Desktop Companions**: Animated sprite-sheet characters (`Idle`, `Walking`, `Running`, `Sleeping`, `Dragging`), direct Win32 desktop dragging and click reaction, cursor proximity interaction, work-area clamping, click-through toggle, and per-character FPS caps.
  - **Desktop Widgets**: Direct2D/DirectWrite overlays (`Clock`, `Date`, `Calendar`, `Cpu`, `Ram`, `Gpu`, `Battery`, `Storage`, `Network`, `CustomText`, opt-in `Weather`) fed by a single shared metrics collector, with dirty-frame skipping, grid snapping, and direct non-click-through desktop dragging.
  - **Taskbar & Windows Appearance**: Supported Windows personalization preferences (Apps/Shell light/dark mode, DWM accent color, `EnableTransparency`, `ColorPrevalence`, desktop icon visibility) with zero Explorer patching or DLL injection.
  - **Cursor Packs & System Sounds**: Validated `.cur`/`.ani` cursor role mappings (plus live cursor preview pad and trail effect integration) and `.wav` sound scheme mappings with `PlaySoundW` preview.
  - **Desktop Effects**: Pre-allocated bounded particle overlays (`MouseParticles`, `CursorTrails`, `AmbientDust`, `SeasonalSnow`, `SeasonalSakura`) with battery/gaming auto-pause.
- **Portable `.theme68` Packs & Safe Rollback**:
  - ZIP + JSON v1 manifests (with v0 migration), SHA-256 asset checks, symlink/reparse-point (`FILE_ATTRIBUTE_REPARSE_POINT`) & zip-bomb guards, non-destructive live preview/revert (`PreviewTheme` / `RevertPreview`), user theme metadata editing (`EditTheme`), and first-write-wins transactional OS restoration (`WindowsChangeJournal`).
- **Performance Manager**:
  - `Eco` (<=15 FPS), `Balanced` (<=30 FPS), `Ultra` (<=60 FPS), and `Gaming` (`0 FPS` fullscreen pause) profiles with CPU/RAM pressure hysteresis and configurable debounce.

## Prerequisites

- Windows 10 (1809+) or Windows 11
- Rust toolchain (`rustc`, `cargo`)
- Node.js + `npm`
- Microsoft Edge WebView2 Runtime (for `theme68-ui.exe`)
- Optional: NSIS 3.x (`makensis.exe`) to compile `installer/theme68.nsi`

## Quick Start

```powershell
# 1. Build the dashboard frontend bundle
cd apps/dashboard
npm install
npm run build
cd ../..

# 2. Build release binaries with custom-protocol assets embedded
cargo build --release --workspace --features theme68-ui/custom-protocol

# 3. Launch the core engine (and optionally open the dashboard)
.\target\release\theme68-core.exe --open-dashboard

# 4. Build the portable distribution ZIP
powershell -ExecutionPolicy Bypass -File scripts\build_portable.ps1
```

## Documentation

- [Root Architecture Overview](ARCHITECTURE.md)
- [Development Handoff](DEVELOPMENT_HANDOFF.md)
- [Implementation Status](docs/IMPLEMENTATION_STATUS.md)
- [Audit Report](docs/AUDIT_REPORT.md)
- [Performance Baseline](docs/PERFORMANCE_BASELINE.md)
- [Performance Results](docs/PERFORMANCE_RESULTS.md)
- [Security Audit](docs/SECURITY_AUDIT.md)
- [Windows Compatibility](docs/WINDOWS_COMPATIBILITY.md)
- [Test Report](docs/TEST_REPORT.md)
- [Theme Pack Format](docs/THEME_FORMAT.md)
- [User Guide](docs/USER_GUIDE.md)

## License

MIT License — see [LICENSE](LICENSE).
