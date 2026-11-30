use std::path::PathBuf;
use theme68_common::{ModuleId, ModuleRunState, PauseReason, Result};
use theme68_configuration::{AppConfig, CompanionConfig};
use theme68_module_api::{CustomizationModule, ModuleContext};
use theme68_security::{validate_asset_bytes, AssetKind};

/// Animation state machine states for desktop companions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionBehavior {
    Idle,
    Walking,
    Running,
    Sleeping,
    Dragging,
}

impl CompanionBehavior {
    pub fn sprite_row(self) -> u32 {
        match self {
            Self::Idle | Self::Dragging => 0,
            Self::Walking => 1,
            Self::Running => 2,
            Self::Sleeping => 3,
        }
    }
}

/// Live simulation state for an active desktop companion instance.
#[derive(Debug, Clone)]
pub struct CompanionActor {
    pub config: CompanionConfig,
    pub behavior: CompanionBehavior,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing_left: bool,
    pub frame_index: u32,
    pub frame_accum_secs: f32,
    pub state_timer_secs: f32,
}

impl CompanionActor {
    pub fn from_config(cfg: CompanionConfig) -> Self {
        Self {
            x: cfg.x as f32,
            y: cfg.y as f32,
            vx: 42.0,
            vy: 0.0,
            facing_left: false,
            behavior: CompanionBehavior::Idle,
            frame_index: 0,
            frame_accum_secs: 0.0,
            state_timer_secs: 0.0,
            config: cfg,
        }
    }

    /// Advances state machine, sprite animation frame, and position within `work_area`.
    pub fn step(
        &mut self,
        dt_secs: f32,
        cursor_pos: Option<(i32, i32)>,
        work_area: (i32, i32, i32, i32),
        global_fps_cap: u32,
    ) {
        let dt = dt_secs.clamp(0.0, 0.2);
        let sprite_size = 64.0 * self.config.scale;
        let (min_x, min_y, max_x, max_y) = (
            work_area.0 as f32,
            work_area.1 as f32,
            (work_area.2 as f32 - sprite_size).max(work_area.0 as f32),
            (work_area.3 as f32 - sprite_size).max(work_area.1 as f32),
        );

        if self.behavior != CompanionBehavior::Dragging {
            self.state_timer_secs += dt;
            self.update_behavior(cursor_pos, sprite_size);

            match self.behavior {
                CompanionBehavior::Walking => {
                    self.x += self.vx * dt;
                }
                CompanionBehavior::Running => {
                    self.x += self.vx * 2.1 * dt;
                }
                CompanionBehavior::Idle
                | CompanionBehavior::Sleeping
                | CompanionBehavior::Dragging => {}
            }

            if self.config.confine_to_work_area {
                if self.x <= min_x {
                    self.x = min_x;
                    self.vx = self.vx.abs().max(42.0);
                    self.facing_left = false;
                } else if self.x >= max_x {
                    self.x = max_x;
                    self.vx = -self.vx.abs().max(42.0);
                    self.facing_left = true;
                }
                self.y = self.y.clamp(min_y, max_y);
            }
        }

        let effective_fps = if global_fps_cap > 0 {
            self.config.fps_limit.min(global_fps_cap)
        } else {
            self.config.fps_limit
        }
        .max(1);

        let anim_hz: f32 = match self.behavior {
            CompanionBehavior::Sleeping => 2.0,
            CompanionBehavior::Idle => 4.0,
            CompanionBehavior::Walking => 8.0,
            CompanionBehavior::Running => 12.0,
            CompanionBehavior::Dragging => 6.0,
        };
        let anim_hz = anim_hz.min(effective_fps as f32);

        self.frame_accum_secs += dt;
        let frame_period = 1.0 / anim_hz.max(1.0);
        while self.frame_accum_secs >= frame_period {
            self.frame_accum_secs -= frame_period;
            self.frame_index = (self.frame_index + 1) % 4;
        }
    }

    pub fn begin_drag(&mut self) {
        self.behavior = CompanionBehavior::Dragging;
        self.state_timer_secs = 0.0;
    }

    pub fn drag_to(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }

    pub fn end_drag(&mut self) {
        self.behavior = CompanionBehavior::Idle;
        self.state_timer_secs = 0.0;
    }

