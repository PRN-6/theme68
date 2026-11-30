use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use theme68_common::{write_atomic, Result, WallpaperFitMode, WindowsJournalSummary};

/// Abstraction over OS personalization mutations so live Windows APIs and
/// side-effect-free test backends share identical transactional journal & rollback logic.
pub trait WindowsSettingsBackend: Send + Sync {
    fn get_wallpaper(&self) -> Result<Option<String>>;
    fn set_wallpaper(&self, path: &Path, fit: WallpaperFitMode) -> Result<()>;

    fn get_apps_light_theme(&self) -> Result<Option<u32>>;
    fn get_system_light_theme(&self) -> Result<Option<u32>>;
    fn get_enable_transparency(&self) -> Result<Option<u32>>;
    fn get_color_prevalence(&self) -> Result<Option<u32>>;
    fn get_dwm_accent_color(&self) -> Result<Option<u32>>;
    fn get_dwm_colorization_color(&self) -> Result<Option<u32>>;
    fn get_desktop_icon_hidden(&self) -> Result<Option<u32>>;

    fn set_appearance_values(
        &self,
        apps_light: Option<bool>,
        system_light: Option<bool>,
        transparency: Option<bool>,
        color_prevalence: Option<bool>,
        accent_hex: Option<&str>,
        show_desktop_icons: Option<bool>,
    ) -> Result<()>;

    fn restore_raw_dword(&self, key: &str, value_name: &str, value: Option<u32>) -> Result<()>;

    fn get_cursor_role(&self, role: &str) -> Result<Option<String>>;
    fn set_cursor_roles(&self, roles: &[(&str, Option<&str>)]) -> Result<()>;
    fn restore_cursor_role(&self, role: &str, value: Option<&str>) -> Result<()>;
    fn reload_cursors(&self) -> Result<()>;

    fn get_sound_event(&self, event: &str) -> Result<Option<String>>;
    fn set_sound_event(&self, event: &str, wav_path: Option<&str>) -> Result<()>;
}

/// Persisted snapshot of original Windows settings touched by theme68.
/// Records first-seen pre-theme68 values so unrelated external changes aren't overwritten.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WindowsChangeJournal {
    pub wallpaper: Option<Option<String>>,
    pub dwords: BTreeMap<String, Option<u32>>,
    pub cursor_roles: BTreeMap<String, Option<String>>,
    pub sound_events: BTreeMap<String, Option<String>>,
    pub last_modified_unix_ms: Option<u64>,
}

impl WindowsChangeJournal {
    pub fn load_or_default(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&mut self, path: &Path) -> Result<()> {
        self.last_modified_unix_ms = Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
        );
        let bytes = serde_json::to_vec_pretty(self)?;
        write_atomic(path, &bytes)
    }

    pub fn summary(&self) -> WindowsJournalSummary {
        let tracked = usize::from(self.wallpaper.is_some())
            + self.dwords.len()
            + self.cursor_roles.len()
            + self.sound_events.len();
        WindowsJournalSummary {
            tracked_entries: tracked,
            last_modified_unix_ms: self.last_modified_unix_ms,
            has_restore_point: tracked > 0,
        }
    }

    pub fn record_wallpaper_baseline(
        &mut self,
        backend: &dyn WindowsSettingsBackend,
    ) -> Result<()> {
        if self.wallpaper.is_none() {
            self.wallpaper = Some(backend.get_wallpaper()?);
        }
        Ok(())
    }

    pub fn record_dword_baseline(
        &mut self,
        id: &str,
        reader: impl FnOnce() -> Result<Option<u32>>,
    ) -> Result<()> {
        if !self.dwords.contains_key(id) {
            self.dwords.insert(id.to_string(), reader()?);
        }
        Ok(())
    }

    pub fn record_cursor_baseline(
        &mut self,
        role: &str,
        backend: &dyn WindowsSettingsBackend,
    ) -> Result<()> {
        if !self.cursor_roles.contains_key(role) {
            self.cursor_roles
                .insert(role.to_string(), backend.get_cursor_role(role)?);
        }
        Ok(())
    }

    pub fn record_sound_baseline(
        &mut self,
        event: &str,
        backend: &dyn WindowsSettingsBackend,
    ) -> Result<()> {
        if !self.sound_events.contains_key(event) {
            self.sound_events
                .insert(event.to_string(), backend.get_sound_event(event)?);
        }
        Ok(())
    }

    /// Restores every setting recorded in this journal and clears the journal on success.
    pub fn restore_all(
        &mut self,
        backend: &dyn WindowsSettingsBackend,
        journal_path: &Path,
    ) -> Result<()> {
        if let Some(Some(wp)) = &self.wallpaper {
            let p = PathBuf::from(wp);
            if p.exists() {
                backend.set_wallpaper(&p, WallpaperFitMode::Fill)?;
            }
        }

        for (id, orig) in &self.dwords {
            if let Some((key, value_name)) = id.split_once('|') {
                backend.restore_raw_dword(key, value_name, *orig)?;
            }
        }

        if !self.cursor_roles.is_empty() {
            for (role, orig) in &self.cursor_roles {
                backend.restore_cursor_role(role, orig.as_deref())?;
            }
            backend.reload_cursors()?;
        }

        for (event, orig) in &self.sound_events {
            backend.set_sound_event(event, orig.as_deref())?;
        }

        *self = Self::default();
        self.save(journal_path)?;
        Ok(())
    }
}

