use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use theme68_common::{
    ModuleId, PerformanceProfile, Result, Theme68Error, APP_VERSION, CURRENT_THEME_SCHEMA_VERSION,
};
use theme68_configuration::ModulesConfig;
use theme68_security::{safe_join_under, sanitize_id, AssetKind};

/// Asset entry declared in a `.theme68` manifest with SHA-256 integrity hash.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeAssetEntry {
    pub relative_path: String,
    pub kind: ThemeAssetKind,
    pub sha256: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeAssetKind {
    Image,
    Cursor,
    Sound,
}

impl From<ThemeAssetKind> for AssetKind {
    fn from(val: ThemeAssetKind) -> Self {
        match val {
            ThemeAssetKind::Image => AssetKind::Image,
            ThemeAssetKind::Cursor => AssetKind::Cursor,
            ThemeAssetKind::Sound => AssetKind::Sound,
        }
    }
}

/// Declarative, data-only `.theme68` pack manifest (`theme.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub version: String,
    pub preview_image: Option<String>,
    pub min_app_version: String,
    pub supported_windows: Vec<String>,
    pub enabled_modules: Vec<ModuleId>,
    pub module_configs: ModulesConfig,
    pub performance_profile: PerformanceProfile,
    pub assets: Vec<ThemeAssetEntry>,
}

impl ThemeManifest {
    /// Validates all manifest fields, version compatibility, and relative asset paths.
    pub fn validate(&self, pack_root: &Path) -> Result<()> {
        sanitize_id(&self.id)?;
        if self.schema_version == 0 || self.schema_version > CURRENT_THEME_SCHEMA_VERSION {
            return Err(Theme68Error::Theme(format!(
                "unsupported theme schema_version {} (supported: 1..={CURRENT_THEME_SCHEMA_VERSION})",
                self.schema_version
            )));
        }
        if self.name.trim().is_empty() || self.name.len() > 80 {
            return Err(Theme68Error::Validation(
                "theme name must be 1..=80 characters".to_string(),
            ));
        }
        if self.author.trim().is_empty() || self.author.len() > 80 {
            return Err(Theme68Error::Validation(
                "theme author must be 1..=80 characters".to_string(),
            ));
        }
        if !is_app_version_compatible(&self.min_app_version, APP_VERSION) {
            return Err(Theme68Error::Theme(format!(
                "theme requires app version >= {} (current: {APP_VERSION})",
                self.min_app_version
            )));
        }

        if let Some(preview) = &self.preview_image {
            let _ = safe_join_under(pack_root, preview)?;
        }

        for asset in &self.assets {
            let _ = safe_join_under(pack_root, &asset.relative_path)?;
        }

        // Validate any relative asset paths embedded in module configs stay within `pack_root`.
        if let Some(p) = &self.module_configs.wallpaper.static_path {
            let _ = safe_join_under(pack_root, p)?;
        }
        if let Some(p) = &self.module_configs.wallpaper.light_path {
            let _ = safe_join_under(pack_root, p)?;
        }
        if let Some(p) = &self.module_configs.wallpaper.dark_path {
            let _ = safe_join_under(pack_root, p)?;
        }
        for p in &self.module_configs.wallpaper.slideshow_paths {
            let _ = safe_join_under(pack_root, p)?;
        }
        for entry in &self.module_configs.wallpaper.per_monitor {
            let _ = safe_join_under(pack_root, &entry.image_path)?;
        }
        if let Some(p) = &self.module_configs.wallpaper.animated_asset_path {
            let _ = safe_join_under(pack_root, p)?;
        }
        for ch in &self.module_configs.desktop_companions.characters {
            if let Some(p) = &ch.sprite_sheet_path {
                let _ = safe_join_under(pack_root, p)?;
            }
        }
        for p in [
            &self.module_configs.cursor.roles.arrow,
            &self.module_configs.cursor.roles.hand,
            &self.module_configs.cursor.roles.ibeam,
            &self.module_configs.cursor.roles.wait,
            &self.module_configs.cursor.roles.app_starting,
            &self.module_configs.cursor.roles.crosshair,
            &self.module_configs.cursor.roles.size_all,
        ]
        .into_iter()
        .flatten()
        {
            let _ = safe_join_under(pack_root, p)?;
        }
        for ev in &self.module_configs.sounds.events {
            let _ = safe_join_under(pack_root, &ev.wav_path)?;
        }

        Ok(())
    }

