use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use theme68_common::{
    ModuleId, ModuleRunState, PauseReason, Result, Theme68Error, WallpaperFitMode,
};
use theme68_configuration::{AppConfig, WallpaperMode};
use theme68_module_api::{CustomizationModule, ModuleContext};
use theme68_security::{validate_asset_bytes, AssetKind};
use theme68_theme_engine::{WindowsChangeJournal, WindowsSettingsBackend};

/// Wallpaper Engine module supporting static, slideshow, light/dark auto-switching,
/// multi-monitor configurations, and opt-in animated hosting fallback.
pub struct WallpaperModule {
    state: ModuleRunState,
    backend: Arc<dyn WindowsSettingsBackend>,
    journal: Arc<Mutex<WindowsChangeJournal>>,
    journal_path: PathBuf,
    last_applied: Option<(PathBuf, WallpaperFitMode)>,
    slideshow_index: usize,
    last_slide_at: Instant,
}

impl WallpaperModule {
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
            last_applied: None,
            slideshow_index: 0,
            last_slide_at: Instant::now(),
        }
    }

    fn apply_validated_static(&mut self, path: &Path, fit: WallpaperFitMode) -> Result<()> {
        if self
            .last_applied
            .as_ref()
            .is_some_and(|(p, f)| p == path && *f == fit)
        {
            return Ok(());
        }
        let bytes = theme68_security::read_bounded(
            path,
            theme68_security::ArchiveSecurityLimits::default().max_entry_bytes,
        )?;
        validate_asset_bytes(path, &bytes, AssetKind::Image)?;
        {
            let mut j = self.journal.lock().unwrap();
            j.record_wallpaper_baseline(Some(path), self.backend.as_ref())?;
            j.save(&self.journal_path)?;
        }
        self.backend.set_wallpaper(path, fit)?;
        self.last_applied = Some((path.to_path_buf(), fit));
        Ok(())
    }

    fn resolve_target_path(
        &mut self,
        config: &AppConfig,
        experimental_allowed: bool,
    ) -> Option<PathBuf> {
        let wp = &config.modules.wallpaper;
        match wp.mode {
            WallpaperMode::Static => wp.static_path.as_ref().map(PathBuf::from),
            WallpaperMode::LightDarkAuto => {
                #[cfg(windows)]
                let light = theme68_windows_integration::is_apps_light_theme();
                #[cfg(not(windows))]
                let light = false;
                if light {
                    wp.light_path
                        .as_ref()
                        .or(wp.static_path.as_ref())
                        .map(PathBuf::from)
                } else {
                    wp.dark_path
                        .as_ref()
                        .or(wp.static_path.as_ref())
                        .map(PathBuf::from)
                }
            }
            WallpaperMode::Slideshow => {
                if wp.slideshow_paths.is_empty() {
                    return wp.static_path.as_ref().map(PathBuf::from);
                }
                let interval = Duration::from_secs(wp.slideshow_interval_secs.max(10));
                if self.last_slide_at.elapsed() >= interval {
                    self.slideshow_index = (self.slideshow_index + 1) % wp.slideshow_paths.len();
                    self.last_slide_at = Instant::now();
                }
                wp.slideshow_paths
                    .get(self.slideshow_index % wp.slideshow_paths.len())
                    .map(PathBuf::from)
            }
            WallpaperMode::AnimatedExperimental => {
                if !experimental_allowed {
                    // Safe fallback to static wallpaper when experimental hosting is not opted in.
                    return wp.static_path.as_ref().map(PathBuf::from);
                }
                wp.static_path.as_ref().map(PathBuf::from)
            }
        }
    }
}

impl CustomizationModule for WallpaperModule {
    fn id(&self) -> ModuleId {
        ModuleId::Wallpaper
    }

    fn display_name(&self) -> &'static str {
        "Wallpaper Engine"
    }

    fn description(&self) -> &'static str {
        "Static, slideshow, light/dark, and multi-monitor wallpaper management"
    }

    fn state(&self) -> ModuleRunState {
        self.state
    }

    fn initialize(&mut self, _ctx: &ModuleContext) -> Result<()> {
        self.state = ModuleRunState::Loaded;
        Ok(())
    }

    fn apply(&mut self, ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        let wp = &config.modules.wallpaper;
        if let Some(target) = self.resolve_target_path(config, ctx.experimental_allowed) {
            self.apply_validated_static(&target, wp.fit)?;
        } else if !wp.per_monitor.is_empty() {
            let mut j = self.journal.lock().unwrap();
            j.record_wallpaper_baseline(None, self.backend.as_ref())?;
            j.save(&self.journal_path)?;
        }

        #[cfg(windows)]
        for entry in &wp.per_monitor {
            let img = Path::new(&entry.image_path);
            let bytes = theme68_security::read_bounded(
                img,
                theme68_security::ArchiveSecurityLimits::default().max_entry_bytes,
            )?;
            validate_asset_bytes(img, &bytes, AssetKind::Image)?;
            theme68_windows_integration::set_monitor_wallpaper(&entry.monitor_id, img, entry.fit)?;
        }

        if wp.mode == WallpaperMode::AnimatedExperimental && !ctx.experimental_allowed {
            return Err(Theme68Error::Unsupported(
                "Animated wallpaper hosting requires enabling experimental features; static fallback applied".into(),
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
        self.last_applied = None;
        self.state = ModuleRunState::Unloaded;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use theme68_theme_engine::InMemoryWindowsBackend;

    #[test]
    fn applies_validated_static_wallpaper_once_and_journals_baseline() {
        let base = std::env::temp_dir().join(format!("theme68_wp_mod_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let png = base.join("wp.png");
        std::fs::write(&png, b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR").unwrap();

        let backend = Arc::new(InMemoryWindowsBackend::default());
        backend.state.lock().unwrap().wallpaper = Some("C:\\original.png".into());
        let journal = Arc::new(Mutex::new(WindowsChangeJournal::default()));
        let jpath = base.join("journal.json");

        let mut module = WallpaperModule::new(backend.clone(), journal.clone(), jpath);
        let ctx = ModuleContext {
            paths: theme68_common::AppPaths::from_root(&base),
            experimental_allowed: false,
            effective_fps_cap: 30,
        };
        let mut cfg = AppConfig::default();
        cfg.modules.wallpaper.enabled = true;
        cfg.modules.wallpaper.static_path = Some(png.to_string_lossy().to_string());

        module.initialize(&ctx).unwrap();
        module.apply(&ctx, &cfg).unwrap();
        assert_eq!(module.state(), ModuleRunState::Active);
        assert_eq!(
            journal
                .lock()
                .unwrap()
                .wallpaper
                .as_ref()
                .unwrap()
                .as_deref(),
            Some("C:\\original.png")
        );
        assert_eq!(
            backend.get_wallpaper().unwrap().as_deref(),
            Some(png.to_string_lossy().as_ref())
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
