use crate::manifest::{migrate_manifest_json, ThemeManifest};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use theme68_common::{write_atomic, Result, Theme68Error, MANIFEST_FILENAME};
use theme68_security::{
    safe_join_under, sanitize_id, validate_asset_bytes, ArchiveSecurityLimits, AssetKind,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Imports and validates a `.theme68` ZIP archive into `themes_dir/<id>`, rejecting
/// zip bombs, path traversal, symlinks, executables, invalid manifests, and bad hashes.
pub fn import_theme_archive(
    archive_path: &Path,
    themes_dir: &Path,
    limits: ArchiveSecurityLimits,
) -> Result<ThemeManifest> {
    if !archive_path.exists() {
        return Err(Theme68Error::NotFound(format!(
            "theme archive not found: {}",
            archive_path.display()
        )));
    }
    fs::create_dir_all(themes_dir)?;

    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| Theme68Error::Security(format!("invalid .theme68 archive: {e}")))?;

    if archive.len() > limits.max_entries {
        return Err(Theme68Error::Security(format!(
            "archive has too many entries ({} > {})",
            archive.len(),
            limits.max_entries
        )));
    }

    let staging = new_staging(themes_dir)?;
    let staging_dir = staging.path();
    let mut total_uncompressed: u64 = 0;
    let mut extracted_files = HashMap::new();
    let mut manifest = None;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| Theme68Error::Security(format!("failed reading archive entry: {e}")))?;

        let raw_name = entry
            .name()
            .map_err(|e| Theme68Error::Security(format!("invalid UTF-8 archive entry name: {e}")))?
            .to_string();

        if entry.is_symlink() {
            return Err(Theme68Error::Security(format!(
                "symlinks are forbidden in theme packs: '{raw_name}'"
            )));
        }
        if entry.is_dir() {
            continue;
        }

        let rel_name = raw_name.replace('\\', "/");
        let target_path = safe_join_under(staging_dir, &rel_name)?;

        let compressed = entry.compressed_size();
        let declared_uncompressed = entry.size();
        limits.validate_entry_sizes(compressed, declared_uncompressed)?;

        // Read bounded bytes so spoofed ZIP size headers cannot trigger unbounded allocation.
        let remaining = limits.max_total_uncompressed_bytes - total_uncompressed;
        let max_read = limits.max_entry_bytes.min(remaining).saturating_add(1);
        let mut buf = Vec::new();
        entry.by_ref().take(max_read).read_to_end(&mut buf)?;
        let actual_size = buf.len() as u64;
        limits.validate_entry_sizes(compressed, actual_size)?;

        total_uncompressed = total_uncompressed.saturating_add(actual_size);
        if total_uncompressed > limits.max_total_uncompressed_bytes {
            return Err(Theme68Error::Security(format!(
                "total uncompressed archive size exceeds {} bytes",
                limits.max_total_uncompressed_bytes
            )));
        }

        if rel_name == MANIFEST_FILENAME {
            manifest = Some(migrate_manifest_json(&buf)?);
        } else {
            let kind = infer_asset_kind_from_path(Path::new(&rel_name)).ok_or_else(|| {
                Theme68Error::Security(format!("unsupported archive file: '{rel_name}'"))
            })?;
            validate_asset_bytes(Path::new(&rel_name), &buf, kind)?;
            extracted_files.insert(
                rel_name,
                (kind, actual_size, theme68_security::sha256_hex(&buf)),
            );
        }
        // Exclusive creation rejects duplicate entries, including Windows path aliases.
        fs::create_dir_all(target_path.parent().unwrap())?;
        File::create_new(&target_path)?.write_all(&buf)?;
    }

    let manifest =
        manifest.ok_or_else(|| Theme68Error::Theme("archive is missing theme.json".into()))?;
    manifest.validate(staging_dir)?;
    for asset in &manifest.assets {
        let norm = asset.relative_path.replace('\\', "/");
        let (kind, size, hash) = extracted_files
            .get(&norm)
            .ok_or_else(|| Theme68Error::Theme(format!("declared asset missing: '{norm}'")))?;
        if *kind != AssetKind::from(asset.kind)
            || *size != asset.size_bytes
            || !hash.eq_ignore_ascii_case(&asset.sha256)
        {
            return Err(Theme68Error::Security(format!(
                "asset metadata mismatch: '{norm}'"
            )));
        }
    }

    // Rewrite migrated manifest cleanly to staging.
    let clean_manifest_bytes = serde_json::to_vec_pretty(&manifest)?;
    write_atomic(&staging_dir.join(MANIFEST_FILENAME), &clean_manifest_bytes)?;

    let final_dir = themes_dir.join(sanitize_id(&manifest.id)?);
    // Keep a recoverable copy across replacement. A subsequent import with the
    // same ID repairs an interruption between the two directory renames.
    let backup = themes_dir.join(format!(".previous-{}", manifest.id));
    if backup.exists() {
        if final_dir.exists() {
            fs::remove_dir_all(&backup)?;
        } else {
            fs::rename(&backup, &final_dir)?;
        }
    }
    let replacing = final_dir.exists();
    if replacing {
        fs::rename(&final_dir, &backup)?;
    }
    if let Err(err) = fs::rename(staging_dir, &final_dir) {
        if replacing {
            fs::rename(&backup, &final_dir)?;
        }
        return Err(err.into());
    }
    if replacing {
        if let Err(err) = fs::remove_dir_all(&backup) {
            tracing::warn!("Previous theme retained for cleanup: {err}");
        }
    }

    Ok(manifest)
}

