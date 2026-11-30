use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use theme68_common::{
    AppPaths, CapabilitySupport, EffectivePowerState, EngineStateSnapshot, PauseReason,
    PerformanceProfile, Result, Theme68Error, ThemeSummary, WindowsJournalSummary, APP_VERSION,
};
use theme68_configuration::{AppConfig, ConfigStore};
use theme68_ipc::{IpcCommand, IpcPayload, IpcRequest, IpcResponse};
use theme68_module_api::{set_module_enabled_in_config, ModuleContext, ModuleRegistry};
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

/// Core engine runtime state protected by a short-lived mutex.
pub struct CoreRuntime {
    pub paths: AppPaths,
    pub config_store: ConfigStore,
    pub config: AppConfig,
    pub metrics_collector: SystemMetricsCollector,
    pub capabilities: CapabilitySupport,
    pub module_registry: ModuleRegistry,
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
        let initial_metrics = metrics_collector.sample(None, 0);
        let capabilities = detect_capabilities(initial_metrics.gpu_name.is_some());
        let previous_non_gaming_profile = match outcome.config.performance.profile {
            PerformanceProfile::Gaming => PerformanceProfile::Balanced,
            other => other,
        };

        let mut rt = Self {
            paths,
            config_store,
            config: outcome.config,
            metrics_collector,
            capabilities,
            module_registry: ModuleRegistry::new(),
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

        rt.sync_modules();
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
    }

    pub fn evaluate_power_state_only(&self) -> EffectivePowerState {
        let mut effective_profile = self.config.performance.profile;
        let mut pause_reason = None;

        if self.user_paused {
            pause_reason = Some(PauseReason::UserRequested);
        } else if self.session_locked && self.config.performance.pause_on_session_lock {
            pause_reason = Some(PauseReason::SessionLocked);
        } else if self.display_off {
            pause_reason = Some(PauseReason::DisplayOff);
        } else if self.fullscreen_detected && self.config.performance.pause_on_fullscreen {
            pause_reason = Some(PauseReason::FullscreenApp);
            if self.config.performance.auto_gaming_mode {
                effective_profile = PerformanceProfile::Gaming;
            }
        } else if effective_profile == PerformanceProfile::Gaming {
            pause_reason = Some(PauseReason::GamingMode);
        }

        let effective_fps_cap = match effective_profile {
            PerformanceProfile::Eco => self.config.performance.eco_fps_cap,
            PerformanceProfile::Balanced => self.config.performance.balanced_fps_cap,
            PerformanceProfile::Ultra => self.config.performance.ultra_fps_cap,
            PerformanceProfile::Gaming => 0,
        };

        EffectivePowerState {
            configured_profile: self.config.performance.profile,
            effective_profile,
            animations_paused: pause_reason.is_some() || self.animations_paused,
            pause_reason,
            fullscreen_app_detected: self.fullscreen_detected,
            session_locked: self.session_locked,
            display_off: self.display_off,
            desktop_visible: !self.fullscreen_detected && !self.session_locked && !self.display_off,
            cpu_pressure: false,
            ram_pressure: false,
            effective_fps_cap,
        }
    }

    pub fn refresh_environment_and_metrics(&mut self) {
        if let Some(pid) = self.dashboard_pid {
            if !is_process_alive(pid) {
                info!("Dashboard process (PID {pid}) exited; core engine remains active.");
                self.dashboard_pid = None;
            }
        }

        let prev_paused = self.animations_paused;
        self.fullscreen_detected = is_foreground_fullscreen();
        let power = self.evaluate_power_state_only();
        self.animations_paused = power.animations_paused;

        if self.animations_paused && !prev_paused {
            let reason = power.pause_reason.unwrap_or(PauseReason::UserRequested);
            self.module_registry.pause_all(reason);
        } else if !self.animations_paused && prev_paused {
            let ctx = self.module_context();
            self.module_registry.resume_all(&ctx, &self.config);
        }
    }

