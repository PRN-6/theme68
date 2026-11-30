use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use theme68_common::{ModuleId, ModuleRunState, PauseReason, Result, Theme68Error};
use theme68_configuration::AppConfig;
use theme68_module_api::{CustomizationModule, ModuleContext};
use theme68_security::{validate_asset_bytes, AssetKind};
use theme68_theme_engine::{WindowsChangeJournal, WindowsSettingsBackend};

/// System Sounds module validating `.wav` packs and journaling original scheme mappings.
pub struct SoundsModule {
    state: ModuleRunState,
    backend: Arc<dyn WindowsSettingsBackend>,
    journal: Arc<Mutex<WindowsChangeJournal>>,
    journal_path: PathBuf,
}

impl SoundsModule {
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

    pub fn preview_wav(wav_path: &Path) -> Result<()> {
        let bytes = theme68_security::read_bounded(
            wav_path,
            theme68_security::ArchiveSecurityLimits::default().max_entry_bytes,
        )?;
        validate_asset_bytes(wav_path, &bytes, AssetKind::Sound)?;
        #[cfg(windows)]
        {
            theme68_windows_integration::preview_wav_sound(wav_path)?;
        }
        Ok(())
    }
}

impl CustomizationModule for SoundsModule {
    fn id(&self) -> ModuleId {
        ModuleId::Sounds
    }

    fn display_name(&self) -> &'static str {
        "System Sounds"
    }

    fn description(&self) -> &'static str {
        "Validated WAV sound scheme mappings with preview and transactional rollback"
    }

    fn state(&self) -> ModuleRunState {
        self.state
    }

    fn initialize(&mut self, _ctx: &ModuleContext) -> Result<()> {
        self.state = ModuleRunState::Loaded;
        Ok(())
    }

    fn apply(&mut self, _ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        for ev in &config.modules.sounds.events {
            if ev.event_name.trim().is_empty()
                || !ev
                    .event_name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
            {
                return Err(Theme68Error::Validation(format!(
                    "invalid Windows sound event name '{}'",
                    ev.event_name
                )));
            }
            let wav = Path::new(&ev.wav_path);
            let bytes = theme68_security::read_bounded(
                wav,
                theme68_security::ArchiveSecurityLimits::default().max_entry_bytes,
            )?;
            validate_asset_bytes(wav, &bytes, AssetKind::Sound)?;
        }

        {
            let mut j = self.journal.lock().unwrap();
            for ev in &config.modules.sounds.events {
                j.record_sound_baseline(&ev.event_name, &ev.wav_path, self.backend.as_ref())?;
            }
            j.save(&self.journal_path)?;
        }

        for ev in &config.modules.sounds.events {
            self.backend
                .set_sound_event(&ev.event_name, Some(&ev.wav_path))?;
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
