use crate::overlay_host::{OverlayDesiredState, OverlayHostManager, OverlayPositionUpdate};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use theme68_common::{
    AppPaths, CapabilitySupport, EffectivePowerState, EngineStateSnapshot, ModuleId, PauseReason,
    PerformanceProfile, Result, Theme68Error, ThemeSummary, APP_VERSION,
};
use theme68_configuration::{AppConfig, ConfigStore, WallpaperMode};
use theme68_ipc::{IpcCommand, IpcPayload, IpcRequest, IpcResponse};
use theme68_mod_appearance::AppearanceModule;
use theme68_mod_companions::DesktopCompanionsModule;
use theme68_mod_cursor::CursorModule;
use theme68_mod_effects::DesktopEffectsModule;
use theme68_mod_sounds::SoundsModule;
use theme68_mod_taskbar::TaskbarModule;
use theme68_mod_wallpaper::WallpaperModule;
use theme68_mod_widgets::WidgetsModule;
use theme68_module_api::{set_module_enabled_in_config, ModuleContext, ModuleRegistry};
use theme68_performance::{EnvironmentSignals, PerformanceManager};
use theme68_theme_engine::{
    LiveWindowsBackend, ThemeLibrary, WindowsChangeJournal, WindowsSettingsBackend,
};
use theme68_tray::{TrayAction, TrayMenuState};
use theme68_windows_integration::{
    detect_capabilities, is_foreground_fullscreen, is_process_alive, is_startup_enabled,
    set_startup_enabled, spawn_detached_executable, SystemMetricsCollector,
};
use tracing::{error, info, warn};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP, WM_CLOSE};

pub const WM_CORE_REFRESH_TRAY: u32 = WM_APP + 201;
pub const WM_CORE_OPEN_DASHBOARD: u32 = WM_APP + 202;
pub const WM_CORE_SYNC_TIMERS: u32 = WM_APP + 204;

/// Core engine runtime state protected by a short-lived mutex.
pub struct CoreRuntime {
    pub paths: AppPaths,
    pub config_store: ConfigStore,
    pub config: AppConfig,
    pub metrics_collector: SystemMetricsCollector,
    pub capabilities: CapabilitySupport,
    pub module_registry: ModuleRegistry,
    pub performance_manager: PerformanceManager,
    pub last_power_state: EffectivePowerState,
    pub theme_library: ThemeLibrary,
    pub windows_backend: Arc<dyn WindowsSettingsBackend>,
    pub journal: Arc<Mutex<WindowsChangeJournal>>,
    pub preview_baseline: Option<(AppConfig, WindowsChangeJournal)>,
    pub overlay_host: OverlayHostManager,
    pub last_metrics: theme68_common::SystemMetrics,
    pub default_companion_sprite: Option<PathBuf>,
    pub animations_paused: bool,
    pub user_paused: bool,
    pub session_locked: bool,
    pub display_off: bool,
    pub fullscreen_detected: bool,
    pub previous_non_gaming_profile: PerformanceProfile,
    pub dashboard_pid: Option<u32>,
    pub pending_dashboard_route: Option<String>,
    pub started_at: Instant,
    pub last_error: Option<String>,
    pub main_hwnd: isize,
}

