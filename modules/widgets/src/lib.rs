use theme68_common::{ModuleId, ModuleRunState, PauseReason, Result, SystemMetrics};
use theme68_configuration::{AppConfig, WidgetItemConfig, WidgetKind};
use theme68_module_api::{CustomizationModule, ModuleContext};

/// Computed text representation for a lightweight desktop widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedWidgetContent {
    pub title: String,
    pub primary: String,
    pub secondary: String,
}

/// Snaps coordinates to the configured widget alignment grid.
pub fn snap_to_grid(x: i32, y: i32, grid_size: u32, enabled: bool) -> (i32, i32) {
    if !enabled || grid_size <= 1 {
        return (x, y);
    }
    let g = grid_size as i32;
    let sx = ((x as f32 / g as f32).round() as i32) * g;
    let sy = ((y as f32 / g as f32).round() as i32) * g;
    (sx, sy)
}

/// Formats widget content using the single shared [`SystemMetrics`] snapshot (zero per-widget polling).
pub fn format_widget_content(
    item: &WidgetItemConfig,
    metrics: &SystemMetrics,
    weather_opt_in: bool,
    weather_location: &str,
) -> RenderedWidgetContent {
    let (year, month, day, hour, minute, second, dow) = current_local_datetime();

    match item.kind {
        WidgetKind::Clock => RenderedWidgetContent {
            title: "CLOCK".to_string(),
            primary: format!("{hour:02}:{minute:02}:{second:02}"),
            secondary: format!("{year:04}-{month:02}-{day:02}"),
        },
        WidgetKind::Date => RenderedWidgetContent {
            title: "DATE".to_string(),
            primary: format!("{day:02} {}", month_name(month)),
            secondary: format!("{} {year}", weekday_name(dow)),
        },
        WidgetKind::Calendar => RenderedWidgetContent {
            title: format!("{} {year}", month_name(month)),
            primary: format!("Today: {} {day}", weekday_name(dow)),
            secondary: format!("Week {:02}", (day.saturating_sub(1) / 7) + 1),
        },
        WidgetKind::Cpu => RenderedWidgetContent {
            title: "CPU".to_string(),
            primary: format!("{:.1}%", metrics.cpu_usage_percent),
            secondary: "Win32 GetSystemTimes".to_string(),
        },
        WidgetKind::Ram => {
            let used_gb = metrics.ram_used_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            let total_gb = metrics.ram_total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            RenderedWidgetContent {
                title: "MEMORY".to_string(),
                primary: format!("{:.1}%", metrics.ram_usage_percent),
                secondary: format!("{used_gb:.1} / {total_gb:.1} GB"),
            }
        }
        WidgetKind::Gpu => RenderedWidgetContent {
            title: "GPU".to_string(),
            primary: metrics
                .gpu_usage_percent
                .map(|v| format!("{v:.1}%"))
                .unwrap_or_else(|| "Unavailable".to_string()),
            secondary: metrics
                .gpu_name
                .clone()
                .unwrap_or_else(|| "No adapter".to_string()),
        },
        WidgetKind::Battery => RenderedWidgetContent {
            title: "POWER".to_string(),
            primary: metrics
                .battery_percent
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "AC Power".to_string()),
            secondary: match metrics.on_ac_power {
                Some(true) => "Plugged in".to_string(),
                Some(false) => {
                    if metrics.battery_saver {
                        "Battery Saver".to_string()
                    } else {
                        "On Battery".to_string()
                    }
                }
                None => "Desktop AC".to_string(),
            },
        },
        WidgetKind::Storage => {
            if let Some(vol) = metrics.storage_volumes.first() {
                let free_gb = vol.free_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
                let total_gb = vol.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
                RenderedWidgetContent {
                    title: format!("DISK {}", vol.mount_point),
                    primary: format!("{free_gb:.0} GB free"),
                    secondary: format!("of {total_gb:.0} GB"),
                }
            } else {
                RenderedWidgetContent {
                    title: "STORAGE".to_string(),
                    primary: "Unavailable".to_string(),
                    secondary: "No fixed drives".to_string(),
                }
            }
        }
        WidgetKind::Network => RenderedWidgetContent {
            title: "NETWORK".to_string(),
            primary: format!("↓ {:.1} KB/s", metrics.network_rx_kbps),
            secondary: format!("↑ {:.1} KB/s", metrics.network_tx_kbps),
        },
        WidgetKind::CustomText => RenderedWidgetContent {
            title: "NOTE".to_string(),
            primary: if item.custom_text.is_empty() {
                "theme68".to_string()
            } else {
                item.custom_text.clone()
            },
            secondary: "Custom widget".to_string(),
        },
        WidgetKind::Weather => {
            if !weather_opt_in {
                RenderedWidgetContent {
                    title: "WEATHER".to_string(),
                    primary: "Offline".to_string(),
                    secondary: "Enable network opt-in in Settings".to_string(),
                }
            } else {
                RenderedWidgetContent {
                    title: "WEATHER".to_string(),
                    primary: if weather_location.trim().is_empty() {
                        "Set location".to_string()
                    } else {
                        weather_location.trim().to_string()
                    },
                    secondary: "Ready (no background polling while idle)".to_string(),
                }
            }
        }
    }
}

