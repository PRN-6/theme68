# Windows Compatibility & Feature Support Matrix

`theme68` detects the true OS build via `ntdll!RtlGetVersion` (`crates/windows-integration/src/environment.rs`) and exposes detected capabilities in `EngineStateSnapshot.capabilities`.

## Supported Features (Windows 10 1809+ & Windows 11)

| Feature | Backing Mechanism | Notes |
| --- | --- | --- |
| System Tray & Context Menu | `Shell_NotifyIconW`, `CreatePopupMenu`, `TrackPopupMenuEx`, `TaskbarCreated` | Recovers automatically if `explorer.exe` restarts |
| Static & Multi-Monitor Wallpaper | `IDesktopWallpaper` COM + `SPI_SETDESKWALLPAPER` fallback | Zero continuous rendering when static |
| Light / Dark Mode | `HKCU\...\Themes\Personalize` + `WM_SETTINGCHANGE("ImmersiveColorSet")` | Supported on Windows 10 build >= 17763 and Windows 11 |
| Accent Color & Transparency | `HKCU\...\DWM` + `EnableTransparency` + `ColorPrevalence` | Broadcasts with `SMTO_ABORTIFHUNG` |
| System Cursors | `HKCU\Control Panel\Cursors` + `SPI_SETCURSORS` | Asset magic validated before apply |
| System Sound Schemes & Preview | `HKCU\AppEvents\Schemes\Apps\.Default` + `PlaySoundW` | `.wav` validated before apply/play |
| Desktop Overlays (Widgets, Companions, Effects) | `WS_EX_LAYERED` + D2D/DirectWrite/WIC + `UpdateLayeredWindow` | Hardware D3D11 with automatic WARP fallback |
| Per-User Startup | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | Zero UAC elevation required |

## Experimental & Unsupported Features

- **Animated Wallpaper Hosting (`WallpaperMode::AnimatedExperimental`)**:
  - Isolated behind `general.enable_experimental_features = true`.
  - Probes `Progman` (`0x052C`) / `WorkerW` behind `SHELLDLL_DefView` (`crates/renderer/src/workerw.rs`).
  - On Windows 11 24H2+/Build 26xxx or headless sessions where `WorkerW` hierarchy differs or experimental features are disabled, `theme68` falls back safely to static wallpaper rather than forcing fragile window hacks.
- **Custom Taskbar Blur / Acrylic Overrides (`taskbar.experimental_blur_tint`)**:
  - Windows 11 Build >= 26100 does not provide a supported public API to override Explorer taskbar blur/opacity arbitrarily. `theme68` supports native `EnableTransparency` and `ColorPrevalence`, explicitly flags custom blur tinting as unsupported/experimental, and **never** injects DLLs or patches `explorer.exe`.
- **GPU Utilization Sensor**:
  - Queries DXGI adapter name via `CreateDXGIFactory1` and 3D engine utilization via PDH (`\GPU Engine(*engtype_3D)\Utilization Percentage`). If PDH returns no counter on a given driver/VM, the dashboard reports `"Unavailable"` honestly.
