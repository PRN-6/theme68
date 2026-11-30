# theme68 User Guide

**Your Windows. Your Style. Zero Bloat.**

## 1. Launching & System Tray Basics

- **Start in tray only**: Run `theme68-core.exe` (zero taskbar window; icon sits in the Windows system tray).
- **Start and open dashboard**: Run `theme68-core.exe --open-dashboard` (or double-click / choose **Open Dashboard** from the tray icon context menu).
- **Close dashboard anytime**: Closing `theme68-ui.exe` exits WebView2 completely while your enabled customizations continue running in `theme68-core.exe`.
- **Emergency Windows restore**: Run `theme68-core.exe --restore-defaults-and-exit` or choose **Restore Windows Appearance** from the tray menu / **Settings** page to revert OS registry/wallpaper/cursor/sound changes tracked by `WindowsChangeJournal`.

### Tray Context Menu Actions
- **Open Dashboard** / **Settings**
- **Pause / Resume Animations**
- **Performance Profiles**: **Enable Eco Mode** (`<=15 FPS`), **Enable Balanced Mode** (`<=30 FPS`), **Enable Ultra Mode** (`<=60 FPS`), **Enable Gaming Mode** (`0 FPS` full suspension)
- **Quick Theme Switcher** submenu (built-in & user `.theme68` packs)
- **Start With Windows** (HKCU per-user Run key toggle; no UAC needed)
- **Restore Windows Appearance** & **Exit**

## 2. Managing Theme Packs (`Theme Library`)

- **Preview safely**: Click **Preview** on any pack to try it live without overwriting your saved configuration. Use **Apply Previewed Theme** to commit or **Revert Preview** to undo completely.
- **Customize a pack**: Built-in themes (`nord-midnight`, `solar-daylight`, `cyber-slate`) cannot be overwritten directly — click **Duplicate** to clone one into your personal folder, then use **Edit** to rename or update author/description metadata.
- **Create, Import & Export**: Save your active customization state into a new theme, import `.theme68` ZIP archives from disk, or export packs with SHA-256 verified assets.

## 3. Customizing Desktop Modules

- **Wallpapers**: Choose **Static**, **Slideshow** (list image paths + interval), **Light / Dark Auto**, or **Per-Monitor** overrides. **Animated Host (Experimental)** uses Windows `WorkerW` when `Enable experimental Windows integrations` is turned on in Settings and automatically falls back to static wallpaper on unsupported sessions or battery power.
- **Desktop Widgets & Companions**:
  - Enable non-click-through overlays (`Click-through` unchecked) to **drag widgets or companions directly on your desktop** with mouse left-drag; widget positions snap to the configured grid size and save automatically on drop.
  - Clicking an interactive Desktop Companion gives it a playful burst (`Running` animation); proximity cursor interaction can be toggled per character.
  - Note: The `Weather` widget operates offline unless you opt in under **Settings -> Allow optional Weather widget network lookups** and enter your `Weather Location Label`.
- **Taskbar, Cursors, Sounds & Desktop Effects**:
  - **Taskbar** configures native Windows `EnableTransparency` and `ColorPrevalence` without Explorer injection.
  - **Cursors** configures `.cur`/`.ani` roles (`Arrow`, `Hand`, `IBeam`, `Wait`, `AppStarting`, `Crosshair`, `SizeAll`), trail hints, and includes a hover preview pad.
  - **Sounds** maps `.wav` files per Windows event with direct `PlaySoundW` preview.
  - **Desktop Effects** renders bounded particle overlays (`Mouse Particles`, `Cursor Trails`, `Ambient Dust`, `Seasonal Snow`, `Seasonal Sakura`) capped at `4..240` particles and auto-paused on battery/fullscreen/gaming.
