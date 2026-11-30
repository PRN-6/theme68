export type PerformanceProfile = "eco" | "balanced" | "ultra" | "gaming";

export type ModuleId =
  | "wallpaper"
  | "desktop_companions"
  | "widgets"
  | "taskbar"
  | "cursor"
  | "sounds"
  | "desktop_effects"
  | "appearance";

export type ModuleRunState =
  | "unloaded"
  | "loaded"
  | "active"
  | "paused"
  | "suspended"
  | "error";

export type PauseReason =
  | "user_requested"
  | "gaming_mode"
  | "fullscreen_app"
  | "battery_saver"
  | "session_locked"
  | "display_off"
  | "system_load";

export interface ModuleStatus {
  id: ModuleId;
  name: string;
  enabled: boolean;
  state: ModuleRunState;
  experimental: boolean;
  description: string;
  active_fps: number;
  memory_bytes: number;
  last_error: string | null;
}

export interface StorageVolumeInfo {
  mount_point: string;
  total_bytes: number;
  free_bytes: number;
}

export interface SystemMetrics {
  cpu_usage_percent: number;
  ram_used_bytes: number;
  ram_total_bytes: number;
  ram_usage_percent: number;
  gpu_usage_percent: number | null;
  gpu_name: string | null;
  battery_percent: number | null;
  on_ac_power: boolean | null;
  battery_saver: boolean;
  network_rx_kbps: number;
  network_tx_kbps: number;
  storage_volumes: StorageVolumeInfo[];
  core_working_set_bytes: number;
  dashboard_working_set_bytes: number | null;
  renderer_working_set_bytes: number;
  measured_at_unix_ms: number;
}

export interface EffectivePowerState {
  configured_profile: PerformanceProfile;
  effective_profile: PerformanceProfile;
  animations_paused: boolean;
  pause_reason: PauseReason | null;
  fullscreen_app_detected: boolean;
  session_locked: boolean;
  display_off: boolean;
  desktop_visible: boolean;
  cpu_pressure: boolean;
  ram_pressure: boolean;
  effective_fps_cap: number;
}

export interface ThemeSummary {
  id: string;
  name: string;
  author: string;
  description: string;
  version: string;
  schema_version: number;
  preview_image_path: string | null;
  enabled_modules: ModuleId[];
  performance_profile: PerformanceProfile;
  is_active: boolean;
  built_in: boolean;
}

export interface CapabilitySupport {
  os_name: string;
  os_build: number;
  dark_mode_supported: boolean;
  accent_color_supported: boolean;
  desktop_wallpaper_com_supported: boolean;
  animated_wallpaper_experimental_available: boolean;
  taskbar_transparency_supported: boolean;
  taskbar_blur_experimental_supported: boolean;
  gpu_metrics_supported: boolean;
}

export interface WindowsJournalSummary {
  tracked_entries: number;
  last_modified_unix_ms: number | null;
  has_restore_point: boolean;
}

export interface EngineStateSnapshot {
  core_version: string;
  core_pid: number;
  uptime_seconds: number;
  active_theme_id: string | null;
  active_theme_name: string | null;
  animations_paused: boolean;
  startup_enabled: boolean;
  dashboard_running: boolean;
  power_state: EffectivePowerState;
  metrics: SystemMetrics;
  modules: ModuleStatus[];
  themes: ThemeSummary[];
  capabilities: CapabilitySupport;
  journal: WindowsJournalSummary;
  last_error: string | null;
}

export type WallpaperFitMode =
  | "fill"
  | "fit"
  | "stretch"
  | "center"
  | "tile"
  | "span";

export type WallpaperMode =
  | "static"
  | "slideshow"
  | "light_dark_auto"
  | "animated_experimental";

export interface MonitorWallpaperEntry {
  monitor_id: string;
  image_path: string;
  fit: WallpaperFitMode;
}

