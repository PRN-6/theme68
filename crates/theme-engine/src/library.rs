use crate::archive::{export_theme_archive, import_theme_archive};
use crate::manifest::{migrate_manifest_json, ThemeAssetEntry, ThemeManifest};
use std::fs;
use std::path::{Path, PathBuf};
use theme68_common::{
    write_atomic, AppPaths, ModuleId, Result, Theme68Error, ThemeSummary,
    CURRENT_THEME_SCHEMA_VERSION, MANIFEST_FILENAME,
};
use theme68_configuration::{AppConfig, ModulesConfig};
use theme68_module_api::is_module_enabled_in_config;
use theme68_security::{
    sanitize_id, sha256_hex, validate_asset_bytes, ArchiveSecurityLimits, AssetKind,
};

/// Manages installed user themes and built-in sample themes.
#[derive(Debug, Clone)]
pub struct ThemeLibrary {
    user_themes_dir: PathBuf,
    builtin_themes_dir: Option<PathBuf>,
}

impl ThemeLibrary {
    pub fn new(paths: &AppPaths) -> Self {
        let builtin = find_builtin_themes_dir(&paths.exe_dir);
        Self {
            user_themes_dir: paths.themes_dir.clone(),
            builtin_themes_dir: builtin,
        }
    }

    pub fn with_dirs(user_themes_dir: PathBuf, builtin_themes_dir: Option<PathBuf>) -> Self {
        Self {
            user_themes_dir,
            builtin_themes_dir,
        }
    }

    pub fn list_themes(&self, active_theme_id: Option<&str>) -> Vec<ThemeSummary> {
        let mut results = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for (dir, built_in) in [
            (Some(&self.user_themes_dir), false),
            (self.builtin_themes_dir.as_ref(), true),
        ] {
            let Some(root) = dir else {
                continue;
            };
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if name.starts_with('.') {
                    continue;
                }
                if let Ok(manifest) = load_manifest_from_dir(&path) {
                    if seen.insert(manifest.id.clone()) {
                        let preview = manifest
                            .preview_image
                            .as_ref()
                            .map(|p| path.join(p).to_string_lossy().to_string());
                        results.push(ThemeSummary {
                            is_active: active_theme_id == Some(manifest.id.as_str()),
                            built_in,
                            id: manifest.id,
                            name: manifest.name,
                            author: manifest.author,
                            description: manifest.description,
                            version: manifest.version,
                            schema_version: manifest.schema_version,
                            preview_image_path: preview,
                            enabled_modules: manifest.enabled_modules,
                            performance_profile: manifest.performance_profile,
                        });
                    }
                }
            }
        }