impl CoreRuntime {
    pub fn initialize(paths: AppPaths) -> Result<Self> {
        let config_store = ConfigStore::from_paths(&paths);
        let outcome = config_store.load()?;
        if let Some(warn_msg) = &outcome.warning {
            warn!("{warn_msg}");
        }

        let mut metrics_collector = SystemMetricsCollector::new();
        let (_cpu, _ram, _ac, _saver) = metrics_collector.sample_lightweight();
        let capabilities = detect_capabilities(true);
        let previous_non_gaming_profile = match outcome.config.performance.profile {
            PerformanceProfile::Gaming => PerformanceProfile::Balanced,
            other => other,
        };

        let journal_path = paths.journal_file();
        let journal = Arc::new(Mutex::new(WindowsChangeJournal::load(&journal_path)?));
        let windows_backend: Arc<dyn WindowsSettingsBackend> = Arc::new(LiveWindowsBackend);
        let theme_library = ThemeLibrary::new(&paths);

        let mut module_registry = ModuleRegistry::new();
        register_builtin_modules(
            &mut module_registry,
            Arc::clone(&windows_backend),
            Arc::clone(&journal),
            journal_path,
        );

        let default_companion_sprite = find_default_companion_sprite(&paths.exe_dir);
        let mut performance_manager = PerformanceManager::new();
        let last_power_state = performance_manager.evaluate(
            &outcome.config.performance,
            EnvironmentSignals {
                desktop_visible: true,
                ..Default::default()
            },
            Instant::now(),
        );
        let overlay_host = OverlayHostManager::new(OverlayDesiredState {
            config: outcome.config.clone(),
            metrics: theme68_common::SystemMetrics::default(),
            paused: last_power_state.animations_paused,
            effective_fps_cap: last_power_state.effective_fps_cap,
            default_companion_sprite: default_companion_sprite.clone(),
        });

        let rt = Self {
            paths,
            config_store,
            config: outcome.config,
            metrics_collector,
            capabilities,
            module_registry,
            performance_manager,
            last_power_state,
            theme_library,
            windows_backend,
            journal,
            preview_baseline: None,
            overlay_host,
            last_metrics: theme68_common::SystemMetrics::default(),
            default_companion_sprite,
            animations_paused: false,
            user_paused: false,
            session_locked: false,
            display_off: false,
            fullscreen_detected: false,
            previous_non_gaming_profile,
            dashboard_pid: None,
            pending_dashboard_route: None,
            started_at: Instant::now(),
            last_error: outcome.warning,
            main_hwnd: 0,
        };

        Ok(rt)
    }

    pub fn module_context(&self) -> ModuleContext {
        let power = self.evaluate_power_state_only();
        ModuleContext {
            paths: self.paths.clone(),
            experimental_allowed: self.config.general.enable_experimental_features,
            effective_fps_cap: power.effective_fps_cap,
        }
    }

    pub fn sync_modules(&mut self) {
        let ctx = self.module_context();
        self.module_registry.sync_with_config(&ctx, &self.config);
        self.sync_overlay_host();
        if self.dashboard_pid.is_none() && !crate::overlay_host::needs_overlay_host(&self.config) {
            self.metrics_collector.release_heavy_probes();
        }
        self.post_sync_timers();
    }

    pub fn apply_pending_overlay_moves(&mut self) {
        let moves = self.overlay_host.take_pending_moves();
        if moves.is_empty() {
            return;
        }
        let mut changed = false;
        for mv in moves {
            match mv {
                OverlayPositionUpdate::WidgetMoved { id, x, y } => {
                    if let Some(w) = self
                        .config
                        .modules
                        .widgets
                        .items
                        .iter_mut()
                        .find(|w| w.id == id)
                    {
                        if w.x != x || w.y != y {
                            w.x = x;
                            w.y = y;
                            changed = true;
                        }
                    }
                }
                OverlayPositionUpdate::CompanionMoved { id, x, y } => {
                    if let Some(c) = self
                        .config
                        .modules
                        .desktop_companions
                        .characters
                        .iter_mut()
                        .find(|c| c.id == id)
                    {
                        if c.x != x || c.y != y {
                            c.x = x;
                            c.y = y;
                            changed = true;
                        }
                    }
                }
            }
        }
        if changed {
            let _ = self.config_store.save(&self.config);
            self.sync_overlay_host();
        }
    }

    pub fn needs_periodic_timer(&self) -> bool {
        self.dashboard_pid.is_some()
            || crate::overlay_host::needs_overlay_host(&self.config)
            || (self.config.modules.wallpaper.enabled
                && matches!(
                    self.config.modules.wallpaper.mode,
                    WallpaperMode::Slideshow | WallpaperMode::LightDarkAuto
                ))
            || self.fullscreen_detected
    }

    pub fn sync_overlay_host(&mut self) {
        let power = self.evaluate_power_state_only();
        self.overlay_host.sync(OverlayDesiredState {
            config: self.config.clone(),
            metrics: self.last_metrics.clone(),
            paused: power.animations_paused || self.animations_paused,
            effective_fps_cap: power.effective_fps_cap,
            default_companion_sprite: self.default_companion_sprite.clone(),
        });
    }

    pub fn evaluate_power_state_only(&self) -> EffectivePowerState {
        let mut s = self.last_power_state.clone();
        s.configured_profile = self.config.performance.profile;
        if self.user_paused {
            s.animations_paused = true;
            s.pause_reason = Some(PauseReason::UserRequested);
            s.effective_fps_cap = 0;
        }
        s
    }

