# theme68 Engineering Audit Report

Date: **2026-11-30**
Scope: Full repository review across `apps/`, `crates/`, `modules/`, `tests/`, `benchmarks/`, `installer/`, and `scripts/`.

## 1. Key Findings Identified & Remediated

| Finding | Location | Resolution |
| --- | --- | --- |
| Scheduler admitted excess frames when `set_paused(false)` ran repeatedly | `crates/renderer/src/scheduler.rs` | Only mark `dirty = true` on an actual `paused -> unpaused` transition; regression test added. |
| WIC decode checked texture cache budget after allocating pixel buffer | `crates/renderer/src/wic.rs` | Implemented `decode_with_budget` validating `texture_layout(w, h, budget)` from header dimensions prior to buffer allocation + `ComApartmentGuard`. |
| Unconditional `2000ms` `WM_TIMER` polling forever in tray-idle mode | `apps/core/src/window.rs`, `engine.rs` | Installed `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` for foreground focus events and dynamically armed/killed `TIMER_ENV_CHECK_ID` via `WM_CORE_SYNC_TIMERS`. |
| Core working set stayed elevated (`17.33 MiB`) after dashboard closed | `crates/windows-integration/src/metrics.rs`, `apps/core/src/engine.rs` | Dropped `PdhGpuProbe` / DXGI state via `release_heavy_probes()` and trimmed pages via `EmptyWorkingSet`, lowering post-close core working set to **1.77 MiB**. |
| Widget overlay repainted every `allow_tick` regardless of unchanged text | `apps/core/src/overlay_host.rs` | Removed `allow_tick ||` force-draw condition; repaint strictly on content, geometry, or style delta. |
| Interactive desktop dragging & click-through updates missing on overlays | `crates/renderer/src/overlay.rs`, `apps/core/src/overlay_host.rs` | Added non-modal Win32 `WM_LBUTTONDOWN`/`WM_MOUSEMOVE`/`WM_LBUTTONUP` drag state, `set_click_through`, and persisted coordinate updates via `WM_CORE_APPLY_OVERLAY_MOVES`. |
| `PreviewTheme` mutated active config identically to `ApplyTheme` without revert | `crates/ipc/src/protocol.rs`, `apps/core/src/engine.rs`, `ThemeLibraryPage.tsx` | Added `PreviewTheme` baseline capture (`preview_baseline`) and `RevertPreview` IPC/UI flow + `EditTheme` metadata editor. |
| Partial failed theme switch could leak newly touched OS settings | `crates/theme-engine/src/journal.rs`, `apps/core/src/engine.rs` | Added `WindowsChangeJournal::rollback_added_since` + expected-value verification on `restore_all` so failed switches or external edits never leave or clobber settings. |
| Pipe server could spawn unbounded threads on burst connects; missing `FILE_FLAG_FIRST_PIPE_INSTANCE` | `crates/ipc/src/pipe_windows.rs` | Enforced `FILE_FLAG_FIRST_PIPE_INSTANCE`, synchronous bind channel, clean shutdown wakeup, and `MAX_CONCURRENT_IPC_WORKERS = 16`. |
| Archive/path handling edge cases & `TOKEN_USER` alignment | `crates/security/`, `crates/theme-engine/src/archive.rs` | Added `reject_link` (checking symlinks + `0x400` NTFS reparse points), `read_bounded`, `File::create_new` duplicate-alias prevention, streaming SHA-256 export, and aligned `TOKEN_USER` buffer. |
| Experimental `WorkerW` animated wallpaper only probed without host rendering | `apps/core/src/overlay_host.rs`, `crates/renderer/src/overlay.rs` | Wired opt-in `WorkerW` layered host behind `enable_experimental_features` with safe static fallback and battery/fullscreen suspension. |
| Incomplete dashboard forms for theme editing, multi-monitor, widgets, cursors, sounds, weather location | `apps/dashboard/src/pages/*` | Exposed all remaining config fields cleanly across `ThemeLibraryPage`, `ModulePages`, and `SettingsPage`, plus `prefers-reduced-motion` CSS support. |
| Uninstaller & NSIS script lacked graceful binary shutdown & Run key guards | `installer/theme68.nsi` | Updated process shutdown check, HKCU Run removal, and explicit uninstall file deletion. |

## 2. Items Remaining Out of Automated Verification Scope

- Compiling `installer/theme68.nsi` requires `makensis.exe` (NSIS 3.x), which is not installed in this environment.
- Visual verification of the system tray popup menu and desktop D2D overlay dragging requires an interactive Explorer desktop session.
