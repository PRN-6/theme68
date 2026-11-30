use serde::{Deserialize, Serialize};

/// Performance profiles managed by the core engine and performance subsystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceProfile {
    Eco,
    #[default]
    Balanced,
    Ultra,
    Gaming,
}

impl PerformanceProfile {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Eco => "Eco",
            Self::Balanced => "Balanced",
            Self::Ultra => "Ultra",
            Self::Gaming => "Gaming",
        }
    }

    pub fn default_fps_cap(self) -> u32 {
        match self {
            Self::Eco => 15,
            Self::Balanced => 30,
            Self::Ultra => 60,
            Self::Gaming => 0,
        }
    }
}

/// Identifiers for all eight customization modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModuleId {
    Wallpaper,
    DesktopCompanions,
    Widgets,
    Taskbar,
    Cursor,
    Sounds,
    DesktopEffects,
    Appearance,
}

impl ModuleId {
    pub const ALL: [ModuleId; 8] = [
        Self::Wallpaper,
        Self::DesktopCompanions,
        Self::Widgets,
        Self::Taskbar,
        Self::Cursor,
        Self::Sounds,
        Self::DesktopEffects,
        Self::Appearance,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wallpaper => "wallpaper",
            Self::DesktopCompanions => "desktop_companions",
            Self::Widgets => "widgets",
            Self::Taskbar => "taskbar",
            Self::Cursor => "cursor",
            Self::Sounds => "sounds",
            Self::DesktopEffects => "desktop_effects",
            Self::Appearance => "appearance",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Wallpaper => "Wallpaper Engine",
            Self::DesktopCompanions => "Desktop Companions",
            Self::Widgets => "Desktop Widgets",
            Self::Taskbar => "Taskbar Customization",
            Self::Cursor => "Cursor Packs",
            Self::Sounds => "System Sounds",
            Self::DesktopEffects => "Desktop Effects",
            Self::Appearance => "Windows Appearance",
        }
    }
}

/// Runtime lifecycle state for a customization module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModuleRunState {
    #[default]
    Unloaded,
    Loaded,
    Active,
    Paused,
    Suspended,
    Error,
}

/// Reason why animations or modules are paused or suspended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseReason {
    UserRequested,
    GamingMode,
    FullscreenApp,
    BatterySaver,
    SessionLocked,
    DisplayOff,
    SystemLoad,
}

/// Status summary for an individual module.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleStatus {
    pub id: ModuleId,
    pub name: String,
    pub enabled: bool,
    pub state: ModuleRunState,
    pub experimental: bool,
    pub description: String,
    pub active_fps: u32,
    pub memory_bytes: u64,
    pub last_error: Option<String>,
}

/// Logical storage volume snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageVolumeInfo {
    pub mount_point: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

/// Real system and application resource metrics.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SystemMetrics {
    pub cpu_usage_percent: f32,
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub ram_usage_percent: f32,
    pub gpu_usage_percent: Option<f32>,
    pub gpu_name: Option<String>,
    pub battery_percent: Option<u8>,
    pub on_ac_power: Option<bool>,
    pub battery_saver: bool,
    pub network_rx_kbps: f64,
    pub network_tx_kbps: f64,
    pub storage_volumes: Vec<StorageVolumeInfo>,
    pub core_working_set_bytes: u64,
    pub dashboard_working_set_bytes: Option<u64>,
    pub renderer_working_set_bytes: u64,
    pub measured_at_unix_ms: u64,
}

/// Effective runtime power/visibility state evaluated by the performance manager.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EffectivePowerState {
    pub configured_profile: PerformanceProfile,
    pub effective_profile: PerformanceProfile,
    pub animations_paused: bool,
    pub pause_reason: Option<PauseReason>,
    pub fullscreen_app_detected: bool,
    pub session_locked: bool,
    pub display_off: bool,
    pub desktop_visible: bool,
    pub cpu_pressure: bool,
    pub ram_pressure: bool,
    pub effective_fps_cap: u32,
}

/// Summary metadata for an installed theme pack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeSummary {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub version: String,
    pub schema_version: u32,
    pub preview_image_path: Option<String>,
    pub enabled_modules: Vec<ModuleId>,
    pub performance_profile: PerformanceProfile,
    pub is_active: bool,
    pub built_in: bool,
}

/// Summary of Windows OS compatibility & feature detection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilitySupport {
    pub os_name: String,
    pub os_build: u32,
    pub dark_mode_supported: bool,
    pub accent_color_supported: bool,
    pub desktop_wallpaper_com_supported: bool,
    pub animated_wallpaper_experimental_available: bool,
    pub taskbar_transparency_supported: bool,
    pub taskbar_blur_experimental_supported: bool,
    pub gpu_metrics_supported: bool,
}

/// Summary of backed-up Windows settings tracked in the restoration journal.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WindowsJournalSummary {
    pub tracked_entries: usize,
    pub last_modified_unix_ms: Option<u64>,
    pub has_restore_point: bool,
}

/// Complete live state snapshot returned by `theme68-core.exe` over IPC.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStateSnapshot {
    pub core_version: String,
    pub core_pid: u32,
    pub uptime_seconds: u64,
    pub active_theme_id: Option<String>,
    pub active_theme_name: Option<String>,
    pub animations_paused: bool,
    pub startup_enabled: bool,
    pub dashboard_running: bool,
    pub power_state: EffectivePowerState,
    pub metrics: SystemMetrics,
    pub modules: Vec<ModuleStatus>,
    pub themes: Vec<ThemeSummary>,
    pub capabilities: CapabilitySupport,
    pub journal: WindowsJournalSummary,
    pub last_error: Option<String>,
}

/// Wallpaper scaling mode matching Windows IDesktopWallpaper positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperFitMode {
    #[default]
    Fill,
    Fit,
    Stretch,
    Center,
    Tile,
    Span,
}