export interface CompanionConfig {
  id: string;
  name: string;
  sprite_sheet_path: string | null;
  enabled: boolean;
  x: number;
  y: number;
  scale: number;
  fps_limit: number;
  click_through: boolean;
  allow_cursor_interaction: boolean;
  confine_to_work_area: boolean;
}

export type WidgetKind =
  | "clock"
  | "date"
  | "calendar"
  | "cpu"
  | "ram"
  | "gpu"
  | "battery"
  | "storage"
  | "network"
  | "custom_text"
  | "weather";

export interface WidgetItemConfig {
  id: string;
  kind: WidgetKind;
  enabled: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  scale: number;
  opacity: number;
  font_family: string;
  font_size: number;
  text_color: string;
  background_color: string;
  accent_color: string;
  snap_to_grid: boolean;
  click_through: boolean;
  custom_text: string;
}

export type EffectKind =
  | "mouse_particles"
  | "cursor_trails"
  | "ambient_dust"
  | "seasonal_snow"
  | "seasonal_sakura";

export interface SoundEventMapping {
  event_name: string;
  wav_path: string;
}

export interface AppConfig {
  schema_version: number;
  general: {
    start_with_windows: boolean;
    launch_dashboard_on_startup: boolean;
    active_theme_id: string | null;
    enable_experimental_features: boolean;
    weather_network_opt_in: boolean;
    weather_location: string;
    auto_restore_on_exit: boolean;
  };
  performance: {
    profile: PerformanceProfile;
    auto_gaming_mode: boolean;
    auto_eco_on_battery: boolean;
    pause_on_battery_saver: boolean;
    pause_on_fullscreen: boolean;
    pause_on_session_lock: boolean;
    eco_fps_cap: number;
    balanced_fps_cap: number;
    ultra_fps_cap: number;
    cpu_pressure_threshold: number;
    ram_pressure_threshold: number;
    debounce_ms: number;
  };
  modules: {
    wallpaper: {
      enabled: boolean;
      mode: WallpaperMode;
      static_path: string | null;
      light_path: string | null;
      dark_path: string | null;
      slideshow_paths: string[];
      slideshow_interval_secs: number;
      fit: WallpaperFitMode;
      per_monitor: MonitorWallpaperEntry[];
      animated_asset_path: string | null;
      animated_fps_cap: number;
      suspend_on_battery: boolean;
    };
    desktop_companions: {
      enabled: boolean;
      suspend_when_desktop_hidden: boolean;
      characters: CompanionConfig[];
    };
    widgets: {
      enabled: boolean;
      grid_size: number;
      items: WidgetItemConfig[];
    };
    taskbar: {
      enabled: boolean;
      enable_transparency: boolean;
      color_prevalence: boolean;
      experimental_blur_tint: boolean;
      experimental_tint_hex: string | null;
    };
    cursor: {
      enabled: boolean;
      pack_name: string | null;
      roles: {
        arrow: string | null;
        hand: string | null;
        ibeam: string | null;
        wait: string | null;
        app_starting: string | null;
        crosshair: string | null;
        size_all: string | null;
      };
      cursor_trail_effect: boolean;
    };
    sounds: {
      enabled: boolean;
      pack_name: string | null;
      events: SoundEventMapping[];
    };
    desktop_effects: {
      enabled: boolean;
      effect: EffectKind;
      quality: string;
      max_particles: number;
      fps_limit: number;
      opacity: number;
      color_hex: string;
      pause_on_battery: boolean;
    };
    appearance: {
      enabled: boolean;
      apps_light_theme: boolean | null;
      system_light_theme: boolean | null;
      accent_color_hex: string | null;
      transparency_enabled: boolean | null;
      show_desktop_icons: boolean | null;
    };
  };
}

export type NavSectionId =
  | "overview"
  | "themes"
  | "wallpapers"
  | "companions"
  | "widgets"
  | "taskbar"
  | "cursors"
  | "sounds"
  | "effects"
  | "performance"
  | "settings";
