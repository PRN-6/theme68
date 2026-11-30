# theme68 Architecture

## 1. Dual-Process Separation

`theme68` separates background desktop management from web UI rendering across two binaries:

1. **`theme68-core.exe` (`apps/core`)**
   - Pure Rust + native Win32 (`windows-rs` 0.62.2), with zero WebView2, Tauri, Chromium, Node.js, or Python runtime dependencies.
   - Single-instance per user enforced via `CreateMutexW("Local\\theme68-core-<SID>")` (`crates/windows-integration/src/single_instance.rs`).
   - Runs a hidden top-level Win32 message window (`theme68_CoreHiddenWindow`, `WS_EX_TOOLWINDOW`, never shown) so Windows delivers broadcasts (`TaskbarCreated`, `WM_POWERBROADCAST` + `GUID_SESSION_DISPLAY_STATUS`, `WM_WTSSESSION_CHANGE`, `WM_DISPLAYCHANGE`, `WM_DPICHANGED`, deferred `WM_SETTINGCHANGE`).
   - Tracks foreground window changes event-driven via `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` and dynamically arms `TIMER_ENV_CHECK_ID` (`2000ms`) only while the dashboard is open, overlays/slideshows are active, or fullscreen recovery checks are needed — disarming via `KillTimer` in pure static/tray-idle mode.
   - Hosts `NamedPipeServer` (`\\.\pipe\theme68-core-<SID>`) with `FILE_FLAG_FIRST_PIPE_INSTANCE`, `PIPE_REJECT_REMOTE_CLIENTS`, user SID DACL, and a bounded cap of `MAX_CONCURRENT_IPC_WORKERS = 16`.
   - Hosts lazy `OverlayHostManager` (`apps/core/src/overlay_host.rs`), which spawns the dedicated Direct2D/D3D11/WIC overlay thread (`theme68-overlay-host`) only when unpaused visual overlays or opt-in experimental animated wallpaper hosting require rendering.

2. **`theme68-ui.exe` (`apps/dashboard`)**
   - Tauri 2 + React 19 + TypeScript (strict) + Tailwind CSS v4.
   - Connects on demand to `theme68-core.exe` via `theme68-ipc::NamedPipeClient` and registers its PID (`RegisterDashboardPid`).
   - Polls state visibility-aware (`document.hidden` pauses polling, revision ref cancels stale updates).
   - Sends `UnregisterDashboardPid` and calls `app_handle.exit(0)` on window close, immediately terminating `theme68-ui.exe` and all `msedgewebview2.exe` child processes while `theme68-core.exe` trims PDH/DXGI probes and remains active in the tray.

## 2. Workspace Structure

```text
apps/
  core/                    # theme68-core.exe: CoreRuntime, Win32 loop, IPC dispatch, OverlayHostManager
  dashboard/               # theme68-ui.exe: Tauri 2 Rust host + React/TS/Tailwind UI + Vitest/Playwright
crates/
  common/                  # Shared DTOs, Theme68Error, AppPaths, write_atomic, accent_dwords
  configuration/           # TOML AppConfig schema, sanitization, last-known-good config recovery
  ipc/                     # Bounded v1 JSON Named Pipe protocol + worker-capped Windows pipe server
  module-api/              # CustomizationModule trait + lazy/panic-isolated ModuleRegistry
  performance/             # Eco/Balanced/Ultra/Gaming manager, CPU/RAM hysteresis, fullscreen debounce
  renderer/                # D3D11/D2D1/DirectWrite/WIC layered surfaces, interactive drag state, WorkerW probe
  security/                # ID/path/reparse-point guards, zip-bomb & hash checks, SDDL Pipe ACL
  theme-engine/            # .theme68 pack import/export/migration/edit, WindowsChangeJournal rollback
  tray/                    # Shell_NotifyIconW embedded icon & Win32 popup context menu
  windows-integration/     # Win32/COM wrappers: metrics (+ EmptyWorkingSet trim), wallpaper, registry, startup
modules/
  appearance/              # Dark/light modes, DWM accent, transparency, desktop icon visibility
  cursor/                  # Validated .cur/.ani cursor role mappings + trail hint
  desktop-companions/      # Sprite-sheet companion actor state machine + bounds clamping
  desktop-effects/         # Pre-allocated bounded ParticleSystem
  sounds/                  # Validated .wav sound schemes + PlaySoundW preview
  taskbar/                 # Supported taskbar transparency & ColorPrevalence flags
  wallpaper/               # Static/slideshow/light-dark/per-monitor wallpaper + experimental fallback
  widgets/                 # 11 lightweight desktop widget formatters + snap_to_grid
tests/
  integration/             # Real binary lifecycle, pipe IPC, UI spawn/close, theme CRUD tests
  performance/             # Frame scheduler & particle budget regression tests
  security/                # Archive bomb/alias/symlink/reparse-point, manifest, IPC, edit guard tests
```

## 3. Resource Lifecycle & Key Flows

- **Atomic Theme Switch & Preview Rollback**:
  - `ApplyTheme` snapshots prior `AppConfig` and `WindowsChangeJournal`; on any non-experimental module failure, `WindowsChangeJournal::rollback_added_since` reverts newly touched OS entries before re-syncing the prior config.
  - `PreviewTheme` captures a temporary `preview_baseline` without persisting `config.toml` until `ApplyTheme` is confirmed, and `RevertPreview` restores both config and journal cleanly.
- **Lazy Probe Release & Memory Trimming**:
  - `SystemMetricsCollector::new()` avoids loading `dxgi.dll` or `pdh.dll` until `GetSnapshot`/`GetMetrics` is needed by the dashboard or an active metrics widget.
  - When `dashboard_pid` disconnects and no overlay host is active, `CoreRuntime` calls `SystemMetricsCollector::release_heavy_probes()` + `trim_current_process_working_set()` (`EmptyWorkingSet(GetCurrentProcess())`), shrinking idle working set down to **~1.77–6.11 MiB**.
- **Interactive Desktop Overlays**:
  - `LayeredOverlaySurface` supports direct Win32 `WM_LBUTTONDOWN` / `WM_MOUSEMOVE` / `WM_LBUTTONUP` dragging when `click_through == false` without blocking the animation frame loop, posting `WM_CORE_APPLY_OVERLAY_MOVES` to persist coordinates and grid snapping.
  - `WidgetOverlaySlot` redraws via `UpdateLayeredWindow` strictly on `RenderedWidgetContent`, geometry, or style changes instead of redrawing static widgets every tick.
