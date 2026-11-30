use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use theme68_common::{ModuleId, ModuleRunState, PauseReason, Result};
use theme68_configuration::AppConfig;
use theme68_module_api::{CustomizationModule, ModuleContext};
use theme68_theme_engine::{WindowsChangeJournal, WindowsSettingsBackend};

/// Windows Appearance module managing supported light/dark mode, accent colors,
/// transparency, and desktop icon visibility with transactional restoration.
pub struct AppearanceModule {
    state: ModuleRunState,
    backend: Arc<dyn WindowsSettingsBackend>,
    journal: Arc<Mutex<WindowsChangeJournal>>,
    journal_path: PathBuf,
}

impl AppearanceModule {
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

impl CustomizationModule for AppearanceModule {
    fn id(&self) -> ModuleId {
        ModuleId::Appearance
    }

    fn display_name(&self) -> &'static str {
        "Windows Appearance"
    }

    fn description(&self) -> &'static str {
        "Supported Windows light/dark modes, accent color, transparency, and desktop icons"
    }

    fn state(&self) -> ModuleRunState {
        self.state
    }

    fn initialize(&mut self, _ctx: &ModuleContext) -> Result<()> {
        self.state = ModuleRunState::Loaded;
        Ok(())
    }

    fn apply(&mut self, _ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        let app = &config.modules.appearance;
        {
            let mut j = self.journal.lock().unwrap();
            if app.apps_light_theme.is_some() {
                j.record_dword_baseline(
                    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|AppsUseLightTheme",
                    || self.backend.get_apps_light_theme(),
                )?;
            }
            if app.system_light_theme.is_some() {
                j.record_dword_baseline(
                    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|SystemUsesLightTheme",
                    || self.backend.get_system_light_theme(),
                )?;
            }
            if app.transparency_enabled.is_some() {
                j.record_dword_baseline(
                    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|EnableTransparency",
                    || self.backend.get_enable_transparency(),
                )?;
            }
            if app.accent_color_hex.is_some() {
                j.record_dword_baseline(r"Software\Microsoft\Windows\DWM|AccentColor", || {
                    self.backend.get_dwm_accent_color()
                })?;
                j.record_dword_baseline(
                    r"Software\Microsoft\Windows\DWM|ColorizationColor",
                    || self.backend.get_dwm_colorization_color(),
                )?;
            }
            if app.show_desktop_icons.is_some() {
                j.record_dword_baseline(
                    r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel|{59031a47-3f72-44a7-89c5-5595fe6b30ee}",
                    || self.backend.get_desktop_icon_hidden(),
                )?;
            }
            j.save(&self.journal_path)?;
        }

        self.backend.set_appearance_values(
            app.apps_light_theme,
            app.system_light_theme,
            app.transparency_enabled,
            None,
            app.accent_color_hex.as_deref(),
            app.show_desktop_icons,
        )?;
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