    pub fn refresh_environment_and_metrics(&mut self) {
        self.apply_pending_overlay_moves();
        if let Some(pid) = self.dashboard_pid {
            if !is_process_alive(pid) {
                info!("Dashboard process (PID {pid}) exited; core engine remains active.");
                self.dashboard_pid = None;
                if !crate::overlay_host::needs_overlay_host(&self.config) {
                    self.metrics_collector.release_heavy_probes();
                }
            }
        }

        let prev_paused = self.animations_paused;
        self.fullscreen_detected = is_foreground_fullscreen();
        let (cpu_pct, ram_pct, on_ac, battery_saver) = self.metrics_collector.sample_lightweight();
        let signals = EnvironmentSignals {
            user_paused: self.user_paused,
            fullscreen_app: self.fullscreen_detected,
            battery_saver,
            on_ac_power: on_ac,
            display_off: self.display_off,
            session_locked: self.session_locked,
            desktop_visible: !self.fullscreen_detected && !self.session_locked && !self.display_off,
            cpu_usage_percent: cpu_pct,
            ram_usage_percent: ram_pct,
        };
        let power =
            self.performance_manager
                .evaluate(&self.config.performance, signals, Instant::now());
        self.last_power_state = power.clone();
        self.animations_paused = power.animations_paused;

        if self.animations_paused && !prev_paused {
            let reason = power.pause_reason.unwrap_or(PauseReason::UserRequested);
            self.module_registry.pause_all(reason);
        } else if !self.animations_paused && prev_paused {
            let ctx = self.module_context();
            self.module_registry.resume_all(&ctx, &self.config);
        }

        if crate::overlay_host::needs_overlay_host(&self.config) && !self.animations_paused {
            let renderer_bytes = self.overlay_host.cached_bytes();
            self.last_metrics = self
                .metrics_collector
                .sample(self.dashboard_pid, renderer_bytes);
        }
        if self.config.modules.wallpaper.enabled
            && matches!(
                self.config.modules.wallpaper.mode,
                WallpaperMode::Slideshow | WallpaperMode::LightDarkAuto
            )
            && !self.animations_paused
        {
            let ctx = self.module_context();
            self.module_registry.sync_with_config(&ctx, &self.config);
        }
        self.sync_overlay_host();
        self.post_sync_timers();
    }

    pub fn snapshot(&mut self) -> EngineStateSnapshot {
        if let Some(pid) = self.dashboard_pid {
            if !is_process_alive(pid) {
                self.dashboard_pid = None;
            }
        }
        let renderer_bytes = self.overlay_host.cached_bytes();
        let metrics = self
            .metrics_collector
            .sample(self.dashboard_pid, renderer_bytes);
        self.last_metrics = metrics.clone();
        self.capabilities.gpu_metrics_supported = metrics.gpu_name.is_some();

        let signals = EnvironmentSignals {
            user_paused: self.user_paused,
            fullscreen_app: self.fullscreen_detected,
            battery_saver: metrics.battery_saver,
            on_ac_power: metrics.on_ac_power,
            display_off: self.display_off,
            session_locked: self.session_locked,
            desktop_visible: !self.fullscreen_detected && !self.session_locked && !self.display_off,
            cpu_usage_percent: metrics.cpu_usage_percent,
            ram_usage_percent: metrics.ram_usage_percent,
        };
        let power_state =
            self.performance_manager
                .evaluate(&self.config.performance, signals, Instant::now());
        self.last_power_state = power_state.clone();

        let startup_enabled =
            is_startup_enabled().unwrap_or(self.config.general.start_with_windows);
        let themes = self.list_themes();
        let active_theme_name = self
            .config
            .general
            .active_theme_id
            .as_ref()
            .and_then(|id| themes.iter().find(|t| &t.id == id).map(|t| t.name.clone()));

        let journal_summary = self.journal.lock().unwrap().summary();

        EngineStateSnapshot {
            core_version: APP_VERSION.to_string(),
            core_pid: std::process::id(),
            uptime_seconds: self.started_at.elapsed().as_secs(),
            active_theme_id: self.config.general.active_theme_id.clone(),
            active_theme_name,
            animations_paused: power_state.animations_paused,
            startup_enabled,
            dashboard_running: self.dashboard_pid.is_some(),
            power_state,
            metrics,
            modules: self.module_registry.statuses(),
            themes,
            capabilities: self.capabilities.clone(),
            journal: journal_summary,
            last_error: self.last_error.clone(),
        }
    }

