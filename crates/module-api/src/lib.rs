use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use theme68_common::{
    AppPaths, ModuleId, ModuleRunState, ModuleStatus, PauseReason, Result, Theme68Error,
};
use theme68_configuration::AppConfig;
use tracing::{error, info};

/// Runtime context supplied to customization modules.
#[derive(Debug, Clone)]
pub struct ModuleContext {
    pub paths: AppPaths,
    pub experimental_allowed: bool,
    pub effective_fps_cap: u32,
}

/// Core lifecycle contract implemented by every customization module.
pub trait CustomizationModule: Send {
    fn id(&self) -> ModuleId;
    fn display_name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn is_experimental(&self) -> bool {
        false
    }
    fn requires_renderer(&self) -> bool {
        false
    }
    fn state(&self) -> ModuleRunState;
    fn active_fps(&self) -> u32 {
        0
    }
    fn estimated_memory_bytes(&self) -> u64 {
        0
    }

    fn initialize(&mut self, ctx: &ModuleContext) -> Result<()>;
    fn apply(&mut self, ctx: &ModuleContext, config: &AppConfig) -> Result<()>;
    fn pause(&mut self, reason: PauseReason) -> Result<()>;
    fn resume(&mut self, ctx: &ModuleContext, config: &AppConfig) -> Result<()>;
    fn unload(&mut self) -> Result<()>;
}

type ModuleFactory = Box<dyn Fn() -> Box<dyn CustomizationModule> + Send + Sync>;

struct ModuleSlot {
    id: ModuleId,
    display_name: &'static str,
    description: &'static str,
    experimental: bool,
    factory: ModuleFactory,
    instance: Option<Box<dyn CustomizationModule>>,
    enabled: bool,
    last_error: Option<String>,
}

/// Manages lazy initialization, dynamic unloading, and panic-isolated lifecycle transitions
/// for all registered customization modules.
pub struct ModuleRegistry {
    slots: Vec<ModuleSlot>,
    index_by_id: HashMap<ModuleId, usize>,
}

impl ModuleRegistry {
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            index_by_id: HashMap::new(),
        }
    }

    /// Registers a module factory without instantiating the module until enabled.
    pub fn register<F>(
        &mut self,
        id: ModuleId,
        display_name: &'static str,
        description: &'static str,
        experimental: bool,
        factory: F,
    ) where
        F: Fn() -> Box<dyn CustomizationModule> + Send + Sync + 'static,
    {
        if self.index_by_id.contains_key(&id) {
            return;
        }
        let idx = self.slots.len();
        self.slots.push(ModuleSlot {
            id,
            display_name,
            description,
            experimental,
            factory: Box::new(factory),
            instance: None,
            enabled: false,
            last_error: None,
        });
        self.index_by_id.insert(id, idx);
    }

    /// Synchronizes enabled/disabled modules with `config`, lazily loading enabled modules
    /// and unloading disabled ones to reclaim resources.
    pub fn sync_with_config(&mut self, ctx: &ModuleContext, config: &AppConfig) {
        for slot in &mut self.slots {
            let should_enable = is_module_enabled_in_config(slot.id, config);
            slot.enabled = should_enable;

            if !should_enable {
                if let Some(mut instance) = slot.instance.take() {
                    info!("Unloading disabled module {:?}", slot.id);
                    if let Err(err) = run_isolated("unload", || instance.unload()) {
                        error!("Failed unloading {:?}: {err}", slot.id);
                        slot.last_error = Some(err.to_string());
                    }
                }
                continue;
            }

            if slot.experimental && !ctx.experimental_allowed {
                slot.last_error = Some(
                    "Experimental features are disabled in general settings.".to_string(),
                );
                continue;
            }

            if slot.instance.is_none() {
                info!("Lazily loading module {:?}", slot.id);
                let mut instance = (slot.factory)();
                match run_isolated("initialize", || instance.initialize(ctx)) {
                    Ok(()) => {
                        slot.instance = Some(instance);
                        slot.last_error = None;
                    }
                    Err(err) => {
                        error!("Failed initializing {:?}: {err}", slot.id);
                        slot.last_error = Some(err.to_string());
                        continue;
                    }
                }
            }

            if let Some(instance) = slot.instance.as_mut() {
                match run_isolated("apply", || instance.apply(ctx, config)) {
                    Ok(()) => slot.last_error = None,
                    Err(err) => {
                        error!("Failed applying {:?}: {err}", slot.id);
                        slot.last_error = Some(err.to_string());
                    }
                }
            }
        }
    }

    pub fn pause_all(&mut self, reason: PauseReason) {
        for slot in &mut self.slots {
            if let Some(instance) = slot.instance.as_mut() {
                if let Err(err) = run_isolated("pause", || instance.pause(reason)) {
                    slot.last_error = Some(err.to_string());
                }
            }
        }
    }

    pub fn resume_all(&mut self, ctx: &ModuleContext, config: &AppConfig) {
        for slot in &mut self.slots {
            if slot.enabled {
                if let Some(instance) = slot.instance.as_mut() {
                    if let Err(err) = run_isolated("resume", || instance.resume(ctx, config)) {
                        slot.last_error = Some(err.to_string());
                    } else {
                        slot.last_error = None;
                    }
                }
            }
        }
    }

    pub fn unload_all(&mut self) {
        for slot in &mut self.slots {
            if let Some(mut instance) = slot.instance.take() {
                let _ = run_isolated("unload", || instance.unload());
            }
        }
    }

    pub fn statuses(&self) -> Vec<ModuleStatus> {
        self.slots
            .iter()
            .map(|slot| {
                let (state, active_fps, memory_bytes) = match &slot.instance {
                    Some(inst) => (
                        inst.state(),
                        inst.active_fps(),
                        inst.estimated_memory_bytes(),
                    ),
                    None if slot.last_error.is_some() => (ModuleRunState::Error, 0, 0),
                    None => (ModuleRunState::Unloaded, 0, 0),
                };

                ModuleStatus {
                    id: slot.id,
                    name: slot.display_name.to_string(),
                    enabled: slot.enabled,
                    state,
                    experimental: slot.experimental,
                    description: slot.description.to_string(),
                    active_fps,
                    memory_bytes,
                    last_error: slot.last_error.clone(),
                }
            })
            .collect()
    }

    pub fn is_loaded(&self, id: ModuleId) -> bool {
        self.index_by_id
            .get(&id)
            .and_then(|&idx| self.slots.get(idx))
            .is_some_and(|slot| slot.instance.is_some())
    }
}