/// Exports an installed theme directory `theme_dir` as a portable `.theme68` archive.
pub fn export_theme_archive(theme_dir: &Path, destination_path: &Path) -> Result<()> {
    let manifest_path = theme_dir.join(MANIFEST_FILENAME);
    if !manifest_path.exists() {
        return Err(Theme68Error::NotFound(format!(
            "theme manifest missing at {}",
            manifest_path.display()
        )));
    }
    theme68_security::reject_link(theme_dir)?;
    theme68_security::reject_link(&manifest_path)?;
    let limits = ArchiveSecurityLimits::default();
    let raw = theme68_security::read_bounded(&manifest_path, limits.max_entry_bytes)?;
    let manifest = migrate_manifest_json(&raw)?;
    manifest.validate(theme_dir)?;

    if let Some(parent) = destination_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let parent = destination_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if parent
        .canonicalize()?
        .starts_with(theme_dir.canonicalize()?)
    {
        return Err(Theme68Error::Validation(
            "export outside the source theme directory".into(),
        ));
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp_dest = parent.join(format!(
        ".export-{}-{nonce}.theme68.tmp",
        std::process::id()
    ));
    let file = File::create_new(&tmp_dest)?;
    let _temp = TempFileCleanup(tmp_dest.clone());
    {
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        let clean_manifest = serde_json::to_vec_pretty(&manifest)?;
        zip.start_file(MANIFEST_FILENAME, options)
            .map_err(|e| Theme68Error::Theme(format!("zip write failed: {e}")))?;
        zip.write_all(&clean_manifest)?;

        let mut files = Vec::new();
        collect_files_recursive(theme_dir, theme_dir, &mut files)?;
        let mut remaining = limits
            .max_total_uncompressed_bytes
            .saturating_sub(clean_manifest.len() as u64);
        for (rel, full_path) in files {
            if rel == MANIFEST_FILENAME {
                continue;
            }
            let bytes =
                theme68_security::read_bounded(&full_path, remaining.min(limits.max_entry_bytes))?;
            remaining -= bytes.len() as u64;
            let kind = infer_asset_kind_from_path(&full_path)
                .ok_or_else(|| Theme68Error::Validation(format!("unsupported asset: {rel}")))?;
            validate_asset_bytes(&full_path, &bytes, kind)?;
            zip.start_file(&rel, options)
                .map_err(|e| Theme68Error::Theme(format!("zip write failed: {e}")))?;
            zip.write_all(&bytes)?;
        }

        zip.finish()
            .map_err(|e| Theme68Error::Theme(format!("zip finalize failed: {e}")))?;
    }

    fs::rename(&tmp_dest, destination_path)?;
    Ok(())
}

fn collect_files_recursive(
    root: &Path,
    current: &Path,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        theme68_security::reject_link(&path)?;
        if path.is_dir() {
            collect_files_recursive(root, &path, out)?;
        } else {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| Theme68Error::Security(e.to_string()))?
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, path));
        }
    }
    Ok(())
}

