use crate::error::{Result, Theme68Error};
use crate::{APP_NAME, CORE_EXE_NAME, UI_EXE_NAME};
use std::fs;
use std::path::{Path, PathBuf};

/// Standard application directory layout for configuration, themes, backups, logs, and caches.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_root: PathBuf,
    pub config_dir: PathBuf,
    pub themes_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub state_dir: PathBuf,
    pub exe_dir: PathBuf,
}

impl AppPaths {
    /// Resolves default per-user paths under `%LOCALAPPDATA%\theme68` (or fallback).
    pub fn resolve_default() -> Result<Self> {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
            .unwrap_or_else(std::env::temp_dir)
            .join(APP_NAME);

        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));

        Ok(Self::from_root_and_exe(base, exe_dir))
    }

    /// Creates an [`AppPaths`] rooted at a custom directory (primarily for tests).
    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root_buf = root.as_ref().to_path_buf();
        Self::from_root_and_exe(root_buf.clone(), root_buf)
    }

    fn from_root_and_exe(data_root: PathBuf, exe_dir: PathBuf) -> Self {
        Self {
            config_dir: data_root.join("config"),
            themes_dir: data_root.join("themes"),
            cache_dir: data_root.join("cache"),
            backups_dir: data_root.join("backups"),
            logs_dir: data_root.join("logs"),
            state_dir: data_root.join("state"),
            data_root,
            exe_dir,
        }
    }

    /// Ensures all required writable directories exist.
    pub fn ensure_dirs(&self) -> Result<()> {
        for dir in [
            &self.data_root,
            &self.config_dir,
            &self.themes_dir,
            &self.cache_dir,
            &self.backups_dir,
            &self.logs_dir,
            &self.state_dir,
        ] {
            fs::create_dir_all(dir).map_err(Theme68Error::Io)?;
        }
        Ok(())
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn last_known_good_config_file(&self) -> PathBuf {
        self.config_dir.join("config.lkg.toml")
    }

    pub fn journal_file(&self) -> PathBuf {
        self.backups_dir.join("windows_journal.json")
    }

    pub fn core_executable(&self) -> PathBuf {
        self.exe_dir.join(CORE_EXE_NAME)
    }

    pub fn ui_executable(&self) -> PathBuf {
        self.exe_dir.join(UI_EXE_NAME)
    }
}
