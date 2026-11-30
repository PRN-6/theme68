use crate::to_wide_null;
use theme68_common::CapabilitySupport;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFOEXW,
    MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, IsIconic, IsWindowVisible,
};

#[derive(Debug, Clone)]
pub struct DisplayMonitorInfo {
    pub device_name: String,
    pub bounds: RECT,
    pub work_area: RECT,
    pub dpi_x: u32,
    pub dpi_y: u32,
    pub primary: bool,
}

#[repr(C)]
struct RtlOsVersionInfoExW {
    dw_os_version_info_size: u32,
    dw_major_version: u32,
    dw_minor_version: u32,
    dw_build_number: u32,
    dw_platform_id: u32,
    sz_csd_version: [u16; 128],
    w_service_pack_major: u16,
    w_service_pack_minor: u16,
    w_suite_mask: u16,
    w_product_type: u8,
    w_reserved: u8,
}

/// Queries the true Windows major/minor/build numbers via `ntdll!RtlGetVersion`.
pub fn query_windows_version() -> (u32, u32, u32) {
    type RtlGetVersionFn = unsafe extern "system" fn(*mut RtlOsVersionInfoExW) -> i32;
    unsafe {
        let ntdll = to_wide_null("ntdll.dll");
        if let Ok(module) = GetModuleHandleW(PCWSTR(ntdll.as_ptr())) {
            if let Some(proc_addr) = GetProcAddress(module, windows::core::s!("RtlGetVersion")) {
                let rtl_get_version: RtlGetVersionFn = std::mem::transmute(proc_addr);
                let mut info = std::mem::zeroed::<RtlOsVersionInfoExW>();
                info.dw_os_version_info_size = std::mem::size_of::<RtlOsVersionInfoExW>() as u32;
                if rtl_get_version(&mut info) == 0 {
                    return (
                        info.dw_major_version,
                        info.dw_minor_version,
                        info.dw_build_number,
                    );
                }
            }
        }
    }
    (10, 0, 0)
}

/// Feature-detects OS support and experimental capability availability.
pub fn detect_capabilities(gpu_name_present: bool) -> CapabilitySupport {
    let (major, _minor, build) = query_windows_version();
    let os_name = if major >= 10 && build >= 22000 {
        format!("Windows 11 (Build {build})")
    } else if major >= 10 {
        format!("Windows 10 (Build {build})")
    } else {
        format!("Windows {major} (Build {build})")
    };

    CapabilitySupport {
        os_name,
        os_build: build,
        dark_mode_supported: build >= 17763,
        accent_color_supported: build >= 10240,
        desktop_wallpaper_com_supported: true,
        animated_wallpaper_experimental_available: can_locate_worker_host(),
        taskbar_transparency_supported: build >= 10240,
        taskbar_blur_experimental_supported: (17763..26100).contains(&build),
        gpu_metrics_supported: gpu_name_present,
    }
}

/// Checks whether a non-shell foreground window covers an entire monitor (fullscreen / borderless game).
pub fn is_foreground_fullscreen() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return false;
        }

        // Exclude UWP/DWM cloaked windows.
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return false;
        }

        let mut class_buf = [0u16; 128];
        let class_len = GetClassNameW(hwnd, &mut class_buf);
        let class_name = String::from_utf16_lossy(&class_buf[..class_len.max(0) as usize]);
        if matches!(
            class_name.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }

        let mut win_rect = RECT::default();
        if GetWindowRect(hwnd, &mut win_rect).is_err() {
            return false;
        }

        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(hmon, &mut mi.monitorInfo).as_bool() {
            return false;
        }

        let mr = mi.monitorInfo.rcMonitor;
        win_rect.left <= mr.left
            && win_rect.top <= mr.top
            && win_rect.right >= mr.right
            && win_rect.bottom >= mr.bottom
    }
}

/// Returns whether the desktop shell appears foreground-focused or visible.
pub fn is_desktop_foreground() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return true;
        }
        let mut class_buf = [0u16; 128];
        let class_len = GetClassNameW(hwnd, &mut class_buf);
        let class_name = String::from_utf16_lossy(&class_buf[..class_len.max(0) as usize]);
        matches!(class_name.as_str(), "Progman" | "WorkerW")
    }
}

/// Enumerates all attached display monitors with DPI and work-area coordinates.
pub fn enumerate_monitors() -> Vec<DisplayMonitorInfo> {
    let mut monitors: Vec<DisplayMonitorInfo> = Vec::new();
    unsafe extern "system" fn enum_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data.0 as *mut Vec<DisplayMonitorInfo>);
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut mi.monitorInfo).as_bool() {
            let mut dpi_x = 96u32;
            let mut dpi_y = 96u32;
            let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
            let end = mi
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(mi.szDevice.len());
            list.push(DisplayMonitorInfo {
                device_name: String::from_utf16_lossy(&mi.szDevice[..end]),
                bounds: mi.monitorInfo.rcMonitor,
                work_area: mi.monitorInfo.rcWork,
                dpi_x,
                dpi_y,
                primary: (mi.monitorInfo.dwFlags & 1) != 0,
            });
        }
        BOOL(1)
    }

    unsafe {
        let ptr = &mut monitors as *mut Vec<DisplayMonitorInfo>;
        let _ = EnumDisplayMonitors(None, None, Some(enum_proc), LPARAM(ptr as isize));
    }
    monitors
}

fn can_locate_worker_host() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    let progman = to_wide_null("Progman");
    unsafe { FindWindowW(PCWSTR(progman.as_ptr()), PCWSTR::null()).is_ok() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_windows_build_and_monitors() {
        let (major, _minor, build) = query_windows_version();
        assert!(major >= 10);
        assert!(build > 0);
        let monitors = enumerate_monitors();
        assert!(!monitors.is_empty());
    }
}
