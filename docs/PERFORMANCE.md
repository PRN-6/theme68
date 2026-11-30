# theme68 Performance & Measurements

## Engineering Approach

1. **Event-Driven Core**: `theme68-core.exe` blocks on `GetMessageW` with a 2-second lightweight environment check timer and zero busy loops.
2. **Lazy Graphics & Sensor Loading**: D3D11/Direct2D/DirectWrite, WIC texture caches, DXGI adapter queries, and PDH GPU counters are never initialized in tray-only idle mode.
3. **Adaptive Frame Scheduling**: `AdaptiveFrameScheduler` returns `next_wait() == None` (infinite sleep) when animations are paused or target FPS is `0`. Widgets repaint only on 1 Hz ticks or content changes.
4. **Shared Metrics**: All widgets read from one central `SystemMetricsCollector` snapshot rather than spawning per-widget polling loops.
5. **Process Isolation**: WebView2 overhead exists only while `theme68-ui.exe` is open and drops to zero immediately on close.

## Measured Test Environment & Results

Measurements collected by running `benchmarks/run_benchmarks.ps1` against release binaries (`cargo build --release --bin theme68-core --bin theme68-ui`):

- **OS**: `Microsoft Windows NT 10.0.26300.0` (Windows 11 Home Single Language, Build 26300)
- **Logical CPUs**: 12

| Metric | Measured Value | Notes |
| --- | --- | --- |
| `theme68-core.exe` binary size | **4.10 MB** | Release LTO build |
| `theme68-ui.exe` binary size | **9.14 MB** | Release Tauri 2 host |
| Core startup probe (`benchmarks/run_benchmarks.ps1`) | **359 ms** | Process launch + 120 ms ready check |
| Core tray-only idle Working Set | **11.86 MB** | Below 15 MB target |
| Core tray-only idle Private Bytes | **1.97 MB** | Commit footprint |
| Core idle CPU (5s window) | **0.0%** | Measured via `TotalProcessorTime` |
| Dashboard host (`theme68-ui.exe`) Working Set | **37.23 MB** | While dashboard window is open |
| Spawned `msedgewebview2.exe` child Working Set | **302.64 MB** | WebView2 browser/GPU/renderer processes while open |
| Remaining `msedgewebview2.exe` processes after UI close | **0** | Complete WebView2 resource release |
| Core Working Set after dashboard close | **11.99 MB** | Core survives cleanly |

## Performance Profiles (`crates/performance`)

- **Eco**: `<= 15 FPS` cap, auto-selected on battery if configured, aggressive suspension.
- **Balanced**: `<= 30 FPS` cap, adaptive scheduling.
- **Ultra**: `<= 60 FPS` (configurable up to `144 FPS`).
- **Gaming**: `0 FPS`, suspends overlays/effects/animations automatically when fullscreen foreground applications are detected (debounced by `debounce_ms`, default `1500 ms`) and resumes prior profile when gaming ends.
- **Hysteresis**: CPU pressure latches at `>= 85%` and clears at `<= 75%`; RAM pressure latches at `>= 88%` and clears at `<= 82%`.
