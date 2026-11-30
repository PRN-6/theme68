# theme68 Performance Baseline (Pre-Final Optimization)

Captured before Stage A/B memory trimming, event-driven `SetWinEventHook` timer gating, and overlay dirty-frame optimizations on commit `952b3d0` (already merged with initial lazy DXGI/PDH hardening).

## Measurement Environment & Harness

- **Script**: `benchmarks/measure_tray.ps1 -Seconds 15 -Dashboard`
- **OS**: `Microsoft Windows NT 10.0.26300.0` (Windows 11, Build 26300)
- **CPU**: `AMD64 Family 25 Model 117 Stepping 2, AuthenticAMD` (12 logical CPUs)
- **Measurement Scope**: Isolated per-run `LOCALAPPDATA` and `WEBVIEW2_USER_DATA_FOLDER`; real `theme68-core.exe` + `theme68-ui.exe` release builds with `custom-protocol`.

## Pre-Stage-B Measured Baseline (`952b3d0`)

| Metric | Baseline Value | Observation |
| --- | --- | --- |
| Named Pipe Ping Readiness (`PingReadyMs`) | **290 ms** | Launch to first authenticated IPC pong |
| Core Tray-Only Working Set (`WorkingSetMiB`) | **11.83 MiB** | Prior to tray-idle `GetSnapshot` |
| Core Tray-Only Private Bytes (`PrivateMiB`) | **2.02 MiB** | Commit size |
| Machine CPU % (`MachineCpuPercent`) | **0 %** | Over 15s tray-idle sample window |
| Core Threads / Handles | **7 / 164** | Steady-state tray loop + IPC listener |
| Open Dashboard Tree Working Set (`OpenTreeWorkingSetMiB`) | **518.14 MiB** | `theme68-ui.exe` + **6** `msedgewebview2.exe` children |
| Open Dashboard Tree Private Bytes (`OpenTreePrivateMiB`) | **289.88 MiB** | Active WebView2 commit |
| Residual WebView2 Processes After Close | **0** | Clean teardown confirmed |
| Post-Close Core Working Set (`PostCloseCoreWorkingSetMiB`) | **17.33 MiB** | **Bottleneck identified**: `GetSnapshot` loaded DXGI + `PdhGpuProbe` and kept working-set pages resident after dashboard exit |

## Bottlenecks Diagnosed

1. **Retained DXGI/PDH Footprint After Dashboard Close**: Opening the dashboard triggered `GetSnapshot` -> `SystemMetricsCollector::sample()`, loading DXGI/PDH handles that stayed allocated after `theme68-ui.exe` exited (`11.83 -> 17.33 MiB`).
2. **Unconditional 2s Foreground Check Timer**: `TIMER_ENV_CHECK_ID` stayed armed every 2 seconds even when no dashboard, overlay, or slideshow was running.
3. **Unconditional 1 Hz Widget Redraws**: Static widgets (`Date`, `CustomText`, `Weather`, unchanged `Clock`) redrew every tick via `UpdateLayeredWindow`.
