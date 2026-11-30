use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use theme68_common::{ModuleId, ModuleRunState, PauseReason, Result, Theme68Error};
use theme68_configuration::AppConfig;
use theme68_module_api::{CustomizationModule, ModuleContext};
use theme68_theme_engine::{WindowsChangeJournal, WindowsSettingsBackend};

/// Taskbar customization module using supported Windows personalization preferences.
/// Never patches Explorer, injects DLLs, or modifies protected system binaries.
pub struct TaskbarModule {
    state: ModuleRunState,
    backend: Arc<dyn WindowsSettingsBackend>,
    journal: Arc<Mutex<WindowsChangeJournal>>,
    journal_path: PathBuf,
}

impl TaskbarModule {
    pub fn new(
        backend: Arc<dyn WindowsSettingsBackend>,
        journal: Arc<Mutex<WindowsChangeJournal>>,
        journal_path: PathBuf,
    ) -> Self {
        Self {
            state: ModuleRunState::Unloaded,
            backend,
            journal,
            journal_path,
        }
    }
}

impl CustomizationModule for TaskbarModule {
    fn id(&self) -> ModuleId {
        ModuleId::Taskbar
    }

    fn display_name(&self) -> &'static str {
        "Taskbar Customization"
    }

    fn description(&self) -> &'static str {
        "Supported taskbar transparency and accent preferences (no Explorer injection)"
    }

    fn state(&self) -> ModuleRunState {
        self.state
    }

    fn initialize(&mut self, _ctx: &ModuleContext) -> Result<()> {
        self.state = ModuleRunState::Loaded;
        Ok(())
    }

    fn apply(&mut self, ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        let tb = &config.modules.taskbar;
        {
            let mut j = self.journal.lock().unwrap();
            j.record_dword_baseline(
                r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|EnableTransparency",
                u32::from(tb.enable_transparency),
                || self.backend.get_enable_transparency(),
            )?;
            j.record_dword_baseline(
                r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|ColorPrevalence",
                u32::from(tb.color_prevalence),
                || self.backend.get_color_prevalence(),
            )?;
            j.save(&self.journal_path)?;
        }

        self.backend.set_appearance_values(
            None,
            None,
            Some(tb.enable_transparency),
            Some(tb.color_prevalence),
            None,
            None,
        )?;

        if tb.experimental_blur_tint {
            if !ctx.experimental_allowed {
                return Err(Theme68Error::Unsupported(
                    "Experimental taskbar blur tint requires opt-in in Settings; supported transparency settings were still applied".into(),
                ));
            }
            return Err(Theme68Error::Unsupported(
                "Custom taskbar blur tinting is unsupported without Explorer hooking on modern Windows 11 builds".into(),
            ));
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
        self.state = ModuleRunState::Unloaded;
        Ok(())
    }
}
