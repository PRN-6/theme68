use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use theme68_common::{ModuleId, ModuleRunState, PauseReason, Result};
use theme68_configuration::AppConfig;
use theme68_module_api::{CustomizationModule, ModuleContext};
use theme68_security::{validate_asset_bytes, AssetKind};
use theme68_theme_engine::{WindowsChangeJournal, WindowsSettingsBackend};

/// Cursor theme module validating `.cur` / `.ani` assets before applying system cursor roles.
pub struct CursorModule {
    state: ModuleRunState,
    backend: Arc<dyn WindowsSettingsBackend>,
    journal: Arc<Mutex<WindowsChangeJournal>>,
    journal_path: PathBuf,
}

impl CursorModule {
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

impl CustomizationModule for CursorModule {
    fn id(&self) -> ModuleId {
        ModuleId::Cursor
    }

    fn display_name(&self) -> &'static str {
        "Cursor Packs"
    }

    fn description(&self) -> &'static str {
        "Validated static (.cur) and animated (.ani) system cursor role mappings"
    }

    fn state(&self) -> ModuleRunState {
        self.state
    }

    fn initialize(&mut self, _ctx: &ModuleContext) -> Result<()> {
        self.state = ModuleRunState::Loaded;
        Ok(())
    }

    fn apply(&mut self, _ctx: &ModuleContext, config: &AppConfig) -> Result<()> {
        let roles_cfg = &config.modules.cursor.roles;
        let mappings: [(&str, Option<&str>); 7] = [
            ("Arrow", roles_cfg.arrow.as_deref()),
            ("Hand", roles_cfg.hand.as_deref()),
            ("IBeam", roles_cfg.ibeam.as_deref()),
            ("Wait", roles_cfg.wait.as_deref()),
            ("AppStarting", roles_cfg.app_starting.as_deref()),
            ("Crosshair", roles_cfg.crosshair.as_deref()),
            ("SizeAll", roles_cfg.size_all.as_deref()),
        ];

        for (_role, path_opt) in mappings {
            if let Some(path_str) = path_opt {
                let p = Path::new(path_str);
                let bytes = theme68_security::read_bounded(
                    p,
                    theme68_security::ArchiveSecurityLimits::default().max_entry_bytes,
                )?;
                validate_asset_bytes(p, &bytes, AssetKind::Cursor)?;
            }
        }

        {
            let mut j = self.journal.lock().unwrap();
            for (role, path_opt) in mappings {
                if let Some(path) = path_opt {
                    j.record_cursor_baseline(role, path, self.backend.as_ref())?;
                }
            }
            j.save(&self.journal_path)?;
        }

        self.backend.set_cursor_roles(&mappings)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use theme68_theme_engine::InMemoryWindowsBackend;

    #[test]
    fn rejects_invalid_cursor_file_before_mutating_system() {
        let dir = std::env::temp_dir().join(format!("theme68_cur_mod_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let fake_cur = dir.join("bad.cur");
        std::fs::write(&fake_cur, b"MZ-not-a-cursor").unwrap();

        let backend = Arc::new(InMemoryWindowsBackend::default());
        let journal = Arc::new(Mutex::new(WindowsChangeJournal::default()));
        let mut module = CursorModule::new(backend.clone(), journal, dir.join("journal.json"));

        let ctx = ModuleContext {
            paths: theme68_common::AppPaths::from_root(&dir),
            experimental_allowed: false,
            effective_fps_cap: 30,
        };
        let mut cfg = AppConfig::default();
        cfg.modules.cursor.enabled = true;
        cfg.modules.cursor.roles.arrow = Some(fake_cur.to_string_lossy().to_string());

        assert!(module.apply(&ctx, &cfg).is_err());
        assert!(backend.get_cursor_role("Arrow").unwrap().is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
