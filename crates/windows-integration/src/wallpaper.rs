use crate::to_wide_null;
use std::path::Path;
use theme68_common::{Result, Theme68Error, WallpaperFitMode};
use windows::core::PCWSTR;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    DesktopWallpaper, IDesktopWallpaper, DESKTOP_WALLPAPER_POSITION, DWPOS_CENTER, DWPOS_FILL,
    DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER,
    SPI_SETDESKWALLPAPER,
};

/// Balances successful per-thread COM initialization, including S_FALSE.
pub struct ComApartmentGuard(bool, std::marker::PhantomData<std::rc::Rc<()>>);
impl ComApartmentGuard {
    pub fn enter() -> Self {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            Self(hr.is_ok(), std::marker::PhantomData)
        }
    }
}
impl Drop for ComApartmentGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn to_dwpos(fit: WallpaperFitMode) -> DESKTOP_WALLPAPER_POSITION {
    match fit {
        WallpaperFitMode::Fill => DWPOS_FILL,
        WallpaperFitMode::Fit => DWPOS_FIT,
        WallpaperFitMode::Stretch => DWPOS_STRETCH,
        WallpaperFitMode::Center => DWPOS_CENTER,
        WallpaperFitMode::Tile => DWPOS_TILE,
        WallpaperFitMode::Span => DWPOS_SPAN,
    }
}

/// Reads the current primary desktop wallpaper path for snapshotting/restoration.
pub fn get_current_wallpaper() -> Result<Option<String>> {
    let mut buf = [0u16; 1024];
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr().cast()),
            Default::default(),
        )
        .map_err(|e| Theme68Error::Windows(format!("SPI_GETDESKWALLPAPER failed: {e}")))?;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    if s.is_empty() {
        Ok(None)
    } else {
        Ok(Some(s))
    }
}

/// Applies a static wallpaper across all monitors using `IDesktopWallpaper` with `SPI_SETDESKWALLPAPER` fallback.
pub fn set_static_wallpaper(image_path: &Path, fit: WallpaperFitMode) -> Result<()> {
    if !image_path.exists() {
        return Err(Theme68Error::NotFound(format!(
            "wallpaper image not found: {}",
            image_path.display()
        )));
    }
    let canonical = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    // Strip Windows extended-length prefix (`\\?\`) if present because DesktopWallpaper COM prefers standard Win32 paths.
    let display_str = canonical.to_string_lossy();
    let clean_path = display_str.strip_prefix(r"\\?\").unwrap_or(&display_str);
    let wide = to_wide_null(clean_path);

    let _com = ComApartmentGuard::enter();
    unsafe {
        if let Ok(dw) =
            CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
        {
            let _ = dw.SetPosition(to_dwpos(fit));
            if dw
                .SetWallpaper(PCWSTR::null(), PCWSTR(wide.as_ptr()))
                .is_ok()
            {
                return Ok(());
            }
        }

        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| Theme68Error::Windows(format!("SPI_SETDESKWALLPAPER failed: {e}")))?;
    }
    Ok(())
}

/// Applies a static wallpaper to a specific monitor ID (matching `IDesktopWallpaper::GetMonitorDevicePathAt`).
pub fn set_monitor_wallpaper(
    monitor_index_or_id: &str,
    image_path: &Path,
    fit: WallpaperFitMode,
) -> Result<()> {
    if !image_path.exists() {
        return Err(Theme68Error::NotFound(format!(
            "wallpaper image not found: {}",
            image_path.display()
        )));
    }
    let canonical = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let display_str = canonical.to_string_lossy();
    let clean_path = display_str.strip_prefix(r"\\?\").unwrap_or(&display_str);
    let wide_img = to_wide_null(clean_path);

    let _com = ComApartmentGuard::enter();
    unsafe {
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
            .map_err(|e| Theme68Error::Windows(format!("IDesktopWallpaper unavailable: {e}")))?;
        let _ = dw.SetPosition(to_dwpos(fit));

        let count = dw
            .GetMonitorDevicePathCount()
            .map_err(|e| Theme68Error::Windows(format!("GetMonitorDevicePathCount failed: {e}")))?;

        let target_index = monitor_index_or_id.parse::<u32>().ok();
        for idx in 0..count {
            let mon_id_pwstr = dw.GetMonitorDevicePathAt(idx).map_err(|e| {
                Theme68Error::Windows(format!("GetMonitorDevicePathAt failed: {e}"))
            })?;
            let mon_id = mon_id_pwstr.to_string().unwrap_or_default();
            let matched =
                target_index == Some(idx) || mon_id.eq_ignore_ascii_case(monitor_index_or_id);
            if matched {
                let res = dw.SetWallpaper(PCWSTR(mon_id_pwstr.0), PCWSTR(wide_img.as_ptr()));
                CoTaskMemFree(Some(mon_id_pwstr.0.cast()));
                return res.map_err(|e| {
                    Theme68Error::Windows(format!("SetWallpaper(monitor) failed: {e}"))
                });
            }
            CoTaskMemFree(Some(mon_id_pwstr.0.cast()));
        }
    }

    Err(Theme68Error::NotFound(format!(
        "monitor '{monitor_index_or_id}' not found via IDesktopWallpaper"
    )))
}