/// Desktop Widgets module tracking enabled widgets with zero redundant polling threads.
pub struct WidgetsModule {
    state: ModuleRunState,
    items: Vec<WidgetItemConfig>,
    grid_size: u32,
}

impl WidgetsModule {
    pub fn new() -> Self {
        Self {
            state: ModuleRunState::Unloaded,
            items: Vec::new(),
            grid_size: 16,
        }
    }

    pub fn items(&self) -> &[WidgetItemConfig] {
        &self.items
    }

    pub fn grid_size(&self) -> u32 {
        self.grid_size
    }
}

impl Default for WidgetsModule {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomizationModule for WidgetsModule {
    fn id(&self) -> ModuleId {
        ModuleId::Widgets
    }

    fn display_name(&self) -> &'static str {
        "Desktop Widgets"
    }

    fn description(&self) -> &'static str {
        "Lightweight clock, date, calendar, system stats, and custom text overlays"
    }

    fn requires_renderer(&self) -> bool {
        true
    }

    fn state(&self) -> ModuleRunState {
        self.state
    }

    fn active_fps(&self) -> u32 {
        // Widgets only repaint on 1 Hz timer / metric dirty update, never continuous 60 FPS.
        if self.state == ModuleRunState::Active && !self.items.is_empty() {
            1
        } else {
            0
        }
    }

    fn initialize(&mut self, _ctx: &ModuleContext) -> Result<()> {
        self.state = ModuleRunState::Loaded;
        Ok(())
    }

    fn apply(&mut self, _ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        self.grid_size = config.modules.widgets.grid_size.max(4);
        self.items = config
            .modules
            .widgets
            .items
            .iter()
            .filter(|w| w.enabled)
            .cloned()
            .map(|mut w| {
                let (sx, sy) = snap_to_grid(w.x, w.y, self.grid_size, w.snap_to_grid);
                w.x = sx;
                w.y = sy;
                w
            })
            .collect();
        self.state = ModuleRunState::Active;
        Ok(())
    }

    fn pause(&mut self, _reason: PauseReason) -> Result<()> {
        self.state = ModuleRunState::Paused;
        Ok(())
    }

    fn resume(&mut self, ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        self.apply(ctx, config)
    }

    fn unload(&mut self) -> Result<()> {
        self.items.clear();
        self.state = ModuleRunState::Unloaded;
        Ok(())
    }
}

#[cfg(windows)]
fn current_local_datetime() -> (u16, u16, u16, u16, u16, u16, u16) {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = unsafe { GetLocalTime() };
    (
        st.wYear,
        st.wMonth,
        st.wDay,
        st.wHour,
        st.wMinute,
        st.wSecond,
        st.wDayOfWeek,
    )
}

#[cfg(not(windows))]
fn current_local_datetime() -> (u16, u16, u16, u16, u16, u16, u16) {
    (2026, 1, 1, 12, 0, 0, 4)
}

fn month_name(m: u16) -> &'static str {
    match m {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "?",
    }
}

fn weekday_name(d: u16) -> &'static str {
    match d {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        6 => "Saturday",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_positions_and_formats_metrics_honestly() {
        assert_eq!(snap_to_grid(39, 55, 16, true), (32, 48));
        let item = WidgetItemConfig {
            kind: WidgetKind::Gpu,
            ..Default::default()
        };
        let metrics = SystemMetrics::default();
        let out = format_widget_content(&item, &metrics, false, "");
        assert_eq!(out.primary, "Unavailable");
    }
}
