use crate::registry::{hkcu_delete_value, hkcu_read_dword, hkcu_read_string, hkcu_write_dword, hkcu_write_string};
use crate::to_wide_null;
use std::path::Path;
use theme68_common::{Result, Theme68Error};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, SystemParametersInfoW, HWND_BROADCAST, SMTO_ABORTIFHUNG, SPIF_SENDCHANGE,
    SPIF_UPDATEINIFILE, SPI_SETCURSORS, WM_SETTINGCHANGE,
};

pub const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub const DWM_KEY: &str = r"Software\Microsoft\Windows\DWM";
pub const CURSORS_KEY: &str = r"Control Panel\Cursors";
pub const DESKTOP_ICONS_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
pub const SHELL_USER_DESKTOP_ICON_CLSID: &str = "{59031a47-3f72-44a7-89c5-5595fe6b30ee}";
pub const SOUND_APPS_DEFAULT_KEY: &str = r"AppEvents\Schemes\Apps\.Default";

/// Snapshot of user appearance preferences for safe rollback.
#[derive(Debug, Clone, Default)]
pub struct PersonalizeSnapshot {
    pub apps_use_light_theme: Option<u32>,
    pub system_uses_light_theme: Option<u32>,
    pub enable_transparency: Option<u32>,
    pub color_prevalence: Option<u32>,
    pub dwm_accent_color: Option<u32>,
    pub dwm_colorization_color: Option<u32>,
}

/// Captures current personalization DWORD preferences from HKCU.
pub fn snapshot_personalize() -> Result<PersonalizeSnapshot> {
    Ok(PersonalizeSnapshot {
        apps_use_light_theme: hkcu_read_dword(PERSONALIZE_KEY, "AppsUseLightTheme")?,
        system_uses_light_theme: hkcu_read_dword(PERSONALIZE_KEY, "SystemUsesLightTheme")?,
        enable_transparency: hkcu_read_dword(PERSONALIZE_KEY, "EnableTransparency")?,
        color_prevalence: hkcu_read_dword(PERSONALIZE_KEY, "ColorPrevalence")?,
        dwm_accent_color: hkcu_read_dword(DWM_KEY, "AccentColor")?,
        dwm_colorization_color: hkcu_read_dword(DWM_KEY, "ColorizationColor")?,
    })
}

/// Reads whether Windows apps currently use light theme.
pub fn is_apps_light_theme() -> bool {
    hkcu_read_dword(PERSONALIZE_KEY, "AppsUseLightTheme")
        .ok()
        .flatten()
        .unwrap_or(1)
        != 0
}

/// Applies supported Windows light/dark theme and transparency preferences.
pub fn set_light_dark_and_transparency(
    apps_light: Option<bool>,
    system_light: Option<bool>,
    transparency: Option<bool>,
    color_prevalence: Option<bool>,
) -> Result<()> {
    if let Some(v) = apps_light {
        hkcu_write_dword(PERSONALIZE_KEY, "AppsUseLightTheme", u32::from(v))?;
    }
    if let Some(v) = system_light {
        hkcu_write_dword(PERSONALIZE_KEY, "SystemUsesLightTheme", u32::from(v))?;
    }
    if let Some(v) = transparency {
        hkcu_write_dword(PERSONALIZE_KEY, "EnableTransparency", u32::from(v))?;
    }
    if let Some(v) = color_prevalence {
        hkcu_write_dword(PERSONALIZE_KEY, "ColorPrevalence", u32::from(v))?;
    }
    broadcast_setting_change("ImmersiveColorSet");
    Ok(())
}

/// Sets DWM accent color from `#RRGGBB` hex (converted to Win32 `0xFFBBGGRR`).
pub fn set_accent_color_hex(hex: &str) -> Result<()> {
    let abgr = parse_rgb_hex_to_abgr(hex)?;
    let argb = parse_rgb_hex_to_argb(hex)?;
    hkcu_write_dword(DWM_KEY, "AccentColor", abgr)?;
    hkcu_write_dword(DWM_KEY, "ColorizationColor", argb)?;
    broadcast_setting_change("ImmersiveColorSet");
    Ok(())
}

/// Toggles desktop User's Files / icon visibility registry setting safely.
pub fn set_desktop_icons_visible(visible: bool) -> Result<()> {
    // Value 0 = visible, 1 = hidden in Explorer HideDesktopIcons.
    hkcu_write_dword(
        DESKTOP_ICONS_KEY,
        SHELL_USER_DESKTOP_ICON_CLSID,
        u32::from(!visible),
    )?;
    broadcast_setting_change("ShellState");
    Ok(())
}