    pub fn snapshot(&mut self) -> EngineStateSnapshot {
        if let Some(pid) = self.dashboard_pid {
            if !is_process_alive(pid) {
                self.dashboard_pid = None;
            }
        }
        let metrics = self.metrics_collector.sample(self.dashboard_pid, 0);
        let mut power_state = self.evaluate_power_state_only();
        power_state.cpu_pressure =
            metrics.cpu_usage_percent >= self.config.performance.cpu_pressure_threshold;
        power_state.ram_pressure =
            metrics.ram_usage_percent >= self.config.performance.ram_pressure_threshold;
        if metrics.battery_saver
            && self.config.performance.pause_on_battery_saver
            && power_state.pause_reason.is_none()
        {
            power_state.animations_paused = true;
            power_state.pause_reason = Some(PauseReason::BatterySaver);
        } else if metrics.on_ac_power == Some(false)
            && self.config.performance.auto_eco_on_battery
            && power_state.effective_profile == PerformanceProfile::Ultra
        {
            power_state.effective_profile = PerformanceProfile::Eco;
            power_state.effective_fps_cap = self.config.performance.eco_fps_cap;
        }

        let startup_enabled =
            is_startup_enabled().unwrap_or(self.config.general.start_with_windows);
        let themes = self.list_themes();
        let active_theme_name = self
            .config
            .general
            .active_theme_id
            .as_ref()
            .and_then(|id| themes.iter().find(|t| &t.id == id).map(|t| t.name.clone()));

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
            journal: WindowsJournalSummary {
                tracked_entries: 0,
                last_modified_unix_ms: Some(
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0),
                ),
                has_restore_point: self.paths.journal_file().exists(),
            },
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
        // Phase 2 expands this via `theme68-theme-engine`.
        Vec::new()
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
        Ok(())
    }

    fn resolve_dashboard_executable(&self) -> Option<PathBuf> {
        let sibling = self.paths.ui_executable();
        if sibling.exists() {
            return Some(sibling);
        }
        // Workspace development fallback: look relative to executable ancestors.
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

    pub fn shutdown(&mut self) {
        info!("Shutting down theme68-core modules.");
        self.module_registry.unload_all();
    }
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
        TrayAction::TogglePerformanceMode => {
            let next = if rt.config.performance.profile == PerformanceProfile::Eco {
                PerformanceProfile::Balanced
            } else {
                PerformanceProfile::Eco
            };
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
            rt.config.general.active_theme_id = None;
            let _ = rt.config_store.save(&rt.config);
            rt.post_refresh_tray();
        }
        TrayAction::SwitchTheme(theme_id) => {
            info!("Quick theme switch requested: {theme_id}");
            rt.config.general.active_theme_id = Some(theme_id);
            let _ = rt.config_store.save(&rt.config);
            rt.post_refresh_tray();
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
            if let Some(pid) = rt.dashboard_pid {
                if !is_process_alive(pid) {
                    rt.dashboard_pid = None;
                }
            }
            let dash_pid = rt.dashboard_pid;
            let metrics = rt.metrics_collector.sample(dash_pid, 0);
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
        IpcCommand::SetStartupEnabled { enabled } => match rt.set_startup(enabled) {
            Ok(()) => IpcResponse::success(req_id, IpcPayload::Ack),
            Err(err) => IpcResponse::err(req_id, err.to_string()),
        },
        IpcCommand::RestoreWindowsDefaults => {
            rt.config.general.active_theme_id = None;
            let _ = rt.config_store.save(&rt.config);
            rt.post_refresh_tray();
            IpcResponse::success(req_id, IpcPayload::Ack)
        }
        IpcCommand::RegisterDashboardPid { pid } => {
            rt.dashboard_pid = Some(pid);
            IpcResponse::success(req_id, IpcPayload::Ack)
        }
        IpcCommand::UnregisterDashboardPid { pid } => {
            if rt.dashboard_pid == Some(pid) {
                rt.dashboard_pid = None;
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
        _ => IpcResponse::err(
            req_id,
            "command will be enabled in upcoming theme-engine/module phase",
        ),
    }
}
