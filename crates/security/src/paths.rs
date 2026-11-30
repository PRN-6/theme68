use std::path::{Component, Path, PathBuf};
use theme68_common::{Result, Theme68Error};

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Security quotas enforced when reading `.theme68` archives.
#[derive(Debug, Clone, Copy)]
pub struct ArchiveSecurityLimits {
    pub max_entries: usize,
    pub max_entry_bytes: u64,
    pub max_total_uncompressed_bytes: u64,
    pub max_compression_ratio: u64,
}

impl Default for ArchiveSecurityLimits {
    fn default() -> Self {
        Self {
            max_entries: 512,
            max_entry_bytes: 32 * 1024 * 1024,
            max_total_uncompressed_bytes: 128 * 1024 * 1024,
            max_compression_ratio: 100,
        }
    }
}

impl ArchiveSecurityLimits {
    /// Checks whether a compressed/uncompressed entry pair looks like a zip bomb.
    pub fn validate_entry_sizes(&self, compressed: u64, uncompressed: u64) -> Result<()> {
        if uncompressed > self.max_entry_bytes {
            return Err(Theme68Error::Security(format!(
                "archive entry exceeds max size ({uncompressed} > {} bytes)",
                self.max_entry_bytes
            )));
        }
        // Only enforce ratio above 64 KiB so tiny repetitive JSON manifests don't false-positive.
        if uncompressed > 64 * 1024 {
            let denom = compressed.max(1);
            let ratio = uncompressed / denom;
            if ratio > self.max_compression_ratio {
                return Err(Theme68Error::Security(format!(
                    "suspicious compression ratio ({ratio}:1 > {}:1)",
                    self.max_compression_ratio
                )));
            }
        }
        Ok(())
    }
}

/// Validates a theme/widget/character identifier to prevent path traversal or special characters.
pub fn sanitize_id(id: &str) -> Result<&str> {
    if id.is_empty() || id.len() > 64 {
        return Err(Theme68Error::Security(
            "identifier must be 1..=64 characters".to_string(),
        ));
    }
    let mut chars = id.chars();
    let first = chars.next().unwrap();
    if !first.is_ascii_alphanumeric() {
        return Err(Theme68Error::Security(
            "identifier must start with an ASCII alphanumeric character".to_string(),
        ));
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(Theme68Error::Security(
            "identifier may only contain lowercase ASCII letters, digits, '-' and '_'".to_string(),
        ));
    }
    if is_windows_reserved_name(id) {
        return Err(Theme68Error::Security(format!(
            "identifier '{id}' is a reserved Windows device name"
        )));
    }
    Ok(id)
}

/// Joins a relative untrusted path under `base`, blocking traversal, absolute paths,
/// alternate data streams, NUL bytes, and reserved Windows device names.
pub fn safe_join_under(base: &Path, untrusted_rel: &str) -> Result<PathBuf> {
    if untrusted_rel.is_empty() {
        return Err(Theme68Error::Security(
            "relative path cannot be empty".to_string(),
        ));
    }
    if untrusted_rel.contains('\0') || untrusted_rel.contains(':') {
        return Err(Theme68Error::Security(format!(
            "disallowed character in relative path: '{untrusted_rel}'"
        )));
    }

    let normalized = untrusted_rel.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(Theme68Error::Security(format!(
            "absolute path not permitted: '{untrusted_rel}'"
        )));
    }

    let rel_path = Path::new(&normalized);
    let mut joined = base.to_path_buf();

    for component in rel_path.components() {
        match component {
            Component::Normal(part) => {
                let s = part.to_str().ok_or_else(|| {
                    Theme68Error::Security("non-UTF-8 path component".to_string())
                })?;
                if s.is_empty() || s == "." || s == ".." || s.ends_with(' ') || s.ends_with('.') {
                    return Err(Theme68Error::Security(format!(
                        "unsafe path component '{s}'"
                    )));
                }
                if is_windows_reserved_name(s) {
                    return Err(Theme68Error::Security(format!(
                        "reserved Windows filename '{s}'"
                    )));
                }
                joined.push(s);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(Theme68Error::Security(format!(
                    "path traversal or root prefix blocked: '{untrusted_rel}'"
                )));
            }
        }
    }

    if joined == base {
        return Err(Theme68Error::Security(
            "relative path did not resolve to a child path".to_string(),
        ));
    }

    Ok(joined)
}

/// Reject symbolic links and Windows reparse points during a theme directory walk.
pub fn reject_link(path: &Path) -> Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(Theme68Error::Security(format!(
                "reparse point in theme: {}",
                path.display()
            )));
        }
    }
    if meta.file_type().is_symlink() {
        return Err(Theme68Error::Security(format!(
            "link in theme: {}",
            path.display()
        )));
    }
    Ok(())
}

fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    WINDOWS_RESERVED_NAMES
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_traversal_and_reserved_names() {
        let base = Path::new("C:\\Users\\test\\themes\\sample");
        assert!(safe_join_under(base, "../evil.png").is_err());
        assert!(safe_join_under(base, "assets\\..\\evil.png").is_err());
        assert!(safe_join_under(base, "C:\\Windows\\System32\\cmd.exe").is_err());
        assert!(safe_join_under(base, "\\\\server\\share\\file").is_err());
        assert!(safe_join_under(base, "assets/file.png:stream").is_err());
        assert!(safe_join_under(base, "assets/CON.png").is_err());
        assert!(safe_join_under(base, "assets/wallpaper.png").is_ok());
    }

    #[test]
    fn id_sanitization_enforces_safe_slugs() {
        assert!(sanitize_id("midnight-nord_01").is_ok());
        assert!(sanitize_id("../bad").is_err());
        assert!(sanitize_id("UpperCase").is_err());
        assert!(sanitize_id("con").is_err());
    }

    #[test]
    fn zip_bomb_ratio_is_rejected() {
        let limits = ArchiveSecurityLimits::default();
        assert!(limits.validate_entry_sizes(1024, 1024 * 1024).is_err());
        assert!(limits.validate_entry_sizes(200_000, 1_000_000).is_ok());
    }
}
