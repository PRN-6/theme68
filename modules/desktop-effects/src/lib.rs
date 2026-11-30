use theme68_common::{ModuleId, ModuleRunState, PauseReason, Result};
use theme68_configuration::{AppConfig, DesktopEffectsModuleConfig, EffectKind};
use theme68_module_api::{CustomizationModule, ModuleContext};

/// Single pre-allocated particle in the desktop effects pool.
#[derive(Debug, Clone, Copy)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
}

/// Bounded zero-allocation particle simulation supporting mouse, cursor trail, and seasonal effects.
pub struct ParticleSystem {
    particles: Vec<Particle>,
    last_cursor: Option<(i32, i32)>,
    rng_state: u32,
}

impl ParticleSystem {
    pub fn new(capacity: usize) -> Self {
        Self {
            particles: Vec::with_capacity(capacity.clamp(4, 240)),
            last_cursor: None,
            rng_state: 0x68A3_91C5,
        }
    }

    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.last_cursor = None;
    }

    /// Advances active particles and spawns new ones within `cfg.max_particles`.
    pub fn step(
        &mut self,
        dt_secs: f32,
        cursor_pos: Option<(i32, i32)>,
        bounds: (i32, i32, i32, i32),
        cfg: &DesktopEffectsModuleConfig,
    ) {
        let dt = dt_secs.clamp(0.0, 0.15);
        let cap = match cfg.quality.as_str() {
            "low" => (cfg.max_particles / 2).max(4),
            "high" => cfg.max_particles,
            _ => (cfg.max_particles * 3 / 4).max(4),
        } as usize;

        // Update existing particles in-place.
        let mut idx = 0;
        while idx < self.particles.len() {
            let p = &mut self.particles[idx];
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life += dt;
            if p.life >= p.max_life {
                self.particles.swap_remove(idx);
            } else {
                idx += 1;
            }
        }

        // Spawn based on selected effect preset.
        match cfg.effect {
            EffectKind::MouseParticles | EffectKind::CursorTrails => {
                if let Some(pos) = cursor_pos {
                    let moved = self
                        .last_cursor
                        .is_none_or(|prev| (prev.0 - pos.0).abs() + (prev.1 - pos.1).abs() >= 6);
                    if moved && self.particles.len() < cap {
                        let spread = if cfg.effect == EffectKind::CursorTrails {
                            8.0
                        } else {
                            44.0
                        };
                        let vx = (self.next_unit() - 0.5) * spread;
                        let vy = (self.next_unit() - 0.5) * spread;
                        let size = if cfg.effect == EffectKind::CursorTrails {
                            4.5
                        } else {
                            3.5 + self.next_unit() * 2.5
                        };
                        self.particles.push(Particle {
                            x: pos.0 as f32,
                            y: pos.1 as f32,
                            vx,
                            vy,
                            life: 0.0,
                            max_life: if cfg.effect == EffectKind::CursorTrails {
                                0.45
                            } else {
                                0.75
                            },
                            size,
                        });
                    }
                    self.last_cursor = Some(pos);
                }
            }
            EffectKind::AmbientDust | EffectKind::SeasonalSnow | EffectKind::SeasonalSakura => {
                let width = (bounds.2 - bounds.0).max(100) as f32;
                let height = (bounds.3 - bounds.1).max(100) as f32;
                if self.particles.len() < cap {
                    let (vx, vy, max_life, y_start) = match cfg.effect {
                        EffectKind::AmbientDust => (
                            (self.next_unit() - 0.5) * 16.0,
                            -6.0 - self.next_unit() * 10.0,
                            4.5,
                            bounds.1 as f32 + self.next_unit() * height,
                        ),
                        EffectKind::SeasonalSnow => (
                            (self.next_unit() - 0.5) * 20.0,
                            38.0 + self.next_unit() * 30.0,
                            6.0,
                            bounds.1 as f32,
                        ),
                        EffectKind::SeasonalSakura => (
                            20.0 + self.next_unit() * 24.0,
                            28.0 + self.next_unit() * 22.0,
                            6.5,
                            bounds.1 as f32,
                        ),
                        _ => (0.0, 0.0, 1.0, bounds.1 as f32),
                    };
                    let px = bounds.0 as f32 + self.next_unit() * width;
                    let size = 2.5 + self.next_unit() * 3.0;
                    self.particles.push(Particle {
                        x: px,
                        y: y_start,
                        vx,
                        vy,
                        life: 0.0,
                        max_life,
                        size,
                    });
                }
            }
        }
    }

    fn next_unit(&mut self) -> f32 {
        // Lightweight xorshift32 PRNG (no per-step OS RNG syscalls).
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x as f32) / (u32::MAX as f32)
    }
}

/// Desktop Effects module managing bounded particle overlays with power-aware suspension.
pub struct DesktopEffectsModule {
    state: ModuleRunState,
    system: ParticleSystem,
    fps_limit: u32,
}

impl DesktopEffectsModule {
    pub fn new() -> Self {
        Self {
            state: ModuleRunState::Unloaded,
            system: ParticleSystem::new(48),
            fps_limit: 30,
        }
    }

    pub fn system(&self) -> &ParticleSystem {
        &self.system
    }

    pub fn system_mut(&mut self) -> &mut ParticleSystem {
        &mut self.system
    }
}

impl Default for DesktopEffectsModule {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomizationModule for DesktopEffectsModule {
    fn id(&self) -> ModuleId {
        ModuleId::DesktopEffects
    }

    fn display_name(&self) -> &'static str {
        "Desktop Effects"
    }

    fn description(&self) -> &'static str {
        "Configurable mouse particles, cursor trails, and ambient desktop effects"
    }

    fn requires_renderer(&self) -> bool {
        true
    }

    fn state(&self) -> ModuleRunState {
        self.state
    }

    fn active_fps(&self) -> u32 {
        if self.state == ModuleRunState::Active {
            self.fps_limit
        } else {
            0
        }
    }

    fn initialize(&mut self, _ctx: &ModuleContext) -> Result<()> {
        self.state = ModuleRunState::Loaded;
        Ok(())
    }

    fn apply(&mut self, ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        let fx = &config.modules.desktop_effects;
        self.fps_limit = if ctx.effective_fps_cap > 0 {
            fx.fps_limit.min(ctx.effective_fps_cap)
        } else {
            0
        };
        self.state = ModuleRunState::Active;
        Ok(())
    }

    fn pause(&mut self, _reason: PauseReason) -> Result<()> {
        self.system.clear();
        self.state = ModuleRunState::Paused;
        Ok(())
    }

    fn resume(&mut self, ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        self.apply(ctx, config)
    }

    fn unload(&mut self) -> Result<()> {
        self.system.clear();
        self.state = ModuleRunState::Unloaded;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_max_particle_budget_and_clears_on_pause() {
        let mut sys = ParticleSystem::new(16);
        let cfg = DesktopEffectsModuleConfig {
            enabled: true,
            effect: EffectKind::SeasonalSnow,
            max_particles: 12,
            quality: "high".to_string(),
            ..Default::default()
        };
        for _ in 0..30 {
            sys.step(0.03, Some((200, 200)), (0, 0, 1280, 720), &cfg);
        }
        assert!(sys.particles().len() <= 12);
        sys.clear();
        assert!(sys.particles().is_empty());
    }
}