/// Applies cursor file paths for standard cursor role keys (e.g. `Arrow`, `Hand`, `IBeam`)
/// and reloads system cursors via `SPI_SETCURSORS`.
pub fn apply_cursor_roles(roles: &[(&str, Option<&str>)]) -> Result<()> {
    for (role_name, path_opt) in roles {
        match path_opt {
            Some(path) => {
                if !Path::new(path).exists() {
                    return Err(Theme68Error::NotFound(format!(
                        "cursor file missing for '{role_name}': {path}"
                    )));
                }
                hkcu_write_string(CURSORS_KEY, role_name, path)?;
            }
            None => {}
        }
    }
    reload_system_cursors()
}

pub fn read_cursor_role(role_name: &str) -> Result<Option<String>> {
    hkcu_read_string(CURSORS_KEY, role_name)
}

pub fn write_cursor_role(role_name: &str, value: Option<&str>) -> Result<()> {
    match value {
        Some(v) => hkcu_write_string(CURSORS_KEY, role_name, v),
        None => hkcu_delete_value(CURSORS_KEY, role_name),
    }
}

pub fn reload_system_cursors() -> Result<()> {
    unsafe {
        SystemParametersInfoW(
            SPI_SETCURSORS,
            0,
            None,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| Theme68Error::Windows(format!("SPI_SETCURSORS failed: {e}")))
    }
}

/// Plays a `.wav` sound preview asynchronously via WinMM `PlaySoundW`.
pub fn preview_wav_sound(wav_path: &Path) -> Result<()> {
    if !wav_path.exists() {
        return Err(Theme68Error::NotFound(format!(
            "sound file not found: {}",
            wav_path.display()
        )));
    }
    let wide = to_wide_null(&wav_path.to_string_lossy());
    unsafe {
        if !PlaySoundW(
            PCWSTR(wide.as_ptr()),
            None,
            SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
        )
        .as_bool()
        {
            return Err(Theme68Error::Windows(format!(
                "PlaySoundW failed for {}",
                wav_path.display()
            )));
        }
    }
    Ok(())
}

/// Reads the current `.Current` sound path for a Windows sound event (e.g. `SystemNotification`).
pub fn read_sound_event(event_name: &str) -> Result<Option<String>> {
    let key = format!(r"{SOUND_APPS_DEFAULT_KEY}\{event_name}\.Current");
    hkcu_read_string(&key, "")
}

/// Writes the `.Current` sound path for a Windows sound event.
pub fn write_sound_event(event_name: &str, wav_path: Option<&str>) -> Result<()> {
    let key = format!(r"{SOUND_APPS_DEFAULT_KEY}\{event_name}\.Current");
    match wav_path {
        Some(path) => hkcu_write_string(&key, "", path),
        None => hkcu_delete_value(&key, ""),
    }
}

/// Broadcasts `WM_SETTINGCHANGE` with a short abort timeout so hung windows never block the engine.
pub fn broadcast_setting_change(section: &str) {
    let wide = to_wide_null(section);
    unsafe {
        let mut _result = 0usize;
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(wide.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            250,
            Some(&mut _result),
        );
    }
}

fn parse_rgb_hex_to_abgr(hex: &str) -> Result<u32> {
    let (r, g, b) = parse_rgb_components(hex)?;
    Ok(0xFF00_0000 | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32))
}

fn parse_rgb_hex_to_argb(hex: &str) -> Result<u32> {
    let (r, g, b) = parse_rgb_components(hex)?;
    Ok(0xC400_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
}

fn parse_rgb_components(hex: &str) -> Result<(u8, u8, u8)> {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() != 6 || !cleaned.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Theme68Error::Validation(format!(
            "accent color '{hex}' must be #RRGGBB"
        )));
    }
    let r = u8::from_str_radix(&cleaned[0..2], 16).unwrap();
    let g = u8::from_str_radix(&cleaned[2..4], 16).unwrap();
    let b = u8::from_str_radix(&cleaned[4..6], 16).unwrap();
    Ok((r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_accent_color_formats() {
        assert_eq!(parse_rgb_hex_to_abgr("#4CC2FF").unwrap(), 0xFFFF_C24C);
        assert_eq!(parse_rgb_hex_to_argb("#4CC2FF").unwrap(), 0xC44C_C2FF);
        assert!(parse_rgb_hex_to_abgr("bad").is_err());
    }
}