    pub fn tray_menu_state(&self) -> TrayMenuState {
        let themes = self.list_themes();
        let active_theme_name = self
            .config
            .general
            .active_theme_id
            .as_ref()
            .and_then(|id| themes.iter().find(|t| &t.id == id).map(|t| t.name.clone()));
        let startup_enabled =
            is_startup_enabled().unwrap_or(self.config.general.start_with_windows);
        TrayMenuState {
            active_theme_id: self.config.general.active_theme_id.clone(),
            active_theme_name,
            profile: self.config.performance.profile,
            animations_paused: self.animations_paused || self.user_paused,
            startup_enabled,
            themes,
        }
    }

    pub fn tray_tooltip(&self) -> String {
        let state = if self.animations_paused || self.user_paused {
            "Paused"
        } else {
            "Active"
        };
        format!(
            "theme68 — {} ({})",
            self.config.performance.profile.display_name(),
            state
        )
    }

    pub fn list_themes(&self) -> Vec<ThemeSummary> {
        self.theme_library
            .list_themes(self.config.general.active_theme_id.as_deref())
    }

    pub fn apply_theme_atomic(&mut self, theme_id: &str) -> Result<()> {
        self.apply_theme_inner(theme_id, true)?;
        self.preview_baseline = None;
        Ok(())
    }

    pub fn preview_theme(&mut self, theme_id: &str) -> Result<()> {
        let had_baseline = self.preview_baseline.is_some();
        if !had_baseline {
            let baseline_journal = self.journal.lock().unwrap().clone();
            self.preview_baseline = Some((self.config.clone(), baseline_journal));
        }
        if let Err(err) = self.apply_theme_inner(theme_id, false) {
            if !had_baseline {
                self.preview_baseline = None;
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn revert_preview(&mut self) -> Result<()> {
        let Some((baseline_cfg, baseline_journal)) = self.preview_baseline.take() else {
            return Ok(());
        };
        let jpath = self.paths.journal_file();
        self.journal.lock().unwrap().rollback_added_since(
            &baseline_journal,
            self.windows_backend.as_ref(),
            &jpath,
        )?;
        self.config = baseline_cfg;
        self.sync_modules();
        self.config_store.save(&self.config)?;
        self.last_error = None;
        self.post_refresh_tray();
        Ok(())
    }

    fn apply_theme_inner(&mut self, theme_id: &str, persist: bool) -> Result<()> {
        let prev_config = self.config.clone();
        let before_journal = self.journal.lock().unwrap().clone();
        let (next_config, _manifest) = self
            .theme_library
            .prepare_config_for_theme(theme_id, &self.config)?;

        self.config = next_config;
        self.sync_modules();

        // Check if any enabled non-experimental module failed during atomic apply.
        let critical_err = self
            .module_registry
            .statuses()
            .into_iter()
            .find(|s| s.enabled && !s.experimental && s.last_error.is_some())
            .and_then(|s| s.last_error.map(|e| format!("{}: {e}", s.name)));

        if let Some(err_msg) = critical_err {
            warn!("Theme switch '{theme_id}' failed ({err_msg}); rolling back.");
            let jpath = self.paths.journal_file();
            if let Err(rb_err) = self.journal.lock().unwrap().rollback_added_since(
                &before_journal,
                self.windows_backend.as_ref(),
                &jpath,
            ) {
                warn!("Journal partial rollback warning during failed theme switch: {rb_err}");
            }
            self.config = prev_config;
            self.sync_modules();
            self.last_error = Some(err_msg.clone());
            return Err(Theme68Error::Theme(err_msg));
        }

        if persist {
            self.config_store.save(&self.config)?;
        }
        self.last_error = None;
        self.post_refresh_tray();
        Ok(())
    }

    pub fn restore_windows_defaults(&mut self) -> Result<()> {
        let jpath = self.paths.journal_file();
        {
            let mut j = self.journal.lock().unwrap();
            j.restore_all(self.windows_backend.as_ref(), &jpath)?;
        }
        self.config.general.active_theme_id = None;
        for id in ModuleId::ALL {
            set_module_enabled_in_config(id, &mut self.config, false);
        }
        self.config_store.save(&self.config)?;
        self.sync_modules();
        self.last_error = None;
        self.post_refresh_tray();
        Ok(())
    }

    pub fn set_profile(&mut self, profile: PerformanceProfile) -> Result<()> {
        if profile != PerformanceProfile::Gaming {
            self.previous_non_gaming_profile = profile;
        }
        self.config.performance.profile = profile;
        self.config_store.save(&self.config)?;
        self.refresh_environment_and_metrics();
        self.post_refresh_tray();
        Ok(())
    }

    pub fn set_startup(&mut self, enabled: bool) -> Result<()> {
        let core_exe = std::env::current_exe().unwrap_or_else(|_| self.paths.core_executable());
        set_startup_enabled(
            enabled,
            &core_exe,
            self.config.general.launch_dashboard_on_startup,
        )?;
        self.config.general.start_with_windows = enabled;
        self.config_store.save(&self.config)?;
        self.post_refresh_tray();
        Ok(())
    }

    pub fn launch_or_focus_dashboard(&mut self, route: Option<String>) -> Result<()> {
        if let Some(pid) = self.dashboard_pid {
            if is_process_alive(pid) {
                info!("Dashboard already active (PID {pid})");
                return Ok(());
            }
            self.dashboard_pid = None;
        }

        let ui_exe = self.resolve_dashboard_executable().ok_or_else(|| {
            Theme68Error::NotFound(
                "theme68-ui.exe could not be found next to theme68-core.exe".to_string(),
            )
        })?;

        let mut args: Vec<&str> = Vec::new();
        let route_val;
        if let Some(r) = route {
            route_val = r;
            args.push("--route");
            args.push(&route_val);
        }

        let pid = spawn_detached_executable(&ui_exe, &args)?;
        info!(
            "Launched theme68-ui.exe (PID {pid}) from {}",
            ui_exe.display()
        );
        self.dashboard_pid = Some(pid);
        self.post_sync_timers();
        Ok(())
    }

    fn resolve_dashboard_executable(&self) -> Option<PathBuf> {
        let sibling = self.paths.ui_executable();
        if sibling.exists() {
            return Some(sibling);
        }
        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().take(4) {
                for profile in ["debug", "release"] {
                    let candidate = ancestor
                        .join("apps")
                        .join("dashboard")
                        .join("src-tauri")
                        .join("target")
                        .join(profile)
                        .join(theme68_common::UI_EXE_NAME);
                    if candidate.exists() {
                        return Some(candidate);
                    }
                }
            }
        }
        None
    }

    pub fn post_refresh_tray(&self) {
        if self.main_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.main_hwnd as *mut core::ffi::c_void)),
                    WM_CORE_REFRESH_TRAY,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn post_open_dashboard(&mut self, route: Option<String>) {
        self.pending_dashboard_route = route;
        if self.main_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.main_hwnd as *mut core::ffi::c_void)),
                    WM_CORE_OPEN_DASHBOARD,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn post_shutdown(&self) {
        if self.main_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.main_hwnd as *mut core::ffi::c_void)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn post_sync_timers(&self) {
        if self.main_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.main_hwnd as *mut core::ffi::c_void)),
                    WM_CORE_SYNC_TIMERS,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn shutdown(&mut self) {
        info!("Shutting down theme68-core modules.");
        self.overlay_host.stop();
        self.module_registry.unload_all();
    }
}

