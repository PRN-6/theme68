use crate::schema::AppConfig;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use theme68_common::{write_atomic, AppPaths, Result, Theme68Error};
use tracing::warn;

/// Outcome of loading configuration from disk, indicating whether recovery occurred.
#[derive(Debug, Clone)]
pub struct ConfigLoadOutcome {
    pub config: AppConfig,
    pub recovered_from_lkg: bool,
    pub reset_to_defaults: bool,
    pub warning: Option<String>,
}

/// Crash-safe TOML configuration store with last-known-good fallback.
#[derive(Debug, Clone)]
pub struct ConfigStore {
    primary_path: PathBuf,
    lkg_path: PathBuf,
}

impl ConfigStore {
    pub fn from_paths(paths: &AppPaths) -> Self {
        Self {
            primary_path: paths.config_file(),
            lkg_path: paths.last_known_good_config_file(),
        }
    }

    /// Loads configuration with automatic recovery from `config.lkg.toml` or defaults.
    pub fn load(&self) -> Result<ConfigLoadOutcome> {
        if !self.primary_path.exists() {
            if self.lkg_path.exists() {
                if let Ok(mut lkg) = self.read_toml(&self.lkg_path) {
                    lkg.sanitize();
                    self.save(&lkg)?;
                    return Ok(ConfigLoadOutcome {
                        config: lkg,
                        recovered_from_lkg: true,
                        reset_to_defaults: false,
                        warning: Some(
                            "Primary config missing; recovered from last-known-good backup."
                                .to_string(),
                        ),
                    });
                }
            }
            let mut defaults = AppConfig::default();
            defaults.sanitize();
            self.save(&defaults)?;
            return Ok(ConfigLoadOutcome {
                config: defaults,
                recovered_from_lkg: false,
                reset_to_defaults: true,
                warning: None,
            });
        }

        match self.read_toml(&self.primary_path) {
            Ok(mut cfg) => {
                cfg.sanitize();
                Ok(ConfigLoadOutcome {
                    config: cfg,
                    recovered_from_lkg: false,
                    reset_to_defaults: false,
                    warning: None,
                })
            }
            Err(primary_err) => {
                warn!("Primary config corrupt: {primary_err}");
                self.quarantine_corrupt_primary();

                if self.lkg_path.exists() {
                    if let Ok(mut lkg) = self.read_toml(&self.lkg_path) {
                        lkg.sanitize();
                        self.save(&lkg)?;
                        return Ok(ConfigLoadOutcome {
                            config: lkg,
                            recovered_from_lkg: true,
                            reset_to_defaults: false,
                            warning: Some(format!(
                                "Primary config was corrupted ({primary_err}); restored last-known-good configuration."
                            )),
                        });
                    }
                }

                let mut defaults = AppConfig::default();
                defaults.sanitize();
                self.save(&defaults)?;
                Ok(ConfigLoadOutcome {
                    config: defaults,
                    recovered_from_lkg: false,
                    reset_to_defaults: true,
                    warning: Some(format!(
                        "Primary and backup configs could not be read ({primary_err}); reset to safe defaults."
                    )),
                })
            }
        }
    }

    /// Sanitizes and atomically writes both `config.toml` and `config.lkg.toml`.
    pub fn save(&self, config: &AppConfig) -> Result<()> {
        let mut clean = config.clone();
        clean.sanitize();
        let serialized = toml::to_string_pretty(&clean)
            .map_err(|e| Theme68Error::Config(format!("failed to serialize TOML config: {e}")))?;
        write_atomic(&self.primary_path, serialized.as_bytes())?;
        write_atomic(&self.lkg_path, serialized.as_bytes())?;
        Ok(())
    }

    fn read_toml(&self, path: &PathBuf) -> Result<AppConfig> {
        let text = fs::read_to_string(path)?;
        toml::from_str::<AppConfig>(&text).map_err(|e| {
            Theme68Error::Config(format!("TOML parse error in {}: {e}", path.display()))
        })
    }

    fn quarantine_corrupt_primary(&self) {
        if let Some(parent) = self.primary_path.parent() {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let corrupt_copy = parent.join(format!("config.corrupt.{ts}.toml"));
            let _ = fs::rename(&self.primary_path, corrupt_copy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovers_from_lkg_when_primary_is_corrupted() {
        let root = std::env::temp_dir().join(format!("theme68_cfg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = AppPaths::from_root(&root);
        paths.ensure_dirs().unwrap();
        let store = ConfigStore::from_paths(&paths);

        let mut cfg = AppConfig::default();
        cfg.performance.profile = theme68_common::PerformanceProfile::Ultra;
        cfg.performance.ultra_fps_cap = 999; // Should clamp to 144.
        store.save(&cfg).unwrap();

        // Corrupt primary config.
        fs::write(paths.config_file(), b"not = [valid toml").unwrap();

        let outcome = store.load().unwrap();
        assert!(outcome.recovered_from_lkg);
        assert_eq!(
            outcome.config.performance.profile,
            theme68_common::PerformanceProfile::Ultra
        );
        assert_eq!(outcome.config.performance.ultra_fps_cap, 144);

        let _ = fs::remove_dir_all(&root);
    }
}
