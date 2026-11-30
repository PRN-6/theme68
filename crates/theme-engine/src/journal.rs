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
    fn get_explorer_accent_menu(&self) -> Result<Option<u32>> {
        Ok(None)
    }
    fn get_explorer_start_color_menu(&self) -> Result<Option<u32>> {
        Ok(None)
    }
    fn get_explorer_accent_palette(&self) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }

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
    fn restore_raw_binary(
        &self,
        _key: &str,
        _value_name: &str,
        _value: Option<&[u8]>,
    ) -> Result<()> {
        Ok(())
    }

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
    #[serde(default)]
    pub accent_palette: Option<Option<Vec<u8>>>,
    #[serde(default)]
    expected_wallpaper: Option<String>,
    #[serde(default)]
    expected_dwords: BTreeMap<String, u32>,
    #[serde(default)]
    expected_cursors: BTreeMap<String, String>,
    #[serde(default)]
    expected_sounds: BTreeMap<String, String>,
    #[serde(default)]
    expected_accent_palette: Option<Vec<u8>>,
    pub last_modified_unix_ms: Option<u64>,
}

impl WindowsChangeJournal {
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err.into()),
        }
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
            + usize::from(self.accent_palette.is_some())
            + self.dwords.len()
            + self.cursor_roles.len()
            + self.sound_events.len();
        WindowsJournalSummary {
            tracked_entries: tracked,
            last_modified_unix_ms: self.last_modified_unix_ms,
            has_restore_point: tracked > 0,
        }
    }

    pub fn record_accent_palette_baseline(
        &mut self,
        applied: &[u8],
        backend: &dyn WindowsSettingsBackend,
    ) -> Result<()> {
        let current = backend.get_explorer_accent_palette()?;
        if self.accent_palette.is_none()
            || self
                .expected_accent_palette
                .as_ref()
                .is_some_and(|p| Some(p) != current.as_ref())
        {
            self.accent_palette = Some(current);
        }
        self.expected_accent_palette = Some(applied.to_vec());
        Ok(())
    }

    pub fn record_wallpaper_baseline(
        &mut self,
        applied: Option<&Path>,
        backend: &dyn WindowsSettingsBackend,
    ) -> Result<()> {
        let current = backend.get_wallpaper()?;
        if self.wallpaper.is_none()
            || self
                .expected_wallpaper
                .as_ref()
                .is_some_and(|p| Some(p) != current.as_ref())
        {
            self.wallpaper = Some(current);
        }
        self.expected_wallpaper = applied.map(|p| p.to_string_lossy().into_owned());
        Ok(())
    }

    pub fn record_dword_baseline(
        &mut self,
        id: &str,
        expected: u32,
        reader: impl FnOnce() -> Result<Option<u32>>,
    ) -> Result<()> {
        let current = reader()?;
        if !self.dwords.contains_key(id)
            || self
                .expected_dwords
                .get(id)
                .is_some_and(|v| Some(*v) != current)
        {
            self.dwords.insert(id.to_string(), current);
        }
        self.expected_dwords.insert(id.to_string(), expected);
        Ok(())
    }

    pub fn record_cursor_baseline(
        &mut self,
        role: &str,
        applied: &str,
        backend: &dyn WindowsSettingsBackend,
    ) -> Result<()> {
        let current = backend.get_cursor_role(role)?;
        if !self.cursor_roles.contains_key(role)
            || self
                .expected_cursors
                .get(role)
                .is_some_and(|v| Some(v) != current.as_ref())
        {
            self.cursor_roles.insert(role.to_string(), current);
        }
        self.expected_cursors
            .insert(role.to_string(), applied.to_string());
        Ok(())
    }

    pub fn record_sound_baseline(
        &mut self,
        event: &str,
        applied: &str,
        backend: &dyn WindowsSettingsBackend,
    ) -> Result<()> {
        let current = backend.get_sound_event(event)?;
        if !self.sound_events.contains_key(event)
            || self
                .expected_sounds
                .get(event)
                .is_some_and(|v| Some(v) != current.as_ref())
        {
            self.sound_events.insert(event.to_string(), current);
        }
        self.expected_sounds
            .insert(event.to_string(), applied.to_string());
        Ok(())
    }

    /// Restores every setting recorded in this journal and clears the journal on success.
    pub fn restore_all(
        &mut self,
        backend: &dyn WindowsSettingsBackend,
        journal_path: &Path,
    ) -> Result<()> {
        // Keep legacy and externally changed values available for manual recovery.
        // No write is safe for an old entry that lacks an expected value.
        if self.summary().has_restore_point {
            write_atomic(
                &journal_path.with_extension("before-restore.json"),
                &serde_json::to_vec_pretty(self)?,
            )?;
        }
        self.restore_entries(backend, None)?;

        let mut cleared = Self::default();
        cleared.save(journal_path)?;
        *self = cleared;
        Ok(())
    }

    /// Rolls back only OS settings newly touched since `before` and restores `self`
    /// back to `before` so failed theme switches leave no leaked registry/wallpaper edits.
    pub fn rollback_added_since(
        &mut self,
        before: &Self,
        backend: &dyn WindowsSettingsBackend,
        journal_path: &Path,
    ) -> Result<()> {
        self.restore_entries(backend, Some(before))?;

        let mut restored = before.clone();
        restored.save(journal_path)?;
        *self = restored;
        Ok(())
    }

    fn restore_entries(
        &self,
        backend: &dyn WindowsSettingsBackend,
        skip_existing_from: Option<&Self>,
    ) -> Result<()> {
        let skip_wallpaper = skip_existing_from.is_some_and(|b| b.wallpaper.is_some());
        if !skip_wallpaper {
            if let (Some(Some(wp)), Some(expected)) = (&self.wallpaper, &self.expected_wallpaper) {
                let p = PathBuf::from(wp);
                if backend.get_wallpaper()?.as_ref() == Some(expected) && p.exists() {
                    backend.set_wallpaper(&p, WallpaperFitMode::Fill)?;
                }
            }
        }
        for (id, orig) in &self.dwords {
            if skip_existing_from.is_some_and(|b| b.dwords.contains_key(id)) {
                continue;
            }
            let Some(expected) = self.expected_dwords.get(id) else {
                continue;
            };
            if read_journal_dword(backend, id)? == Some(*expected) {
                if let Some((key, name)) = id.split_once('|') {
                    backend.restore_raw_dword(key, name, *orig)?;
                }
            }
        }
        let mut cursor_changed = false;
        for (role, orig) in &self.cursor_roles {
            if skip_existing_from.is_some_and(|b| b.cursor_roles.contains_key(role)) {
                continue;
            }
            if let Some(expected) = self.expected_cursors.get(role) {
                if backend.get_cursor_role(role)?.as_ref() == Some(expected) {
                    backend.restore_cursor_role(role, orig.as_deref())?;
                    cursor_changed = true;
                }
            }
        }
        if cursor_changed {
            backend.reload_cursors()?;
        }
        if !skip_existing_from.is_some_and(|b| b.accent_palette.is_some()) {
            if let (Some(orig), Some(expected)) =
                (&self.accent_palette, &self.expected_accent_palette)
            {
                if backend.get_explorer_accent_palette()?.as_ref() == Some(expected) {
                    backend.restore_raw_binary(
                        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent",
                        "AccentPalette",
                        orig.as_deref(),
                    )?;
                }
            }
        }
        for (event, orig) in &self.sound_events {
            if skip_existing_from.is_some_and(|b| b.sound_events.contains_key(event)) {
                continue;
            }
            if let Some(expected) = self.expected_sounds.get(event) {
                if backend.get_sound_event(event)?.as_ref() == Some(expected) {
                    backend.set_sound_event(event, orig.as_deref())?;
                }
            }
        }
        Ok(())
    }
}

