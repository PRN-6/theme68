use serde::{Deserialize, Serialize};
use theme68_common::{PerformanceProfile, WallpaperFitMode};

pub const CONFIG_SCHEMA_VERSION: u32 = 1;

/// Root TOML configuration for `theme68-core.exe` and modules.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub schema_version: u32,
    pub general: GeneralConfig,
    pub performance: PerformanceConfig,
    pub modules: ModulesConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            general: GeneralConfig::default(),
            performance: PerformanceConfig::default(),
            modules: ModulesConfig::default(),
        }
    }
}

impl AppConfig {
    /// Clamps numeric fields and validates invariants before saving or applying.
    pub fn sanitize(&mut self) {
        self.schema_version = CONFIG_SCHEMA_VERSION;
        self.performance.eco_fps_cap = self.performance.eco_fps_cap.clamp(1, 30);
        self.performance.balanced_fps_cap = self.performance.balanced_fps_cap.clamp(10, 60);
        self.performance.ultra_fps_cap = self.performance.ultra_fps_cap.clamp(15, 144);
        self.performance.cpu_pressure_threshold =
            self.performance.cpu_pressure_threshold.clamp(40.0, 99.0);
        self.performance.ram_pressure_threshold =
            self.performance.ram_pressure_threshold.clamp(50.0, 99.0);
        self.performance.debounce_ms = self.performance.debounce_ms.clamp(250, 15_000);

        self.modules.wallpaper.slideshow_interval_secs =
            self.modules.wallpaper.slideshow_interval_secs.clamp(10, 86_400);
        self.modules.wallpaper.animated_fps_cap =
            self.modules.wallpaper.animated_fps_cap.clamp(5, 60);

        for c in &mut self.modules.desktop_companions.characters {
            c.scale = c.scale.clamp(0.25, 4.0);
            c.fps_limit = c.fps_limit.clamp(5, 60);
        }

        for w in &mut self.modules.widgets.items {
            w.scale = w.scale.clamp(0.5, 3.0);
            w.opacity = w.opacity.clamp(0.15, 1.0);
            w.font_size = w.font_size.clamp(8.0, 72.0);
        }

        self.modules.desktop_effects.max_particles =
            self.modules.desktop_effects.max_particles.clamp(4, 240);
        self.modules.desktop_effects.fps_limit =
            self.modules.desktop_effects.fps_limit.clamp(5, 60);
        self.modules.desktop_effects.opacity =
            self.modules.desktop_effects.opacity.clamp(0.05, 1.0);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub start_with_windows: bool,
    pub launch_dashboard_on_startup: bool,
    pub active_theme_id: Option<String>,
    pub enable_experimental_features: bool,
    pub weather_network_opt_in: bool,
    pub weather_location: String,
    pub auto_restore_on_exit: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            launch_dashboard_on_startup: false,
            active_theme_id: None,
            enable_experimental_features: false,
            weather_network_opt_in: false,
            weather_location: String::new(),
            auto_restore_on_exit: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceConfig {
    pub profile: PerformanceProfile,
    pub auto_gaming_mode: bool,
    pub auto_eco_on_battery: bool,
    pub pause_on_battery_saver: bool,
    pub pause_on_fullscreen: bool,
    pub pause_on_session_lock: bool,
    pub eco_fps_cap: u32,
    pub balanced_fps_cap: u32,
    pub ultra_fps_cap: u32,
    pub cpu_pressure_threshold: f32,
    pub ram_pressure_threshold: f32,
    pub debounce_ms: u64,
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            profile: PerformanceProfile::Balanced,
            auto_gaming_mode: true,
            auto_eco_on_battery: true,
            pause_on_battery_saver: true,
            pause_on_fullscreen: true,
            pause_on_session_lock: true,
            eco_fps_cap: 15,
            balanced_fps_cap: 30,
            ultra_fps_cap: 60,
            cpu_pressure_threshold: 85.0,
            ram_pressure_threshold: 88.0,
            debounce_ms: 1500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ModulesConfig {
    pub wallpaper: WallpaperModuleConfig,
    pub desktop_companions: CompanionsModuleConfig,
    pub widgets: WidgetsModuleConfig,
    pub taskbar: TaskbarModuleConfig,
    pub cursor: CursorModuleConfig,
    pub sounds: SoundsModuleConfig,
    pub desktop_effects: DesktopEffectsModuleConfig,
    pub appearance: AppearanceModuleConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorWallpaperEntry {
    pub monitor_id: String,
    pub image_path: String,
    pub fit: WallpaperFitMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperMode {
    #[default]
    Static,
    Slideshow,
    LightDarkAuto,
    AnimatedExperimental,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WallpaperModuleConfig {
    pub enabled: bool,
    pub mode: WallpaperMode,
    pub static_path: Option<String>,
    pub light_path: Option<String>,
    pub dark_path: Option<String>,
    pub slideshow_paths: Vec<String>,
    pub slideshow_interval_secs: u64,
    pub fit: WallpaperFitMode,
    pub per_monitor: Vec<MonitorWallpaperEntry>,
    pub animated_asset_path: Option<String>,
    pub animated_fps_cap: u32,
    pub suspend_on_battery: bool,
}

impl Default for WallpaperModuleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: WallpaperMode::Static,
            static_path: None,
            light_path: None,
            dark_path: None,
            slideshow_paths: Vec::new(),
            slideshow_interval_secs: 300,
            fit: WallpaperFitMode::Fill,
            per_monitor: Vec::new(),
            animated_asset_path: None,
            animated_fps_cap: 24,
            suspend_on_battery: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanionConfig {
    pub id: String,
    pub name: String,
    pub sprite_sheet_path: Option<String>,
    pub enabled: bool,
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    pub fps_limit: u32,
    pub click_through: bool,
    pub allow_cursor_interaction: bool,
    pub confine_to_work_area: bool,
}

impl Default for CompanionConfig {
    fn default() -> Self {
        Self {
            id: "pixel-fox".to_string(),
            name: "Pixel Fox".to_string(),
            sprite_sheet_path: None,
            enabled: true,
            x: 160,
            y: 160,
            scale: 1.0,
            fps_limit: 24,
            click_through: false,
            allow_cursor_interaction: true,
            confine_to_work_area: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CompanionsModuleConfig {
    pub enabled: bool,
    pub suspend_when_desktop_hidden: bool,
    pub characters: Vec<CompanionConfig>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    Clock,
    Date,
    Calendar,
    Cpu,
    Ram,
    Gpu,
    Battery,
    Storage,
    Network,
    CustomText,
    Weather,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetItemConfig {
    pub id: String,
    pub kind: WidgetKind,
    pub enabled: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    pub opacity: f32,
    pub font_family: String,
    pub font_size: f32,
    pub text_color: String,
    pub background_color: String,
    pub accent_color: String,
    pub snap_to_grid: bool,
    pub click_through: bool,
    pub custom_text: String,
}

impl Default for WidgetItemConfig {
    fn default() -> Self {
        Self {
            id: "clock-main".to_string(),
            kind: WidgetKind::Clock,
            enabled: true,
            x: 48,
            y: 48,
            width: 240,
            height: 110,
            scale: 1.0,
            opacity: 0.9,
            font_family: "Segoe UI Variable Display".to_string(),
            font_size: 26.0,
            text_color: "#F4F6FA".to_string(),
            background_color: "#161B26CC".to_string(),
            accent_color: "#4CC2FF".to_string(),
            snap_to_grid: true,
            click_through: false,
            custom_text: "theme68".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetsModuleConfig {
    pub enabled: bool,
    pub grid_size: u32,
    pub items: Vec<WidgetItemConfig>,
}

impl Default for WidgetsModuleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            grid_size: 16,
            items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TaskbarModuleConfig {
    pub enabled: bool,
    pub enable_transparency: bool,
    pub color_prevalence: bool,
    pub experimental_blur_tint: bool,
    pub experimental_tint_hex: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CursorRoleMapping {
    pub arrow: Option<String>,
    pub hand: Option<String>,
    pub ibeam: Option<String>,
    pub wait: Option<String>,
    pub app_starting: Option<String>,
    pub crosshair: Option<String>,
    pub size_all: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CursorModuleConfig {
    pub enabled: bool,
    pub pack_name: Option<String>,
    pub roles: CursorRoleMapping,
    pub cursor_trail_effect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SoundsModuleConfig {
    pub enabled: bool,
    pub pack_name: Option<String>,
    pub events: Vec<SoundEventMapping>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundEventMapping {
    pub event_name: String,
    pub wav_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    #[default]
    MouseParticles,
    CursorTrails,
    AmbientDust,
    SeasonalSnow,
    SeasonalSakura,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopEffectsModuleConfig {
    pub enabled: bool,
    pub effect: EffectKind,
    pub quality: String,
    pub max_particles: u32,
    pub fps_limit: u32,
    pub opacity: f32,
    pub color_hex: String,
    pub pause_on_battery: bool,
}

impl Default for DesktopEffectsModuleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            effect: EffectKind::MouseParticles,
            quality: "balanced".to_string(),
            max_particles: 48,
            fps_limit: 30,
            opacity: 0.75,
            color_hex: "#4CC2FF".to_string(),
            pause_on_battery: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceModuleConfig {
    pub enabled: bool,
    pub apps_light_theme: Option<bool>,
    pub system_light_theme: Option<bool>,
    pub accent_color_hex: Option<String>,
    pub transparency_enabled: Option<bool>,
    pub show_desktop_icons: Option<bool>,
}

impl Default for AppearanceModuleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            apps_light_theme: None,
            system_light_theme: None,
            accent_color_hex: None,
            transparency_enabled: None,
            show_desktop_icons: None,
        }
    }
}