impl Default for ModuleRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub fn is_module_enabled_in_config(id: ModuleId, config: &AppConfig) -> bool {
    match id {
        ModuleId::Wallpaper => config.modules.wallpaper.enabled,
        ModuleId::DesktopCompanions => config.modules.desktop_companions.enabled,
        ModuleId::Widgets => config.modules.widgets.enabled,
        ModuleId::Taskbar => config.modules.taskbar.enabled,
        ModuleId::Cursor => config.modules.cursor.enabled,
        ModuleId::Sounds => config.modules.sounds.enabled,
        ModuleId::DesktopEffects => config.modules.desktop_effects.enabled,
        ModuleId::Appearance => config.modules.appearance.enabled,
    }
}

pub fn set_module_enabled_in_config(id: ModuleId, config: &mut AppConfig, enabled: bool) {
    match id {
        ModuleId::Wallpaper => config.modules.wallpaper.enabled = enabled,
        ModuleId::DesktopCompanions => config.modules.desktop_companions.enabled = enabled,
        ModuleId::Widgets => config.modules.widgets.enabled = enabled,
        ModuleId::Taskbar => config.modules.taskbar.enabled = enabled,
        ModuleId::Cursor => config.modules.cursor.enabled = enabled,
        ModuleId::Sounds => config.modules.sounds.enabled = enabled,
        ModuleId::DesktopEffects => config.modules.desktop_effects.enabled = enabled,
        ModuleId::Appearance => config.modules.appearance.enabled = enabled,
    }
}

fn run_isolated<F>(stage: &str, f: F) -> Result<()>
where
    F: FnOnce() -> Result<()>,
{
    match panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(res) => res,
        Err(_) => Err(Theme68Error::Module {
            module: stage.to_string(),
            message: "module panicked during lifecycle call and was isolated".to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    struct DummyModule {
        state: ModuleRunState,
        unloaded_flag: Arc<AtomicBool>,
    }

    impl CustomizationModule for DummyModule {
        fn id(&self) -> ModuleId {
            ModuleId::Wallpaper
        }
        fn display_name(&self) -> &'static str {
            "Wallpaper Engine"
        }
        fn description(&self) -> &'static str {
            "Test module"
        }
        fn state(&self) -> ModuleRunState {
            self.state
        }
        fn initialize(&mut self, _ctx: &ModuleContext) -> Result<()> {
            self.state = ModuleRunState::Loaded;
            Ok(())
        }
        fn apply(&mut self, _ctx: &ModuleContext, _config: &AppConfig) -> Result<()> {
            self.state = ModuleRunState::Active;
            Ok(())
        }
        fn pause(&mut self, _reason: PauseReason) -> Result<()> {
            self.state = ModuleRunState::Paused;
            Ok(())
        }
        fn resume(&mut self, _ctx: &ModuleContext, _config: &AppConfig) -> Result<()> {
            self.state = ModuleRunState::Active;
            Ok(())
        }
        fn unload(&mut self) -> Result<()> {
            self.unloaded_flag.store(true, Ordering::SeqCst);
            self.state = ModuleRunState::Unloaded;
            Ok(())
        }
    }

    #[test]
    fn lazily_loads_and_unloads_modules() {
        let unloaded = Arc::new(AtomicBool::new(false));
        let flag_clone = Arc::clone(&unloaded);
        let mut reg = ModuleRegistry::new();
        reg.register(
            ModuleId::Wallpaper,
            "Wallpaper Engine",
            "Test",
            false,
            move || {
                Box::new(DummyModule {
                    state: ModuleRunState::Unloaded,
                    unloaded_flag: Arc::clone(&flag_clone),
                })
            },
        );

        let ctx = ModuleContext {
            paths: AppPaths::from_root(std::env::temp_dir()),
            experimental_allowed: false,
            effective_fps_cap: 30,
        };

        let mut cfg = AppConfig::default();
        reg.sync_with_config(&ctx, &cfg);
        assert!(!reg.is_loaded(ModuleId::Wallpaper));

        cfg.modules.wallpaper.enabled = true;
        reg.sync_with_config(&ctx, &cfg);
        assert!(reg.is_loaded(ModuleId::Wallpaper));

        cfg.modules.wallpaper.enabled = false;
        reg.sync_with_config(&ctx, &cfg);
        assert!(!reg.is_loaded(ModuleId::Wallpaper));
        assert!(unloaded.load(Ordering::SeqCst));
    }
}
