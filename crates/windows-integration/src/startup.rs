use crate::registry::{hkcu_delete_value, hkcu_read_string, hkcu_write_string};
use std::path::Path;
use theme68_common::Result;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "theme68";

/// Builds the safe quoted startup command line for `theme68-core.exe`.
pub fn format_startup_command(core_exe: &Path, launch_dashboard: bool) -> String {
    let exe_str = core_exe.to_string_lossy();
    if launch_dashboard {
        format!("\"{exe_str}\" --startup --open-dashboard")
    } else {
        format!("\"{exe_str}\" --startup")
    }
}

/// Checks whether per-user Run startup registration exists and points to an existing executable.
pub fn is_startup_enabled() -> Result<bool> {
    let Some(cmd) = hkcu_read_string(RUN_SUBKEY, RUN_VALUE_NAME)? else {
        return Ok(false);
    };
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return Ok(false);
    }
    let exe_path = extract_executable_path(trimmed);
    Ok(Path::new(&exe_path).exists())
}

/// Enables or disables per-user Windows Run startup without requiring UAC elevation.
pub fn set_startup_enabled(enabled: bool, core_exe: &Path, launch_dashboard: bool) -> Result<()> {
    if enabled {
        let cmd = format_startup_command(core_exe, launch_dashboard);
        hkcu_write_string(RUN_SUBKEY, RUN_VALUE_NAME, &cmd)
    } else {
        hkcu_delete_value(RUN_SUBKEY, RUN_VALUE_NAME)
    }
}

/// Removes stale startup registrations whose target path no longer exists on disk.
pub fn repair_invalid_startup_entry() -> Result<bool> {
    if let Some(cmd) = hkcu_read_string(RUN_SUBKEY, RUN_VALUE_NAME)? {
        let exe_path = extract_executable_path(cmd.trim());
        if !Path::new(&exe_path).exists() {
            hkcu_delete_value(RUN_SUBKEY, RUN_VALUE_NAME)?;
            return Ok(true);
        }
    }
    Ok(false)
}

fn extract_executable_path(command: &str) -> String {
    if let Some(rest) = command.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].to_string();
        }
    }
    command
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_extracts_startup_commands() {
        let exe = Path::new(r"C:\Program Files\theme68\theme68-core.exe");
        let cmd = format_startup_command(exe, false);
        assert_eq!(
            cmd,
            r#""C:\Program Files\theme68\theme68-core.exe" --startup"#
        );
        assert_eq!(
            extract_executable_path(&cmd),
            r"C:\Program Files\theme68\theme68-core.exe"
        );
    }
}
