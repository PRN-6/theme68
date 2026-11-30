use std::time::{Duration, Instant};
use theme68_common::{EffectivePowerState, PauseReason, PerformanceProfile};
use theme68_configuration::PerformanceConfig;

/// Live environment inputs evaluated by [`PerformanceManager`].
#[derive(Debug, Clone, Copy, Default)]
pub struct EnvironmentSignals {
    pub user_paused: bool,
    pub fullscreen_app: bool,
    pub battery_saver: bool,
    pub on_ac_power: Option<bool>,
    pub display_off: bool,
    pub session_locked: bool,
    pub desktop_visible: bool,
    pub cpu_usage_percent: f32,
    pub ram_usage_percent: f32,
}

#[derive(Debug, Clone, Copy)]
struct DebouncedCondition {
    raw_active: bool,
    debounced_active: bool,
    changed_at: Option<Instant>,
}

impl DebouncedCondition {
    fn new() -> Self {
        Self {
            raw_active: false,
            debounced_active: false,
            changed_at: None,
        }
    }

    fn update(&mut self, next_raw: bool, now: Instant, debounce: Duration) -> bool {
        if next_raw != self.raw_active {
            self.raw_active = next_raw;
            self.changed_at = Some(now);
        }
        if self.debounced_active != self.raw_active {
            if let Some(since) = self.changed_at {
                if now.saturating_duration_since(since) >= debounce {
                    self.debounced_active = self.raw_active;
                    self.changed_at = None;
                }
            }
        }
        self.debounced_active
    }
}

/// Intelligent performance state machine with hysteresis for CPU/RAM pressure
/// and configurable debouncing to avoid rapid mode flapping.
#[derive(Debug)]
pub struct PerformanceManager {
    cpu_pressure_latched: bool,
    ram_pressure_latched: bool,
    fullscreen_debounce: DebouncedCondition,
    battery_debounce: DebouncedCondition,
    pressure_debounce: DebouncedCondition,
}

impl PerformanceManager {
    pub fn new() -> Self {
        Self {
            cpu_pressure_latched: false,
            ram_pressure_latched: false,
            fullscreen_debounce: DebouncedCondition::new(),
            battery_debounce: DebouncedCondition::new(),
            pressure_debounce: DebouncedCondition::new(),
        }
    }

    /// Evaluates effective profile, FPS cap, and pause reason using hysteresis and debouncing.
    pub fn evaluate(
        &mut self,
        cfg: &PerformanceConfig,
        signals: EnvironmentSignals,
        now: Instant,
    ) -> EffectivePowerState {
        let debounce = Duration::from_millis(cfg.debounce_ms.clamp(250, 15_000));

        // Hysteresis prevents oscillation around threshold boundaries.
        if !self.cpu_pressure_latched && signals.cpu_usage_percent >= cfg.cpu_pressure_threshold {
            self.cpu_pressure_latched = true;
        } else if self.cpu_pressure_latched
            && signals.cpu_usage_percent <= (cfg.cpu_pressure_threshold - 10.0)
        {
            self.cpu_pressure_latched = false;
        }

        if !self.ram_pressure_latched && signals.ram_usage_percent >= cfg.ram_pressure_threshold {
            self.ram_pressure_latched = true;
        } else if self.ram_pressure_latched
            && signals.ram_usage_percent <= (cfg.ram_pressure_threshold - 6.0)
        {
            self.ram_pressure_latched = false;
        }

        let fullscreen_stable =
            self.fullscreen_debounce
                .update(signals.fullscreen_app, now, debounce);
        let on_battery_stable =
            self.battery_debounce
                .update(signals.on_ac_power == Some(false), now, debounce);
        let pressure_stable = self.pressure_debounce.update(
            self.cpu_pressure_latched || self.ram_pressure_latched,
            now,
            debounce,
        );

        let mut effective_profile = cfg.profile;
        let mut pause_reason = None;

        if signals.user_paused {
            pause_reason = Some(PauseReason::UserRequested);
        } else if signals.session_locked && cfg.pause_on_session_lock {
            pause_reason = Some(PauseReason::SessionLocked);
        } else if signals.display_off {
            pause_reason = Some(PauseReason::DisplayOff);
        } else if cfg.profile == PerformanceProfile::Gaming {
            pause_reason = Some(PauseReason::GamingMode);
        } else if fullscreen_stable && cfg.pause_on_fullscreen {
            pause_reason = Some(PauseReason::FullscreenApp);
            if cfg.auto_gaming_mode {
                effective_profile = PerformanceProfile::Gaming;
            }
        } else if signals.battery_saver && cfg.pause_on_battery_saver {
            pause_reason = Some(PauseReason::BatterySaver);
            effective_profile = PerformanceProfile::Eco;
        } else if pressure_stable {
            pause_reason = Some(PauseReason::SystemLoad);
            effective_profile = PerformanceProfile::Eco;
        } else if on_battery_stable
            && cfg.auto_eco_on_battery
            && matches!(
                effective_profile,
                PerformanceProfile::Ultra | PerformanceProfile::Balanced
            )
        {
            effective_profile = PerformanceProfile::Eco;
        }

        let effective_fps_cap = if pause_reason.is_some() {
            0
        } else {
            match effective_profile {
                PerformanceProfile::Eco => cfg.eco_fps_cap,
                PerformanceProfile::Balanced => cfg.balanced_fps_cap,
                PerformanceProfile::Ultra => cfg.ultra_fps_cap,
                PerformanceProfile::Gaming => 0,
            }
        };

        EffectivePowerState {
            configured_profile: cfg.profile,
            effective_profile,
            animations_paused: pause_reason.is_some(),
            pause_reason,
            fullscreen_app_detected: fullscreen_stable,
            session_locked: signals.session_locked,
            display_off: signals.display_off,
            desktop_visible: signals.desktop_visible
                && !fullscreen_stable
                && !signals.session_locked
                && !signals.display_off,
            cpu_pressure: self.cpu_pressure_latched,
            ram_pressure: self.ram_pressure_latched,
            effective_fps_cap,
        }
    }
}