/// Real Windows API backend delegating to `theme68-windows-integration`.
#[cfg(windows)]
pub struct LiveWindowsBackend;

#[cfg(windows)]
impl WindowsSettingsBackend for LiveWindowsBackend {
    fn get_wallpaper(&self) -> Result<Option<String>> {
        theme68_windows_integration::get_current_wallpaper()
    }

    fn set_wallpaper(&self, path: &Path, fit: WallpaperFitMode) -> Result<()> {
        theme68_windows_integration::set_static_wallpaper(path, fit)
    }

    fn get_apps_light_theme(&self) -> Result<Option<u32>> {
        theme68_windows_integration::hkcu_read_dword(
            theme68_windows_integration::PERSONALIZE_KEY,
            "AppsUseLightTheme",
        )
    }

    fn get_system_light_theme(&self) -> Result<Option<u32>> {
        theme68_windows_integration::hkcu_read_dword(
            theme68_windows_integration::PERSONALIZE_KEY,
            "SystemUsesLightTheme",
        )
    }

    fn get_enable_transparency(&self) -> Result<Option<u32>> {
        theme68_windows_integration::hkcu_read_dword(
            theme68_windows_integration::PERSONALIZE_KEY,
            "EnableTransparency",
        )
    }

    fn get_color_prevalence(&self) -> Result<Option<u32>> {
        theme68_windows_integration::hkcu_read_dword(
            theme68_windows_integration::PERSONALIZE_KEY,
            "ColorPrevalence",
        )
    }

    fn get_dwm_accent_color(&self) -> Result<Option<u32>> {
        theme68_windows_integration::hkcu_read_dword(
            theme68_windows_integration::DWM_KEY,
            "AccentColor",
        )
    }

    fn get_dwm_colorization_color(&self) -> Result<Option<u32>> {
        theme68_windows_integration::hkcu_read_dword(
            theme68_windows_integration::DWM_KEY,
            "ColorizationColor",
        )
    }

    fn get_desktop_icon_hidden(&self) -> Result<Option<u32>> {
        theme68_windows_integration::hkcu_read_dword(
            theme68_windows_integration::DESKTOP_ICONS_KEY,
            theme68_windows_integration::SHELL_USER_DESKTOP_ICON_CLSID,
        )
    }

    fn set_appearance_values(
        &self,
        apps_light: Option<bool>,
        system_light: Option<bool>,
        transparency: Option<bool>,
        color_prevalence: Option<bool>,
        accent_hex: Option<&str>,
        show_desktop_icons: Option<bool>,
    ) -> Result<()> {
        if apps_light.is_some()
            || system_light.is_some()
            || transparency.is_some()
            || color_prevalence.is_some()
        {
            theme68_windows_integration::set_light_dark_and_transparency(
                apps_light,
                system_light,
                transparency,
                color_prevalence,
            )?;
        }
        if let Some(hex) = accent_hex {
            theme68_windows_integration::set_accent_color_hex(hex)?;
        }
        if let Some(show) = show_desktop_icons {
            theme68_windows_integration::set_desktop_icons_visible(show)?;
        }
        Ok(())
    }