    /// Resolves pack-relative asset paths inside `module_configs` to absolute paths under `pack_root`.
    pub fn resolve_module_configs(&self, pack_root: &Path) -> Result<ModulesConfig> {
        let mut resolved = self.module_configs.clone();
        resolved.wallpaper.enabled = self.enabled_modules.contains(&ModuleId::Wallpaper);
        resolved.desktop_companions.enabled =
            self.enabled_modules.contains(&ModuleId::DesktopCompanions);
        resolved.widgets.enabled = self.enabled_modules.contains(&ModuleId::Widgets);
        resolved.taskbar.enabled = self.enabled_modules.contains(&ModuleId::Taskbar);
        resolved.cursor.enabled = self.enabled_modules.contains(&ModuleId::Cursor);
        resolved.sounds.enabled = self.enabled_modules.contains(&ModuleId::Sounds);
        resolved.desktop_effects.enabled = self.enabled_modules.contains(&ModuleId::DesktopEffects);
        resolved.appearance.enabled = self.enabled_modules.contains(&ModuleId::Appearance);

        resolved.wallpaper.static_path =
            resolve_opt_path(pack_root, resolved.wallpaper.static_path)?;
        resolved.wallpaper.light_path = resolve_opt_path(pack_root, resolved.wallpaper.light_path)?;
        resolved.wallpaper.dark_path = resolve_opt_path(pack_root, resolved.wallpaper.dark_path)?;
        resolved.wallpaper.animated_asset_path =
            resolve_opt_path(pack_root, resolved.wallpaper.animated_asset_path)?;
        resolved.wallpaper.slideshow_paths = resolved
            .wallpaper
            .slideshow_paths
            .into_iter()
            .map(|p| resolve_rel(pack_root, &p))
            .collect::<Result<Vec<_>>>()?;
        for entry in &mut resolved.wallpaper.per_monitor {
            entry.image_path = resolve_rel(pack_root, &entry.image_path)?;
        }
        for ch in &mut resolved.desktop_companions.characters {
            ch.sprite_sheet_path = resolve_opt_path(pack_root, ch.sprite_sheet_path.take())?;
        }

        resolved.cursor.roles.arrow =
            resolve_opt_path(pack_root, resolved.cursor.roles.arrow.take())?;
        resolved.cursor.roles.hand =
            resolve_opt_path(pack_root, resolved.cursor.roles.hand.take())?;
        resolved.cursor.roles.ibeam =
            resolve_opt_path(pack_root, resolved.cursor.roles.ibeam.take())?;
        resolved.cursor.roles.wait =
            resolve_opt_path(pack_root, resolved.cursor.roles.wait.take())?;
        resolved.cursor.roles.app_starting =
            resolve_opt_path(pack_root, resolved.cursor.roles.app_starting.take())?;
        resolved.cursor.roles.crosshair =
            resolve_opt_path(pack_root, resolved.cursor.roles.crosshair.take())?;
        resolved.cursor.roles.size_all =
            resolve_opt_path(pack_root, resolved.cursor.roles.size_all.take())?;

        for ev in &mut resolved.sounds.events {
            ev.wav_path = resolve_rel(pack_root, &ev.wav_path)?;
        }

        Ok(resolved)
    }
}

fn resolve_rel(pack_root: &Path, rel: &str) -> Result<String> {
    let joined: PathBuf = safe_join_under(pack_root, rel)?;
    Ok(joined.to_string_lossy().to_string())
}

fn resolve_opt_path(pack_root: &Path, rel: Option<String>) -> Result<Option<String>> {
    match rel {
        Some(r) => Ok(Some(resolve_rel(pack_root, &r)?)),
        None => Ok(None),
    }
}

/// Migrates legacy schema v0 manifests into schema v1 cleanly.
pub fn migrate_manifest_json(raw_json: &[u8]) -> Result<ThemeManifest> {
    let mut val: serde_json::Value = serde_json::from_slice(raw_json)?;
    let schema = val
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    if schema == 0 {
        let obj = val
            .as_object_mut()
            .ok_or_else(|| Theme68Error::Theme("manifest root must be a JSON object".into()))?;
        if !obj.contains_key("id") {
            if let Some(legacy_id) = obj.remove("theme_id") {
                obj.insert("id".to_string(), legacy_id);
            }
        }
        if !obj.contains_key("name") {
            if let Some(legacy_name) = obj.remove("theme_name") {
                obj.insert("name".to_string(), legacy_name);
            }
        }
        obj.entry("author")
            .or_insert_with(|| serde_json::Value::String("Unknown".to_string()));
        obj.entry("description")
            .or_insert_with(|| serde_json::Value::String(String::new()));
        obj.entry("version")
            .or_insert_with(|| serde_json::Value::String("1.0.0".to_string()));
        obj.entry("preview_image")
            .or_insert(serde_json::Value::Null);
        obj.entry("min_app_version")
            .or_insert_with(|| serde_json::Value::String("0.1.0".to_string()));
        obj.entry("supported_windows")
            .or_insert_with(|| serde_json::json!(["win10", "win11"]));
        obj.entry("enabled_modules")
            .or_insert_with(|| serde_json::json!([]));
        obj.entry("module_configs")
            .or_insert_with(|| serde_json::to_value(ModulesConfig::default()).unwrap());
        obj.entry("performance_profile")
            .or_insert_with(|| serde_json::json!("balanced"));
        obj.entry("assets").or_insert_with(|| serde_json::json!([]));
        obj.insert(
            "schema_version".to_string(),
            serde_json::Value::Number(CURRENT_THEME_SCHEMA_VERSION.into()),
        );
    }

    serde_json::from_value(val)
        .map_err(|e| Theme68Error::Theme(format!("invalid theme manifest structure: {e}")))
}

fn parse_semver_triplet(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches('v');
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch_raw = parts.next().unwrap_or("0");
    let patch = patch_raw
        .split('-')
        .next()
        .unwrap_or("0")
        .parse::<u64>()
        .ok()?;
    Some((major, minor, patch))
}

fn is_app_version_compatible(min_required: &str, current: &str) -> bool {
    match (
        parse_semver_triplet(min_required),
        parse_semver_triplet(current),
    ) {
        (Some(req), Some(cur)) => cur >= req,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_v0_manifest_to_v1_and_blocks_traversal() {
        let v0 = br#"{
            "schema_version": 0,
            "theme_id": "legacy-dark",
            "theme_name": "Legacy Dark",
            "module_configs": {}
        }"#;
        let mut manifest = migrate_manifest_json(v0).unwrap();
        assert_eq!(manifest.schema_version, 1);
        assert_eq!(manifest.id, "legacy-dark");
        manifest
            .validate(Path::new("C:\\themes\\legacy-dark"))
            .unwrap();

        manifest.preview_image = Some("../escape.png".to_string());
        assert!(manifest
            .validate(Path::new("C:\\themes\\legacy-dark"))
            .is_err());
    }
}