fn infer_asset_kind_from_path(path: &Path) -> Option<AssetKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "bmp" | "webp" => Some(AssetKind::Image),
        "cur" | "ani" | "ico" => Some(AssetKind::Cursor),
        "wav" => Some(AssetKind::Sound),
        _ => None,
    }
}

struct TempFileCleanup(PathBuf);
impl Drop for TempFileCleanup {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub(crate) struct StagingCleanup(PathBuf);
impl StagingCleanup {
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

pub(crate) fn new_staging(themes_dir: &Path) -> Result<StagingCleanup> {
    fs::create_dir_all(themes_dir)?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let staging_dir = themes_dir.join(format!(".staging-{}-{nonce}", std::process::id()));
    fs::create_dir(&staging_dir)?;

    Ok(StagingCleanup(staging_dir))
}

impl Drop for StagingCleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::ThemeAssetEntry;
    use crate::manifest::ThemeAssetKind;
    use theme68_common::PerformanceProfile;
    use theme68_configuration::ModulesConfig;
    use theme68_security::sha256_hex;

    fn make_valid_png() -> Vec<u8> {
        b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89".to_vec()
    }

    #[test]
    fn imports_valid_pack_and_rejects_traversal_and_bad_hash() {
        let base = std::env::temp_dir().join(format!("theme68_arch_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let themes_dir = base.join("themes");
        fs::create_dir_all(&themes_dir).unwrap();

        let png = make_valid_png();
        let hash = sha256_hex(&png);

        let manifest = ThemeManifest {
            schema_version: 1,
            id: "test-pack".to_string(),
            name: "Test Pack".to_string(),
            author: "theme68".to_string(),
            description: "Valid test pack".to_string(),
            version: "1.0.0".to_string(),
            preview_image: Some("assets/wp.png".to_string()),
            min_app_version: "0.1.0".to_string(),
            supported_windows: vec!["win10".to_string(), "win11".to_string()],
            enabled_modules: vec![],
            module_configs: ModulesConfig::default(),
            performance_profile: PerformanceProfile::Balanced,
            assets: vec![ThemeAssetEntry {
                relative_path: "assets/wp.png".to_string(),
                kind: ThemeAssetKind::Image,
                sha256: hash,
                size_bytes: png.len() as u64,
            }],
        };

        let archive_path = base.join("valid.theme68");
        {
            let file = File::create(&archive_path).unwrap();
            let mut z = ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            z.start_file("theme.json", opts).unwrap();
            z.write_all(&serde_json::to_vec(&manifest).unwrap())
                .unwrap();
            z.start_file("assets/wp.png", opts).unwrap();
            z.write_all(&png).unwrap();
            z.finish().unwrap();
        }

        let imported =
            import_theme_archive(&archive_path, &themes_dir, ArchiveSecurityLimits::default())
                .unwrap();
        assert_eq!(imported.id, "test-pack");
        assert!(themes_dir.join("test-pack").join("assets/wp.png").exists());

        // Replacing a valid theme must reject an inconsistent declared size
        // before publishing any staged changes.
        let mut wrong_size = manifest.clone();
        wrong_size.assets[0].size_bytes += 1;
        let modified = base.join("wrong-size.theme68");
        let mut zip = ZipWriter::new(File::create(&modified).unwrap());
        zip.start_file("theme.json", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&serde_json::to_vec(&wrong_size).unwrap())
            .unwrap();
        zip.start_file("assets/wp.png", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&png).unwrap();
        zip.finish().unwrap();
        assert!(
            import_theme_archive(&modified, &themes_dir, ArchiveSecurityLimits::default()).is_err()
        );
        assert_eq!(
            fs::read(themes_dir.join("test-pack/assets/wp.png")).unwrap(),
            png
        );

        // Traversal archive must fail.
        let bad_zip = base.join("traversal.theme68");
        {
            let file = File::create(&bad_zip).unwrap();
            let mut z = ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            z.start_file("../evil.png", opts).unwrap();
            z.write_all(&png).unwrap();
            z.finish().unwrap();
        }
        assert!(
            import_theme_archive(&bad_zip, &themes_dir, ArchiveSecurityLimits::default()).is_err()
        );

        let _ = fs::remove_dir_all(&base);
    }
}
