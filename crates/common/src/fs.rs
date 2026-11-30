use crate::error::{Result, Theme68Error};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Writes bytes to `target` atomically via a temporary file in the same directory.
///
/// Ensures parent directories exist, flushes and syncs the temporary file to disk,
/// and replaces the destination file cleanly.
pub fn write_atomic(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target.parent().ok_or_else(|| {
        Theme68Error::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "target path has no parent directory",
        ))
    })?;
    fs::create_dir_all(parent)?;

    let file_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("data");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_path: PathBuf =
        parent.join(format!(".{file_name}.{}.{}.tmp", std::process::id(), nonce));

    {
        let mut file = File::create(&temp_path)?;
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
    }

    if let Err(err) = fs::rename(&temp_path, target) {
        #[cfg(windows)]
        {
            if target.exists() {
                let backup_path = parent.join(format!(".{file_name}.{nonce}.bak"));
                let _ = fs::remove_file(&backup_path);
                if fs::rename(target, &backup_path).is_ok() {
                    let retry = fs::rename(&temp_path, target);
                    if retry.is_ok() {
                        let _ = fs::remove_file(&backup_path);
                        return Ok(());
                    }
                    let _ = fs::rename(&backup_path, target);
                }
            }
        }
        let _ = fs::remove_file(&temp_path);
        return Err(Theme68Error::Io(err));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_creates_and_overwrites_safely() {
        let dir = std::env::temp_dir().join(format!("theme68_fs_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let target = dir.join("nested").join("config.toml");

        write_atomic(&target, b"first = 1\n").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"first = 1\n");

        write_atomic(&target, b"second = 2\n").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second = 2\n");

        let _ = fs::remove_dir_all(&dir);
    }
}
