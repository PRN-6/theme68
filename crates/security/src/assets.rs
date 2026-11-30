use std::path::Path;
use theme68_common::{Result, Theme68Error};

/// Supported data-only asset categories inside theme packs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Image,
    Cursor,
    Sound,
    Manifest,
}

const DISALLOWED_EXTENSIONS: &[&str] = &[
    "exe", "dll", "sys", "drv", "scr", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse",
    "wsf", "wsh", "msi", "msp", "lnk", "reg", "hta", "com", "pif",
];

/// Read a data file with an enforced byte limit, including files that grow during the read.
pub fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() > limit {
        return Err(Theme68Error::Security(format!(
            "{} exceeds {limit} bytes",
            path.display()
        )));
    }
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(Theme68Error::Security(format!(
            "{} exceeds {limit} bytes",
            path.display()
        )));
    }
    Ok(bytes)
}

/// Checks that the file extension is permitted for `kind` and never executable/script content.
pub fn validate_asset_extension(path: &Path, kind: AssetKind) -> Result<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| Theme68Error::Security("asset file must have an extension".to_string()))?;

    if DISALLOWED_EXTENSIONS.contains(&ext.as_str()) {
        return Err(Theme68Error::Security(format!(
            "disallowed executable or script extension '.{ext}'"
        )));
    }

    let allowed = match kind {
        AssetKind::Image => matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "webp"),
        AssetKind::Cursor => matches!(ext.as_str(), "cur" | "ani" | "ico"),
        AssetKind::Sound => matches!(ext.as_str(), "wav"),
        AssetKind::Manifest => matches!(ext.as_str(), "json"),
    };

    if !allowed {
        return Err(Theme68Error::Security(format!(
            "extension '.{ext}' is not valid for {kind:?} asset"
        )));
    }
    Ok(ext)
}

/// Validates asset magic bytes and rejects PE executables (`MZ`) or malformed payloads.
pub fn validate_asset_bytes(path: &Path, bytes: &[u8], kind: AssetKind) -> Result<()> {
    let ext = validate_asset_extension(path, kind)?;
    if bytes.is_empty() {
        return Err(Theme68Error::Security("asset file is empty".to_string()));
    }
    if bytes.starts_with(b"MZ") || bytes.starts_with(b"\x7fELF") {
        return Err(Theme68Error::Security(
            "executable binary header detected in data asset".to_string(),
        ));
    }

    let valid_magic = match (kind, ext.as_str()) {
        (AssetKind::Image, "png") => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        (AssetKind::Image, "jpg" | "jpeg") => bytes.starts_with(b"\xFF\xD8\xFF"),
        (AssetKind::Image, "bmp") => bytes.starts_with(b"BM") && bytes.len() >= 14,
        (AssetKind::Image, "webp") => {
            bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
        }
        (AssetKind::Cursor, "cur") => bytes.len() >= 6 && bytes[0..4] == [0x00, 0x00, 0x02, 0x00],
        (AssetKind::Cursor, "ico") => bytes.len() >= 6 && bytes[0..4] == [0x00, 0x00, 0x01, 0x00],
        (AssetKind::Cursor, "ani") => {
            bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"ACON"
        }
        (AssetKind::Sound, "wav") => {
            bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
        }
        (AssetKind::Manifest, "json") => serde_json::from_slice::<serde_json::Value>(bytes).is_ok(),
        _ => false,
    };

    if !valid_magic {
        return Err(Theme68Error::Security(format!(
            "asset '{}' does not match expected {ext} file signature",
            path.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_executables_and_spoofed_extensions() {
        assert!(validate_asset_bytes(Path::new("evil.exe"), b"MZ...", AssetKind::Image).is_err());
        assert!(validate_asset_bytes(
            Path::new("fake.png"),
            b"MZ\x90\x00\x03\x00",
            AssetKind::Image
        )
        .is_err());
        assert!(validate_asset_bytes(
            Path::new("valid.png"),
            b"\x89PNG\r\n\x1a\n\x00\x00",
            AssetKind::Image
        )
        .is_ok());
        assert!(validate_asset_bytes(
            Path::new("arrow.cur"),
            &[0x00, 0x00, 0x02, 0x00, 0x01, 0x00],
            AssetKind::Cursor
        )
        .is_ok());
        assert!(validate_asset_bytes(
            Path::new("chime.wav"),
            b"RIFF\x24\x00\x00\x00WAVEfmt ",
            AssetKind::Sound
        )
        .is_ok());
    }
}