    fn restore_raw_dword(&self, key: &str, value_name: &str, value: Option<u32>) -> Result<()> {
        match value {
            Some(v) => theme68_windows_integration::hkcu_write_dword(key, value_name, v)?,
            None => theme68_windows_integration::hkcu_delete_value(key, value_name)?,
        }
        theme68_windows_integration::broadcast_setting_change("ImmersiveColorSet");
        Ok(())
    }

    fn get_cursor_role(&self, role: &str) -> Result<Option<String>> {
        theme68_windows_integration::read_cursor_role(role)
    }

    fn set_cursor_roles(&self, roles: &[(&str, Option<&str>)]) -> Result<()> {
        theme68_windows_integration::apply_cursor_roles(roles)
    }

    fn restore_cursor_role(&self, role: &str, value: Option<&str>) -> Result<()> {
        theme68_windows_integration::write_cursor_role(role, value)
    }

    fn reload_cursors(&self) -> Result<()> {
        theme68_windows_integration::reload_system_cursors()
    }

    fn get_sound_event(&self, event: &str) -> Result<Option<String>> {
        theme68_windows_integration::read_sound_event(event)
    }

    fn set_sound_event(&self, event: &str, wav_path: Option<&str>) -> Result<()> {
        theme68_windows_integration::write_sound_event(event, wav_path)
    }
}

/// Deterministic in-memory Windows settings backend for unit and integration testing.
#[derive(Debug, Default, Clone)]
pub struct InMemoryWindowsState {
    pub wallpaper: Option<String>,
    pub dwords: BTreeMap<String, u32>,
    pub cursors: BTreeMap<String, String>,
    pub sounds: BTreeMap<String, String>,
}

#[derive(Debug, Default, Clone)]
pub struct InMemoryWindowsBackend {
    pub state: Arc<Mutex<InMemoryWindowsState>>,
}