fn find_default_companion_sprite(exe_dir: &Path) -> Option<PathBuf> {
    for ancestor in exe_dir.ancestors().take(5) {
        let candidate = ancestor
            .join("assets")
            .join("characters")
            .join("pixel-fox.png");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

fn register_builtin_modules(
    registry: &mut ModuleRegistry,
    backend: Arc<dyn WindowsSettingsBackend>,
    journal: Arc<Mutex<WindowsChangeJournal>>,
    journal_path: PathBuf,
) {
    {
        let b = Arc::clone(&backend);
        let j = Arc::clone(&journal);
        let jp = journal_path.clone();
        registry.register(
            ModuleId::Wallpaper,
            "Wallpaper Engine",
            "Static, slideshow, light/dark, and multi-monitor wallpaper management",
            false,
            move || {
                Box::new(WallpaperModule::new(
                    Arc::clone(&b),
                    Arc::clone(&j),
                    jp.clone(),
                ))
            },
        );
    }
    {
        let b = Arc::clone(&backend);
        let j = Arc::clone(&journal);
        let jp = journal_path.clone();
        registry.register(
            ModuleId::Appearance,
            "Windows Appearance",
            "Light/dark modes, accent color, transparency, and desktop icons",
            false,
            move || {
                Box::new(AppearanceModule::new(
                    Arc::clone(&b),
                    Arc::clone(&j),
                    jp.clone(),
                ))
            },
        );
    }
    {
        let b = Arc::clone(&backend);
        let j = Arc::clone(&journal);
        let jp = journal_path.clone();
        registry.register(
            ModuleId::Taskbar,
            "Taskbar Customization",
            "Supported taskbar transparency and accent preferences",
            false,
            move || {
                Box::new(TaskbarModule::new(
                    Arc::clone(&b),
                    Arc::clone(&j),
                    jp.clone(),
                ))
            },
        );
    }
    {
        let b = Arc::clone(&backend);
        let j = Arc::clone(&journal);
        let jp = journal_path.clone();
        registry.register(
            ModuleId::Cursor,
            "Cursor Packs",
            "Validated .cur/.ani cursor role mappings",
            false,
            move || {
                Box::new(CursorModule::new(
                    Arc::clone(&b),
                    Arc::clone(&j),
                    jp.clone(),
                ))
            },
        );
    }
    {
        let b = Arc::clone(&backend);
        let j = Arc::clone(&journal);
        let jp = journal_path;
        registry.register(
            ModuleId::Sounds,
            "System Sounds",
            "Validated WAV sound schemes and preview",
            false,
            move || {
                Box::new(SoundsModule::new(
                    Arc::clone(&b),
                    Arc::clone(&j),
                    jp.clone(),
                ))
            },
        );
    }
    registry.register(
        ModuleId::DesktopCompanions,
        "Desktop Companions",
        "Interactive animated desktop characters with state machines and FPS limits",
        false,
        || Box::new(DesktopCompanionsModule::new()),
    );
    registry.register(
        ModuleId::Widgets,
        "Desktop Widgets",
        "Lightweight clock, date, calendar, system stats, and custom text overlays",
        false,
        || Box::new(WidgetsModule::new()),
    );
    registry.register(
        ModuleId::DesktopEffects,
        "Desktop Effects",
        "Configurable mouse particles, cursor trails, and ambient desktop effects",
        false,
        || Box::new(DesktopEffectsModule::new()),
    );
}

pub fn handle_tray_action(runtime: &Arc<Mutex<CoreRuntime>>, action: TrayAction) -> bool {
    let mut rt = runtime.lock().unwrap();
    match action {
        TrayAction::OpenDashboard => {
            if let Err(err) = rt.launch_or_focus_dashboard(None) {
                error!("Failed launching dashboard: {err}");
                rt.last_error = Some(err.to_string());
            }
        }
        TrayAction::OpenSettings => {
            if let Err(err) = rt.launch_or_focus_dashboard(Some("/settings".to_string())) {
                error!("Failed launching settings: {err}");
                rt.last_error = Some(err.to_string());
            }
        }
        TrayAction::PauseAnimations => {
            rt.user_paused = true;
            rt.refresh_environment_and_metrics();
            rt.post_refresh_tray();
        }
        TrayAction::ResumeAnimations => {
            rt.user_paused = false;
            rt.refresh_environment_and_metrics();
            rt.post_refresh_tray();
        }
        TrayAction::SetProfile(next) => {
            if let Err(err) = rt.set_profile(next) {
                rt.last_error = Some(err.to_string());
            }
        }
        TrayAction::ToggleGamingMode => {
            let next = if rt.config.performance.profile == PerformanceProfile::Gaming {
                rt.previous_non_gaming_profile
            } else {
                PerformanceProfile::Gaming
            };
            if let Err(err) = rt.set_profile(next) {
                rt.last_error = Some(err.to_string());
            }
        }
        TrayAction::ToggleStartWithWindows => {
            let next = !is_startup_enabled().unwrap_or(rt.config.general.start_with_windows);
            if let Err(err) = rt.set_startup(next) {
                rt.last_error = Some(err.to_string());
            }
        }
        TrayAction::RestoreDefaultWindowsAppearance => {
            info!("Restore default Windows appearance requested from tray.");
            if let Err(err) = rt.restore_windows_defaults() {
                rt.last_error = Some(err.to_string());
            }
        }
        TrayAction::SwitchTheme(theme_id) => {
            info!("Quick theme switch requested: {theme_id}");
            if let Err(err) = rt.apply_theme_atomic(&theme_id) {
                error!("Theme switch failed: {err}");
            }
        }
        TrayAction::ExitApp => {
            return true;
        }
    }
    false
}

pub fn handle_ipc_request(runtime: &Arc<Mutex<CoreRuntime>>, req: IpcRequest) -> IpcResponse {
    let mut rt = runtime.lock().unwrap();
    let req_id = req.request_id;
    match req.command {
        IpcCommand::Ping => IpcResponse::success(
            req_id,
            IpcPayload::Pong {
                core_pid: std::process::id(),
                core_version: APP_VERSION.to_string(),
            },
        ),
        IpcCommand::GetSnapshot => {
            let snap = rt.snapshot();
            IpcResponse::success(
                req_id,
                IpcPayload::Snapshot {
                    snapshot: Box::new(snap),
                },
            )
        }
        IpcCommand::GetMetrics => {
            let dash_pid = rt.dashboard_pid;
            let r_bytes = rt.overlay_host.cached_bytes();
            let metrics = rt.metrics_collector.sample(dash_pid, r_bytes);
            IpcResponse::success(req_id, IpcPayload::Metrics { metrics })
        }
        IpcCommand::GetConfig => IpcResponse::success(
            req_id,
            IpcPayload::Config {
                config: Box::new(rt.config.clone()),
            },
        ),
        IpcCommand::UpdateConfig { mut config } => {
            config.sanitize();
            match rt.config_store.save(&config) {
                Ok(()) => {
                    rt.preview_baseline = None;
                    rt.config = *config;
                    rt.sync_modules();
                    rt.refresh_environment_and_metrics();
                    rt.post_refresh_tray();
                    IpcResponse::success(req_id, IpcPayload::Ack)
                }
                Err(err) => IpcResponse::err(req_id, err.to_string()),
            }
        }
        IpcCommand::SetPerformanceProfile { profile } => match rt.set_profile(profile) {
            Ok(()) => IpcResponse::success(req_id, IpcPayload::Ack),
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::SetModuleEnabled { module, enabled } => {
            set_module_enabled_in_config(module, &mut rt.config, enabled);
            match rt.config_store.save(&rt.config) {
                Ok(()) => {
                    rt.sync_modules();
                    rt.post_refresh_tray();
                    IpcResponse::success(req_id, IpcPayload::Ack)
                }
                Err(err) => IpcResponse::err(req_id, err.to_string()),
            }
        }
        IpcCommand::PauseAnimations => {
            rt.user_paused = true;
            rt.refresh_environment_and_metrics();
            rt.post_refresh_tray();
            IpcResponse::success(req_id, IpcPayload::Ack)
        }
        IpcCommand::ResumeAnimations => {
            rt.user_paused = false;
            rt.refresh_environment_and_metrics();
            rt.post_refresh_tray();
            IpcResponse::success(req_id, IpcPayload::Ack)
        }
        IpcCommand::ListThemes => IpcResponse::success(
            req_id,
            IpcPayload::Themes {
                themes: rt.list_themes(),
            },
        ),
        IpcCommand::ApplyTheme { theme_id } => match rt.apply_theme_atomic(&theme_id) {
            Ok(()) => IpcResponse::success(req_id, IpcPayload::Ack),
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::PreviewTheme { theme_id } => match rt.preview_theme(&theme_id) {
            Ok(()) => IpcResponse::success(req_id, IpcPayload::Ack),
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::RevertPreview => match rt.revert_preview() {
            Ok(()) => IpcResponse::success(req_id, IpcPayload::Ack),
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::EditTheme {
            theme_id,
            name,
            author,
            description,
        } => match rt
            .theme_library
            .edit_theme(&theme_id, &name, &author, &description)
        {
            Ok(manifest) => {
                let summary = ThemeSummary {
                    is_active: rt.config.general.active_theme_id.as_deref()
                        == Some(manifest.id.as_str()),
                    id: manifest.id,
                    name: manifest.name,
                    author: manifest.author,
                    description: manifest.description,
                    version: manifest.version,
                    schema_version: manifest.schema_version,
                    preview_image_path: manifest.preview_image,
                    enabled_modules: manifest.enabled_modules,
                    performance_profile: manifest.performance_profile,
                    built_in: false,
                };
                rt.post_refresh_tray();
                IpcResponse::success(req_id, IpcPayload::ThemeSummary { theme: summary })
            }
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::ImportTheme { archive_path } => {
            match rt.theme_library.import_archive(Path::new(&archive_path)) {
                Ok(manifest) => {
                    let summary = ThemeSummary {
                        id: manifest.id.clone(),
                        name: manifest.name,
                        author: manifest.author,
                        description: manifest.description,
                        version: manifest.version,
                        schema_version: manifest.schema_version,
                        preview_image_path: manifest.preview_image,
                        enabled_modules: manifest.enabled_modules,
                        performance_profile: manifest.performance_profile,
                        is_active: rt.config.general.active_theme_id.as_deref()
                            == Some(manifest.id.as_str()),
                        built_in: false,
                    };
                    rt.post_refresh_tray();
                    IpcResponse::success(req_id, IpcPayload::ThemeSummary { theme: summary })
                }
                Err(err) => IpcResponse::err(req_id, err.to_string()),
            }
        }
        IpcCommand::ExportTheme {
            theme_id,
            destination_path,
        } => match rt
            .theme_library
            .export_archive(&theme_id, Path::new(&destination_path))
        {
            Ok(()) => IpcResponse::success(req_id, IpcPayload::Ack),
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::CreateThemeFromCurrent {
            theme_id,
            name,
            author,
            description,
        } => match rt.theme_library.create_from_config(
            &theme_id,
            &name,
            &author,
            &description,
            &rt.config,
        ) {
            Ok(manifest) => {
                let summary = ThemeSummary {
                    id: manifest.id,
                    name: manifest.name,
                    author: manifest.author,
                    description: manifest.description,
                    version: manifest.version,
                    schema_version: manifest.schema_version,
                    preview_image_path: manifest.preview_image,
                    enabled_modules: manifest.enabled_modules,
                    performance_profile: manifest.performance_profile,
                    is_active: false,
                    built_in: false,
                };
                rt.post_refresh_tray();
                IpcResponse::success(req_id, IpcPayload::ThemeSummary { theme: summary })
            }
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::DuplicateTheme {
            source_theme_id,
            new_theme_id,
            new_name,
        } => match rt
            .theme_library
            .duplicate_theme(&source_theme_id, &new_theme_id, &new_name)
        {
            Ok(manifest) => {
                let summary = ThemeSummary {
                    id: manifest.id,
                    name: manifest.name,
                    author: manifest.author,
                    description: manifest.description,
                    version: manifest.version,
                    schema_version: manifest.schema_version,
                    preview_image_path: manifest.preview_image,
                    enabled_modules: manifest.enabled_modules,
                    performance_profile: manifest.performance_profile,
                    is_active: false,
                    built_in: false,
                };
                rt.post_refresh_tray();
                IpcResponse::success(req_id, IpcPayload::ThemeSummary { theme: summary })
            }
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::DeleteTheme { theme_id } => match rt.theme_library.delete_theme(&theme_id) {
            Ok(()) => {
                if rt.config.general.active_theme_id.as_deref() == Some(theme_id.as_str()) {
                    rt.config.general.active_theme_id = None;
                    let _ = rt.config_store.save(&rt.config);
                }
                rt.post_refresh_tray();
                IpcResponse::success(req_id, IpcPayload::Ack)
            }
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::RestoreWindowsDefaults => match rt.restore_windows_defaults() {
            Ok(()) => IpcResponse::success(req_id, IpcPayload::Ack),
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::SetStartupEnabled { enabled } => match rt.set_startup(enabled) {
            Ok(()) => IpcResponse::success(req_id, IpcPayload::Ack),
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::PreviewSound { wav_path } => {
            match SoundsModule::preview_wav(Path::new(&wav_path)) {
                Ok(()) => IpcResponse::success(req_id, IpcPayload::Ack),
                Err(err) => IpcResponse::err(req_id, err.to_string()),
            }
        }
        IpcCommand::RegisterDashboardPid { pid } => {
            rt.dashboard_pid = Some(pid);
            rt.post_sync_timers();
            IpcResponse::success(req_id, IpcPayload::Ack)
        }
        IpcCommand::UnregisterDashboardPid { pid } => {
            if rt.dashboard_pid == Some(pid) {
                rt.dashboard_pid = None;
                if !crate::overlay_host::needs_overlay_host(&rt.config) {
                    rt.metrics_collector.release_heavy_probes();
                }
                rt.post_sync_timers();
            }
            IpcResponse::success(req_id, IpcPayload::Ack)
        }
        IpcCommand::OpenDashboard { route } => {
            rt.post_open_dashboard(route);
            IpcResponse::success(req_id, IpcPayload::Ack)
        }
        IpcCommand::ShutdownCore => {
            rt.post_shutdown();
            IpcResponse::success(req_id, IpcPayload::Ack)
        }
    }
}