    fn update_behavior(&mut self, cursor_pos: Option<(i32, i32)>, sprite_size: f32) {
        if self.config.allow_cursor_interaction {
            if let Some((cx, cy)) = cursor_pos {
                let center_x = self.x + sprite_size * 0.5;
                let center_y = self.y + sprite_size * 0.5;
                let dx = cx as f32 - center_x;
                let dy = cy as f32 - center_y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < 140.0 && dist > 28.0 {
                    self.behavior = CompanionBehavior::Running;
                    self.vx = if dx >= 0.0 { 48.0 } else { -48.0 };
                    self.facing_left = self.vx < 0.0;
                    self.state_timer_secs = 0.0;
                    return;
                }
            }
        }

        match self.behavior {
            CompanionBehavior::Idle if self.state_timer_secs >= 3.5 => {
                self.behavior = CompanionBehavior::Walking;
                self.state_timer_secs = 0.0;
            }
            CompanionBehavior::Walking if self.state_timer_secs >= 5.0 => {
                self.behavior = CompanionBehavior::Sleeping;
                self.state_timer_secs = 0.0;
            }
            CompanionBehavior::Running if self.state_timer_secs >= 2.0 => {
                self.behavior = CompanionBehavior::Idle;
                self.state_timer_secs = 0.0;
            }
            CompanionBehavior::Sleeping if self.state_timer_secs >= 6.0 => {
                self.behavior = CompanionBehavior::Idle;
                self.state_timer_secs = 0.0;
            }
            _ => {}
        }
    }
}

/// Desktop Companions module managing enabled animated characters with lazy loading.
pub struct DesktopCompanionsModule {
    state: ModuleRunState,
    actors: Vec<CompanionActor>,
    default_sprite_path: Option<PathBuf>,
}

impl DesktopCompanionsModule {
    pub fn new() -> Self {
        Self {
            state: ModuleRunState::Unloaded,
            actors: Vec::new(),
            default_sprite_path: None,
        }
    }

    pub fn actors(&self) -> &[CompanionActor] {
        &self.actors
    }

    pub fn actors_mut(&mut self) -> &mut [CompanionActor] {
        &mut self.actors
    }

    pub fn resolve_sprite_path(&self, actor: &CompanionActor) -> Option<PathBuf> {
        actor
            .config
            .sprite_sheet_path
            .as_ref()
            .map(PathBuf::from)
            .or_else(|| self.default_sprite_path.clone())
    }
}

impl Default for DesktopCompanionsModule {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomizationModule for DesktopCompanionsModule {
    fn id(&self) -> ModuleId {
        ModuleId::DesktopCompanions
    }

    fn display_name(&self) -> &'static str {
        "Desktop Companions"
    }

    fn description(&self) -> &'static str {
        "Interactive animated desktop characters with state machines and FPS budgets"
    }

    fn requires_renderer(&self) -> bool {
        true
    }

    fn state(&self) -> ModuleRunState {
        self.state
    }

    fn active_fps(&self) -> u32 {
        if self.state != ModuleRunState::Active {
            return 0;
        }
        self.actors
            .iter()
            .map(|a| a.config.fps_limit)
            .max()
            .unwrap_or(0)
    }

    fn initialize(&mut self, ctx: &ModuleContext) -> Result<()> {
        for ancestor in ctx.paths.exe_dir.ancestors().take(5) {
            let candidate = ancestor
                .join("assets")
                .join("characters")
                .join("pixel-fox.png");
            if candidate.exists() {
                self.default_sprite_path = Some(candidate);
                break;
            }
        }
        self.state = ModuleRunState::Loaded;
        Ok(())
    }

    fn apply(&mut self, _ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        self.actors.clear();
        for ch in config
            .modules
            .desktop_companions
            .characters
            .iter()
            .filter(|c| c.enabled)
        {
            if let Some(path_str) = &ch.sprite_sheet_path {
                let p = std::path::Path::new(path_str);
                let bytes = std::fs::read(p)?;
                validate_asset_bytes(p, &bytes, AssetKind::Image)?;
            }
            self.actors.push(CompanionActor::from_config(ch.clone()));
        }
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
        self.actors.clear();
        self.state = ModuleRunState::Unloaded;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_state_machine_and_confines_bounds() {
        let mut actor = CompanionActor::from_config(CompanionConfig {
            x: 100,
            y: 100,
            scale: 1.0,
            fps_limit: 24,
            allow_cursor_interaction: true,
            confine_to_work_area: true,
            ..Default::default()
        });

        // Cursor close by triggers Running toward cursor.
        actor.step(0.05, Some((180, 120)), (0, 0, 1000, 800), 30);
        assert_eq!(actor.behavior, CompanionBehavior::Running);
        assert_eq!(actor.behavior.sprite_row(), 2);

        // Confined inside work area bounds.
        actor.x = 2000.0;
        actor.step(0.05, None, (0, 0, 1000, 800), 30);
        assert!(actor.x <= 1000.0 - 64.0);
    }
}
