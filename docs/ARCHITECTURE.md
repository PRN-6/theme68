# theme68 Architecture

## Process Separation

`theme68` splits runtime responsibilities across two independent executables to guarantee minimal background footprint:

1. **`theme68-core.exe` (`apps/core`)**
   - Pure native Rust + Win32 (`windows-rs` 0.62.2), free of Tauri, WebView2, or Tokio runtime overhead.
   - Owns a hidden top-level Win32 message window (`theme68_CoreHiddenWindow`, `WS_EX_TOOLWINDOW`, never shown) so Windows delivers `TaskbarCreated` (Explorer restart recovery), `WM_POWERBROADCAST`, `WM_WTSSESSION_CHANGE`, `WM_DISPLAYCHANGE`, `WM_DPICHANGED`, and `WM_SETTINGCHANGE`.
   - Enforces single-instance execution per user via `CreateMutexW("Local\\theme68-core-<SID>")`.
   - Runs a native `Shell_NotifyIconW` system tray controller (`crates/tray`) and a Windows Named Pipe IPC server (`crates/ipc`).
   - Hosts the lazy `OverlayHostManager` (`apps/core/src/overlay_host.rs`) which only spawns the Direct2D/D3D11/WIC overlay thread (`theme68-overlay-host`) when visual overlays (widgets, companions, effects) are enabled and unpaused.

2. **`theme68-ui.exe` (`apps/dashboard`)**
   - Tauri 2.13.0 + React 19 + TypeScript (strict) + Tailwind CSS v4.
   - Launched on demand from the tray (`Open Dashboard` / `Settings`) or standalone.
   - Communicates exclusively with `theme68-core.exe` over the per-user Named Pipe (`\\.\pipe\theme68-core-<SID>`).
   - Terminates completely on window close (`CloseRequested` -> `UnregisterDashboardPid` -> `app_handle.exit(0)`), freeing all WebView2 child processes without affecting `theme68-core.exe`.

## Workspace Crates & Modules

```text
apps/
  core/                    # theme68-core.exe lifecycle, Win32 loop, IPC server, overlay host
  dashboard/               # theme68-ui.exe Tauri 2 host + React/TS/Tailwind frontend
crates/
  common/                  # Shared DTOs, unified Theme68Error, AppPaths, write_atomic
  security/                # ID/path sanitization, zip-bomb limits, SHA-256, asset magic, pipe DACL
  configuration/           # TOML AppConfig schema, range clamping, last-known-good recovery
  module-api/              # CustomizationModule trait, panic-isolated ModuleRegistry
  windows-integration/     # Win32/COM wrappers (metrics, startup, wallpaper, appearance, process)
  tray/                    # Native Shell_NotifyIconW tray icon & Win32 popup menu
  ipc/                     # Framed bounded JSON Named Pipe client/server
  theme-engine/            # .theme68 archive import/export, schema migration, WindowsChangeJournal
  renderer/                # D3D11/D2D1/DirectWrite/WIC layered overlays & AdaptiveFrameScheduler
  performance/             # Eco/Balanced/Ultra/Gaming state machine with hysteresis & debounce
modules/
  wallpaper/               # Static, slideshow, light/dark auto, multi-monitor, opt-in animated fallback
  desktop-companions/      # Animated sprite-sheet state machines, cursor interaction, bounds
  widgets/                 # 11 lightweight widget formatters fed by shared SystemMetrics
  taskbar/                 # Supported transparency & ColorPrevalence preferences
  cursor/                  # Validated .cur/.ani role mappings
  sounds/                  # Validated .wav event mappings + PlaySoundW preview
  desktop-effects/         # Pre-allocated bounded particle pool
  appearance/              # Light/dark modes, DWM accent, transparency, desktop icons
```

## Resource Lifecycle & Lazy Initialization

- **Module Registry**: Enabled modules are initialized lazily on activation and unloaded (`unload()`) when disabled.
- **Metrics Collector**: `SystemMetricsCollector::new()` defers `CreateDXGIFactory1` (`dxgi.dll`) and `PdhOpenQueryW` (`pdh.dll`) until `GetSnapshot` or `GetMetrics` is called; idle background timer checks use lightweight `sample_lightweight()`.
- **Renderer Thread**: `OverlayHostManager` creates `GraphicsContext` (D3D11 + D2D + DirectWrite) and `TextureCache` (16 MiB LRU) only when at least one visual overlay module is enabled and not paused, and drops all GPU/GDI/WIC handles immediately upon pause, Gaming mode, or disable.