impl WindowsSettingsBackend for InMemoryWindowsBackend {
    fn get_wallpaper(&self) -> Result<Option<String>> {
        Ok(self.state.lock().unwrap().wallpaper.clone())
    }
    fn set_wallpaper(&self, path: &Path, _fit: WallpaperFitMode) -> Result<()> {
        self.state.lock().unwrap().wallpaper = Some(path.to_string_lossy().to_string());
        Ok(())
    }
    fn get_apps_light_theme(&self) -> Result<Option<u32>> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .dwords
            .get("Personalize|AppsUseLightTheme")
            .copied())
    }
    fn get_system_light_theme(&self) -> Result<Option<u32>> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .dwords
            .get("Personalize|SystemUsesLightTheme")
            .copied())
    }
    fn get_enable_transparency(&self) -> Result<Option<u32>> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .dwords
            .get("Personalize|EnableTransparency")
            .copied())
    }
    fn get_color_prevalence(&self) -> Result<Option<u32>> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .dwords
            .get("Personalize|ColorPrevalence")
            .copied())
    }
    fn get_dwm_accent_color(&self) -> Result<Option<u32>> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .dwords
            .get("DWM|AccentColor")
            .copied())
    }
    fn get_dwm_colorization_color(&self) -> Result<Option<u32>> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .dwords
            .get("DWM|ColorizationColor")
            .copied())
    }
    fn get_desktop_icon_hidden(&self) -> Result<Option<u32>> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .dwords
            .get("DesktopIcons|Hide")
            .copied())
    }
    fn set_appearance_values(
        &self,
        apps_light: Option<bool>,
        system_light: Option<bool>,
        transparency: Option<bool>,
        color_prevalence: Option<bool>,
        accent_hex: Option<&str>,
        show_desktop_icons: Option<bool>,
    ) -> Result<()> {
        let mut st = self.state.lock().unwrap();
        if let Some(v) = apps_light {
            st.dwords
                .insert("Personalize|AppsUseLightTheme".into(), u32::from(v));
        }
        if let Some(v) = system_light {
            st.dwords
                .insert("Personalize|SystemUsesLightTheme".into(), u32::from(v));
        }
        if let Some(v) = transparency {
            st.dwords
                .insert("Personalize|EnableTransparency".into(), u32::from(v));
        }
        if let Some(v) = color_prevalence {
            st.dwords
                .insert("Personalize|ColorPrevalence".into(), u32::from(v));
        }
        if accent_hex.is_some() {
            st.dwords.insert("DWM|AccentColor".into(), 0xFFFF_C24C);
        }
        if let Some(show) = show_desktop_icons {
            st.dwords
                .insert("DesktopIcons|Hide".into(), u32::from(!show));
        }
        Ok(())
    }
    fn restore_raw_dword(&self, key: &str, value_name: &str, value: Option<u32>) -> Result<()> {
        let mut st = self.state.lock().unwrap();
        let composite = format!("{key}|{value_name}");
        match value {
            Some(v) => {
                st.dwords.insert(composite, v);
            }
            None => {
                st.dwords.remove(&composite);
            }
        }
        Ok(())
    }
    fn get_cursor_role(&self, role: &str) -> Result<Option<String>> {
        Ok(self.state.lock().unwrap().cursors.get(role).cloned())
    }
    fn set_cursor_roles(&self, roles: &[(&str, Option<&str>)]) -> Result<()> {
        let mut st = self.state.lock().unwrap();
        for (k, v) in roles {
            if let Some(p) = v {
                st.cursors.insert((*k).to_string(), (*p).to_string());
            }
        }
        Ok(())
    }
    fn restore_cursor_role(&self, role: &str, value: Option<&str>) -> Result<()> {
        let mut st = self.state.lock().unwrap();
        match value {
            Some(v) => {
                st.cursors.insert(role.to_string(), v.to_string());
            }
            None => {
                st.cursors.remove(role);
            }
        }
        Ok(())
    }
    fn reload_cursors(&self) -> Result<()> {
        Ok(())
    }
    fn get_sound_event(&self, event: &str) -> Result<Option<String>> {
        Ok(self.state.lock().unwrap().sounds.get(event).cloned())
    }
    fn set_sound_event(&self, event: &str, wav_path: Option<&str>) -> Result<()> {
        let mut st = self.state.lock().unwrap();
        match wav_path {
            Some(p) => {
                st.sounds.insert(event.to_string(), p.to_string());
            }
            None => {
                st.sounds.remove(event);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journals_first_baseline_and_restores_original_values() {
        let dir = std::env::temp_dir().join(format!("theme68_journal_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let jpath = dir.join("journal.json");

        let backend = InMemoryWindowsBackend::default();
        backend.state.lock().unwrap().wallpaper = Some("C:\\orig.png".to_string());
        backend
            .state
            .lock()
            .unwrap()
            .cursors
            .insert("Arrow".into(), "C:\\orig.cur".into());

        let mut journal = WindowsChangeJournal::default();
        journal.record_wallpaper_baseline(&backend).unwrap();
        journal.record_cursor_baseline("Arrow", &backend).unwrap();

        // Simulate applying theme 1 and theme 2; journal must retain original pre-theme68 values.
        backend
            .set_wallpaper(Path::new("C:\\theme1.png"), WallpaperFitMode::Fill)
            .unwrap();
        journal.record_wallpaper_baseline(&backend).unwrap();
        assert_eq!(
            journal.wallpaper.as_ref().unwrap().as_deref(),
            Some("C:\\orig.png")
        );

        backend
            .set_cursor_roles(&[("Arrow", Some("C:\\theme2.cur"))])
            .unwrap();
        journal.save(&jpath).unwrap();

        // Restore defaults; note missing orig.png won't overwrite, cursor restores cleanly.
        journal.restore_all(&backend, &jpath).unwrap();
        assert_eq!(
            backend.get_cursor_role("Arrow").unwrap().as_deref(),
            Some("C:\\orig.cur")
        );
        assert!(!journal.summary().has_restore_point);

        let _ = fs::remove_dir_all(&dir);
    }
}
