# theme68 Performance Results

Measured on release builds compiled with `cargo build --release --workspace --features theme68-ui/custom-protocol` on **2026-11-30** (`89cd6b0`).

## Hardware & OS Environment

- **OS**: `Microsoft Windows NT 10.0.26300.0` (Windows 11, Build 26300)
- **CPU**: `AMD64 Family 25 Model 117 Stepping 2, AuthenticAMD` (12 logical CPUs)
- **Harness**: `benchmarks/measure_tray.ps1` using isolated per-run `LOCALAPPDATA` and `WEBVIEW2_USER_DATA_FOLDER`.

## Binary & Distribution Sizes

| Artifact | Path | Measured Size |
| --- | --- | --- |
| Background Core Engine | `target\release\theme68-core.exe` | **4,482,048 bytes** (~4.27 MiB) |
| Dashboard Host | `target\release\theme68-ui.exe` | **9,671,168 bytes** (~9.22 MiB) |
| Portable Distribution Archive | `dist\theme68-0.1.0-portable-win64.zip` | **4.78 MB** |

## Tray Idle vs Open Dashboard Lifecycle (`-Profile balanced -Seconds 15 -Dashboard`)

| Metric | Baseline (`952b3d0`) | Final (`89cd6b0`) | Change |
| --- | --- | --- | --- |
| Ping Readiness (`PingReadyMs`) | 290 ms | **219 ms** | -24.5% |
| Core Idle Working Set (`WorkingSetMiB`) | 11.83 MiB | **6.11 MiB** | -48.4% |
| Core Idle Private Bytes (`PrivateMiB`) | 2.02 MiB | **2.04 MiB** | ~steady |
| Machine CPU % (`MachineCpuPercent`) | 0 % | **0 %** | 0% idle CPU |
| Threads / Handles | 7 / 164 | **7 / 164** | Minimal |
| Open Dashboard Tree Working Set | 518.14 MiB | **494.74 MiB** | Lower UI footprint |
| Open Dashboard Tree Private Bytes | 289.88 MiB | **273.79 MiB** | -5.5% |
| WebView2 Processes While Open | 6 | **6** | Scoped to UI lifetime |
| WebView2 Processes After Close | 0 | **0** | Zero residual WebView2 |
| Post-Close Core Working Set (`PostCloseCoreWorkingSetMiB`) | 17.33 MiB | **1.77 MiB** | **-89.8%** (DXGI/PDH release + `EmptyWorkingSet`) |

## Cross-Profile Idle Comparison (`measure_tray.ps1 -Seconds 10`)

| Profile | PingReadyMs | WorkingSetMiB | PrivateMiB | MachineCpuPercent | Threads | Handles |
| --- | --- | --- | --- | --- | --- | --- |
| `eco` | 69 ms | **6.10 MiB** | 2.03 MiB | 0 % | 7 | 164 |
| `ultra` | 62 ms | **6.10 MiB** | 2.04 MiB | 0 % | 7 | 164 |
| `gaming` | 63 ms | **6.09 MiB** | 2.02 MiB | 0 % | 7 | 164 |

## Implemented Optimizations Driving These Numbers

1. **Lazy & Reclaimable Probes (`crates/windows-integration/src/metrics.rs`, `apps/core/src/engine.rs`)**: `SystemMetricsCollector` avoids DXGI/PDH DLL initialization on startup, and drops `PdhGpuProbe` + calls `EmptyWorkingSet(GetCurrentProcess())` when the dashboard disconnects and no overlay host is active.
2. **Event-Driven Loop (`apps/core/src/window.rs`)**: Replaced continuous `2000ms` timer polling with `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` and dynamically armed/killed `TIMER_ENV_CHECK_ID` (`WM_CORE_SYNC_TIMERS`).
3. **Dirty-Frame Skipping (`apps/core/src/overlay_host.rs`)**: Static widgets (`Date`, `CustomText`, `Weather`, unchanged `Clock`) skip `UpdateLayeredWindow` redraws unless rendered text, layout, or styling actually changes.
4. **Pre-Decode Texture Budget (`crates/renderer/src/wic.rs`)**: `decode_with_budget` validates image dimensions against `texture_layout(w, h, budget)` before allocating pixel memory.