impl Default for PerformanceManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debounces_fullscreen_and_applies_hysteresis_to_pressure() {
        let mut mgr = PerformanceManager::new();
        let cfg = PerformanceConfig {
            profile: PerformanceProfile::Ultra,
            debounce_ms: 1000,
            cpu_pressure_threshold: 85.0,
            ..Default::default()
        };

        let t0 = Instant::now();
        // Brief fullscreen spike (< 1000ms) must not trigger gaming mode.
        let s1 = mgr.evaluate(
            &cfg,
            EnvironmentSignals {
                fullscreen_app: true,
                desktop_visible: true,
                ..Default::default()
            },
            t0,
        );
        assert_eq!(s1.effective_profile, PerformanceProfile::Ultra);

        // Sustained past debounce triggers Gaming mode.
        let s2 = mgr.evaluate(
            &cfg,
            EnvironmentSignals {
                fullscreen_app: true,
                desktop_visible: true,
                ..Default::default()
            },
            t0 + Duration::from_millis(1100),
        );
        assert_eq!(s2.effective_profile, PerformanceProfile::Gaming);
        assert_eq!(s2.pause_reason, Some(PauseReason::FullscreenApp));

        // Exit fullscreen past debounce restores Ultra.
        mgr.evaluate(
            &cfg,
            EnvironmentSignals {
                fullscreen_app: false,
                desktop_visible: true,
                ..Default::default()
            },
            t0 + Duration::from_millis(1200),
        );
        let s3 = mgr.evaluate(
            &cfg,
            EnvironmentSignals {
                fullscreen_app: false,
                desktop_visible: true,
                ..Default::default()
            },
            t0 + Duration::from_millis(2300),
        );
        assert_eq!(s3.effective_profile, PerformanceProfile::Ultra);

        // CPU pressure hysteresis: enters at >= 85%, remains latched at 78%, clears at <= 75%.
        let p1 = mgr.evaluate(
            &cfg,
            EnvironmentSignals {
                cpu_usage_percent: 87.0,
                desktop_visible: true,
                ..Default::default()
            },
            t0 + Duration::from_millis(2400),
        );
        assert!(p1.cpu_pressure);
        let p2 = mgr.evaluate(
            &cfg,
            EnvironmentSignals {
                cpu_usage_percent: 78.0,
                desktop_visible: true,
                ..Default::default()
            },
            t0 + Duration::from_millis(2500),
        );
        assert!(p2.cpu_pressure);
        let p3 = mgr.evaluate(
            &cfg,
            EnvironmentSignals {
                cpu_usage_percent: 74.0,
                desktop_visible: true,
                ..Default::default()
            },
            t0 + Duration::from_millis(2600),
        );
        assert!(!p3.cpu_pressure);
    }
}
