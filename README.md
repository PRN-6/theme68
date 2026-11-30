# theme68

**Your Windows. Your Style. Zero Bloat.**

`theme68` is a lightweight, modular Windows 10/11 desktop personalization engine written in Rust with a separate on-demand Tauri 2 + React + TypeScript dashboard.

## Highlights

- **Decoupled Architecture**:
  - `theme68-core.exe` runs silently in the Windows system tray (~11.86 MB Working Set / ~1.97 MB Private Bytes idle, 0% idle CPU) using a native Win32 event loop.
  - `theme68-ui.exe` (Tauri 2 + WebView2) launches only when opened and terminates completely on window close, releasing WebView2 processes while `theme68-core.exe` keeps running.
- **Native Customization Modules**:
  - **Wallpaper Engine**: Static (`IDesktopWallpaper` COM + `SPI_SETDESKWALLPAPER`), slideshow, light/dark auto-switching, multi-monitor layouts, Fit/Fill/Stretch/Center/Tile/Span, and isolated opt-in animated wallpaper probing.
  - **Desktop Companions**: Sprite-sheet 2D desktop characters with `Idle`, `Walking`, `Running`, `Sleeping`, and `Dragging` state machines, cursor interaction, work-area bounds, click-through mode, and per-character FPS caps.
  - **Desktop Widgets**: Lightweight Direct2D/DirectWrite overlays (`Clock`, `Date`, `Calendar`, `Cpu`, `Ram`, `Gpu`, `Battery`, `Storage`, `Network`, `CustomText`, opt-in `Weather`) fed by a shared metrics collector.
  - **Taskbar & Windows Appearance**: Supported Windows personalization preferences (light/dark mode, accent color, transparency, `ColorPrevalence`, desktop icons) without patching `explorer.exe` or injecting DLLs.
  - **Cursor Packs & System Sounds**: Validated `.cur`/`.ani` cursor role mappings and `.wav` sound scheme mappings with `PlaySoundW` preview.
  - **Desktop Effects**: Bounded zero-allocation particle overlays (`MouseParticles`, `CursorTrails`, `AmbientDust`, `SeasonalSnow`, `SeasonalSakura`).
- **Portable `.theme68` Theme Packs**: Declarative ZIP + JSON manifests with SHA-256 integrity checks, zip-bomb/path-traversal protection, schema migration, atomic switching, and transactional Windows settings restoration.
- **Intelligent Performance Manager**: `Eco`, `Balanced`, `Ultra`, and `Gaming` profiles with fullscreen detection, battery/AC rules, session lock handling, hysteresis, and debouncing.

## Prerequisites

- Windows 10 (1809+) or Windows 11
- Rust toolchain (`rustc >= 1.88`, `cargo`)
- Node.js `>= 22` and `npm`
- Microsoft Edge WebView2 Runtime (for `theme68-ui.exe`)
- Optional: NSIS 3.x (`makensis.exe`) to compile `installer/theme68.nsi`

## Quick Start

```powershell
# 1. Build the dashboard frontend
cd apps/dashboard
npm install
npm run build
cd ../..

# 2. Build core and dashboard binaries (debug or release)
cargo build --release --bin theme68-core --bin theme68-ui

# 3. Run the background core engine (or launch dashboard directly)
.\target\release\theme68-core.exe --open-dashboard
```

## Documentation

- [Architecture Overview](docs/ARCHITECTURE.md)
- [Performance & Benchmarks](docs/PERFORMANCE.md)
- [Security Model](docs/SECURITY.md)
- [Theme Format Specification](docs/THEME_FORMAT.md)
- [Windows Compatibility](docs/WINDOWS_COMPATIBILITY.md)
- [Testing Guide](docs/TESTING.md)
- [Contributing Guide](docs/CONTRIBUTING.md)
- [Implementation Status](docs/IMPLEMENTATION_STATUS.md)
- [Development Handoff](docs/DEVELOPMENT_HANDOFF.md)

## License

MIT License — see [LICENSE](LICENSE).