        results.sort_by(|a, b| a.name.cmp(&b.name));
        results
    }

    pub fn load_theme(&self, theme_id: &str) -> Result<(PathBuf, ThemeManifest, bool)> {
        sanitize_id(theme_id)?;
        let user_dir = self.user_themes_dir.join(theme_id);
        if user_dir.join(MANIFEST_FILENAME).exists() {
            let manifest = load_manifest_from_dir(&user_dir)?;
            return Ok((user_dir, manifest, false));
        }
        if let Some(builtin_root) = &self.builtin_themes_dir {
            let builtin_dir = builtin_root.join(theme_id);
            if builtin_dir.join(MANIFEST_FILENAME).exists() {
                let manifest = load_manifest_from_dir(&builtin_dir)?;
                return Ok((builtin_dir, manifest, true));
            }
        }
        Err(Theme68Error::NotFound(format!(
            "theme pack '{theme_id}' was not found"
        )))
    }

    pub fn import_archive(&self, archive_path: &Path) -> Result<ThemeManifest> {
        import_theme_archive(
            archive_path,
            &self.user_themes_dir,
            ArchiveSecurityLimits::default(),
        )
    }

    pub fn export_archive(&self, theme_id: &str, dest_path: &Path) -> Result<()> {
        let (dir, _, _) = self.load_theme(theme_id)?;
        export_theme_archive(&dir, dest_path)
    }

    /// Creates a self-contained theme pack from the active `AppConfig`, copying referenced
    /// local assets into `assets/` and recording SHA-256 digests.
    pub fn create_from_config(
        &self,
        theme_id: &str,
        name: &str,
        author: &str,
        description: &str,
        config: &AppConfig,
    ) -> Result<ThemeManifest> {
        sanitize_id(theme_id)?;
        if name.trim().is_empty() || name.len() > 80 {
            return Err(Theme68Error::Validation(
                "theme name must be 1..=80 characters".into(),
            ));
        }
        let target_dir = self.user_themes_dir.join(theme_id);
        if target_dir.exists() {
            return Err(Theme68Error::Theme(format!(
                "theme '{theme_id}' already exists"
            )));
        }

        let staging = super::archive::new_staging(&self.user_themes_dir)?;
        let assets_dir = staging.path().join("assets");
        fs::create_dir(&assets_dir)?;

        let mut mod_cfg = config.modules.clone();
        let mut assets = Vec::new();
        let limits = ArchiveSecurityLimits::default();
        let mut remaining = limits.max_total_uncompressed_bytes;
        let mut seen = std::collections::HashSet::new();
        crate::manifest::map_asset_paths(&mut mod_cfg, |source, kind| {
            let src = Path::new(source);
            let bytes = theme68_security::read_bounded(src, limits.max_entry_bytes)?;
            validate_asset_bytes(src, &bytes, AssetKind::from(kind))?;
            let digest = sha256_hex(&bytes);
            let ext = theme68_security::validate_asset_extension(src, kind.into())?;
            let rel = format!("assets/{digest}.{ext}");
            if seen.insert(rel.clone()) {
                remaining = remaining.checked_sub(bytes.len() as u64).ok_or_else(|| {
                    Theme68Error::Validation("theme assets exceed pack budget".into())
                })?;
                if seen.len() >= limits.max_entries {
                    return Err(Theme68Error::Validation("too many theme assets".into()));
                }
                write_atomic(&staging.path().join(&rel), &bytes)?;
                assets.push(ThemeAssetEntry {
                    relative_path: rel.clone(),
                    kind,
                    sha256: digest,
                    size_bytes: bytes.len() as u64,
                });
            }
            Ok(rel)
        })?;

        let enabled_modules: Vec<ModuleId> = ModuleId::ALL
            .into_iter()
            .filter(|id| is_module_enabled_in_config(*id, config))
            .collect();

        let preview_image = mod_cfg.wallpaper.static_path.clone();
        let manifest = ThemeManifest {
            schema_version: CURRENT_THEME_SCHEMA_VERSION,
            id: theme_id.to_string(),
            name: name.trim().to_string(),
            author: author.trim().to_string(),
            description: description.trim().to_string(),
            version: "1.0.0".to_string(),
            preview_image,
            min_app_version: "0.1.0".to_string(),
            supported_windows: vec!["win10".to_string(), "win11".to_string()],
            enabled_modules,
            module_configs: mod_cfg,
            performance_profile: config.performance.profile,
            assets,
        };

        manifest.validate(staging.path())?;
        write_atomic(
            &staging.path().join(MANIFEST_FILENAME),
            &serde_json::to_vec_pretty(&manifest)?,
        )?;
        fs::rename(staging.path(), &target_dir)?;
        Ok(manifest)
    }

    pub fn duplicate_theme(
        &self,
        source_id: &str,
        new_id: &str,
        new_name: &str,
    ) -> Result<ThemeManifest> {
        sanitize_id(new_id)?;
        let (src_dir, mut manifest, _) = self.load_theme(source_id)?;
        let dest_dir = self.user_themes_dir.join(new_id);
        if dest_dir.exists() {
            return Err(Theme68Error::Theme(format!(
                "theme '{new_id}' already exists"
            )));
        }
        let staging = super::archive::new_staging(&self.user_themes_dir)?;
        copy_dir_recursive(&src_dir, staging.path())?;
        manifest.id = new_id.to_string();
        manifest.name = new_name.trim().to_string();
        manifest.validate(staging.path())?;
        write_atomic(
            &staging.path().join(MANIFEST_FILENAME),
            &serde_json::to_vec_pretty(&manifest)?,
        )?;
        fs::rename(staging.path(), &dest_dir)?;
        Ok(manifest)
    }

    pub fn edit_theme(
        &self,
        theme_id: &str,
        name: &str,
        author: &str,
        description: &str,
    ) -> Result<ThemeManifest> {
        sanitize_id(theme_id)?;
        let (dir, mut manifest, built_in) = self.load_theme(theme_id)?;
        if built_in {
            return Err(Theme68Error::Theme(
                "built-in sample themes cannot be edited directly; duplicate to customize".into(),
            ));
        }
        manifest.name = name.trim().to_string();
        manifest.author = author.trim().to_string();
        manifest.description = description.trim().to_string();
        manifest.validate(&dir)?;
        write_atomic(
            &dir.join(MANIFEST_FILENAME),
            &serde_json::to_vec_pretty(&manifest)?,
        )?;
        Ok(manifest)
    }

    pub fn delete_theme(&self, theme_id: &str) -> Result<()> {
        sanitize_id(theme_id)?;
        let user_dir = self.user_themes_dir.join(theme_id);
        if user_dir.exists() {
            fs::remove_dir_all(user_dir)?;
            return Ok(());
        }
        if let Some(builtin_root) = &self.builtin_themes_dir {
            if builtin_root.join(theme_id).exists() {
                return Err(Theme68Error::Theme(
                    "built-in sample themes cannot be deleted; duplicate to customize".into(),
                ));
            }
        }
        Err(Theme68Error::NotFound(format!(
            "theme '{theme_id}' not found"
        )))
    }

    /// Resolves a theme manifest into an updated `AppConfig` ready for atomic application.
    pub fn prepare_config_for_theme(
        &self,
        theme_id: &str,
        current: &AppConfig,
    ) -> Result<(AppConfig, ThemeManifest)> {
        let (dir, manifest, _) = self.load_theme(theme_id)?;
        let resolved_modules: ModulesConfig = manifest.resolve_module_configs(&dir)?;
        let mut next = current.clone();
        next.general.active_theme_id = Some(manifest.id.clone());
        next.performance.profile = manifest.performance_profile;
        next.modules = resolved_modules;
        next.sanitize();
        Ok((next, manifest))
    }
}

fn load_manifest_from_dir(dir: &Path) -> Result<ThemeManifest> {
    theme68_security::reject_link(dir)?;
    let path = dir.join(MANIFEST_FILENAME);
    theme68_security::reject_link(&path)?;
    let bytes =
        theme68_security::read_bounded(&path, ArchiveSecurityLimits::default().max_entry_bytes)?;
    let manifest = migrate_manifest_json(&bytes)?;
    manifest.validate(dir)?;
    Ok(manifest)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    theme68_security::reject_link(src)?;
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let p = entry.path();
        let target = dst.join(entry.file_name());
        theme68_security::reject_link(&p)?;
        if p.is_dir() {
            copy_dir_recursive(&p, &target)?;
        } else {
            fs::copy(&p, &target)?;
        }
    }
    Ok(())
}

fn find_builtin_themes_dir(exe_dir: &Path) -> Option<PathBuf> {
    let direct = exe_dir.join("assets").join("themes");
    if direct.is_dir() {
        return Some(direct);
    }
    for ancestor in exe_dir.ancestors().take(5) {
        let candidate = ancestor.join("assets").join("themes");
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}