fn read_journal_dword(backend: &dyn WindowsSettingsBackend, id: &str) -> Result<Option<u32>> {
    match id {
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|AppsUseLightTheme" => {
            backend.get_apps_light_theme()
        }
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|SystemUsesLightTheme" => {
            backend.get_system_light_theme()
        }
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|EnableTransparency" => {
            backend.get_enable_transparency()
        }
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|ColorPrevalence" => {
            backend.get_color_prevalence()
        }
        r"Software\Microsoft\Windows\DWM|AccentColor" => backend.get_dwm_accent_color(),
        r"Software\Microsoft\Windows\DWM|ColorizationColor" => backend.get_dwm_colorization_color(),
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel|{59031a47-3f72-44a7-89c5-5595fe6b30ee}" => {
            backend.get_desktop_icon_hidden()
        }
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent|AccentColorMenu" => {
            backend.get_explorer_accent_menu()
        }
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent|StartColorMenu" => {
            backend.get_explorer_start_color_menu()
        }
        _ => Ok(None),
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

    fn get_explorer_accent_menu(&self) -> Result<Option<u32>> {
        theme68_windows_integration::hkcu_read_dword(
            theme68_windows_integration::EXPLORER_ACCENT_KEY,
            "AccentColorMenu",
        )
    }

    fn get_explorer_start_color_menu(&self) -> Result<Option<u32>> {
        theme68_windows_integration::hkcu_read_dword(
            theme68_windows_integration::EXPLORER_ACCENT_KEY,
            "StartColorMenu",
        )
    }

    fn get_explorer_accent_palette(&self) -> Result<Option<Vec<u8>>> {
        theme68_windows_integration::hkcu_read_binary(
            theme68_windows_integration::EXPLORER_ACCENT_KEY,
            "AccentPalette",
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

    fn restore_raw_binary(&self, key: &str, value_name: &str, value: Option<&[u8]>) -> Result<()> {
        match value {
            Some(bytes) => theme68_windows_integration::hkcu_write_binary(key, value_name, bytes)?,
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
        journal
            .record_wallpaper_baseline(Some(Path::new("C:\\theme1.png")), &backend)
            .unwrap();
        journal
            .record_cursor_baseline("Arrow", "C:\\theme2.cur", &backend)
            .unwrap();

        // Simulate applying theme 1 and theme 2; journal must retain original pre-theme68 values.
        backend
            .set_wallpaper(Path::new("C:\\theme1.png"), WallpaperFitMode::Fill)
            .unwrap();
        journal
            .record_wallpaper_baseline(Some(Path::new("C:\\theme1.png")), &backend)
            .unwrap();
        assert_eq!(
            journal.wallpaper.as_ref().unwrap().as_deref(),
            Some("C:\\orig.png")
        );

        backend
            .set_cursor_roles(&[("Arrow", Some("C:\\theme2.cur"))])
            .unwrap();
        journal
            .record_sound_baseline("Test", "theme.wav", &backend)
            .unwrap();
        backend
            .set_sound_event("Test", Some("external.wav"))
            .unwrap();
        journal.save(&jpath).unwrap();
        let mut journal = WindowsChangeJournal::load(&jpath).unwrap();

        // Restore defaults; note missing orig.png won't overwrite, cursor restores cleanly.
        journal.restore_all(&backend, &jpath).unwrap();
        assert_eq!(
            backend.get_cursor_role("Arrow").unwrap().as_deref(),
            Some("C:\\orig.cur")
        );
        assert_eq!(
            backend.get_sound_event("Test").unwrap().as_deref(),
            Some("external.wav")
        );
        assert!(!journal.summary().has_restore_point);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rollback_added_since_restores_only_newly_touched_entries() {
        let dir = std::env::temp_dir().join(format!("theme68_rb_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let jpath = dir.join("journal.json");

        let backend = InMemoryWindowsBackend::default();
        backend
            .state
            .lock()
            .unwrap()
            .cursors
            .insert("Arrow".into(), "C:\\orig.cur".into());
        backend
            .state
            .lock()
            .unwrap()
            .sounds
            .insert("Notification".into(), "C:\\orig.wav".into());

        let mut journal = WindowsChangeJournal::default();
        journal
            .record_cursor_baseline("Arrow", "C:\\theme1.cur", &backend)
            .unwrap();
        backend
            .set_cursor_roles(&[("Arrow", Some("C:\\theme1.cur"))])
            .unwrap();
        let before = journal.clone();

        // Simulate partial apply of theme2 that touched Sound before failing.
        journal
            .record_sound_baseline("Notification", "C:\\theme2.wav", &backend)
            .unwrap();
        backend
            .set_sound_event("Notification", Some("C:\\theme2.wav"))
            .unwrap();

        journal
            .rollback_added_since(&before, &backend, &jpath)
            .unwrap();

        // Newly touched sound must be reverted, while pre-existing theme1 cursor stays untouched.
        assert_eq!(
            backend.get_sound_event("Notification").unwrap().as_deref(),
            Some("C:\\orig.wav")
        );
        assert_eq!(
            backend.get_cursor_role("Arrow").unwrap().as_deref(),
            Some("C:\\theme1.cur")
        );
        assert_eq!(journal.cursor_roles.len(), 1);
        assert!(journal.sound_events.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
