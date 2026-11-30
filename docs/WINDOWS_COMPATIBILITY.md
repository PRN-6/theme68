# Windows Compatibility & Feature Support Matrix

Verified on **Windows 11 (`10.0.26300.0`)** via `ntdll!RtlGetVersion` (`crates/windows-integration/src/environment.rs`).

## Supported Capabilities (Windows 10 1809+ & Windows 11)

| Capability | Backing Windows API | Behavior & Notes |
| --- | --- | --- |
| System Tray & Context Menu | `Shell_NotifyIconW`, `CreatePopupMenu`, `TrackPopupMenuEx`, `TaskbarCreated` | Recovers if `explorer.exe` restarts; defers cleanly if tray window is absent in headless sessions |
| Foreground & Session Events | `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)`, `WTSRegisterSessionNotification`, `RegisterPowerSettingNotification(GUID_SESSION_DISPLAY_STATUS)` | Event-driven pause on fullscreen/lock/display-off without constant background timer wakes when idle |
| Static & Multi-Monitor Wallpaper | `IDesktopWallpaper` COM + `SPI_SETDESKWALLPAPER` fallback | Zero active renderer device allocation in static mode |
| Light / Dark & Accent Preferences | `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`, `HKCU\Software\Microsoft\Windows\DWM` + `SMTO_ABORTIFHUNG` broadcast | Supported on Windows 10 >= 17763 and Windows 11; includes Explorer desktop icon show/hide |
| System Cursors & Sounds | `HKCU\Control Panel\Cursors` + `SPI_SETCURSORS`; `HKCU\AppEvents\Schemes\Apps\.Default` + `PlaySoundW` | Validates `.cur`/`.ani`/`.wav` headers and records journal baselines before applying |
| Desktop Overlays (Widgets, Companions, Effects) | `WS_EX_LAYERED` + D3D11 (WARP fallback) + Direct2D 1.1 + DirectWrite + WIC + `UpdateLayeredWindow` | Supports direct desktop mouse dragging (`!click_through`), grid snapping, and dirty-frame skipping |
| User Startup Integration | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | Standard user scope; zero UAC elevation |

## Experimental & Unsupported Integrations

- **Experimental Animated Wallpaper (`WallpaperMode::AnimatedExperimental`)**:
  - Disabled unless `general.enable_experimental_features = true`.
  - Uses `probe_workerw_host()` (`Progman` `0x052C` / `WorkerW` behind `SHELLDLL_DefView`) in `crates/renderer/src/workerw.rs` and `LayeredOverlaySurface::attach_to_workerw` for D2D backdrop motion/ambient visuals, suspending automatically on battery or Gaming mode.
  - On Windows builds or shell sessions where `WorkerW` cannot be acquired, falls back safely to static wallpaper without errors or Explorer instability.
- **Taskbar Custom Blur / Acrylic Overrides (`taskbar.experimental_blur_tint`)**:
  - Unsupported via stable public Win32 APIs on Windows 11 Build 26100/26300; `theme68` exposes native `EnableTransparency` and `ColorPrevalence` and refuses undocumented Explorer patching or DLL injection.
- **GPU Adapter & 3D Utilization Sensor**:
  - Uses DXGI (`CreateDXGIFactory1`) for adapter identification and PDH (`\GPU Engine(*engtype_3D)\Utilization Percentage`) on demand while dashboard or GPU widgets are active; reports `"Unavailable"` honestly if counters are absent.
