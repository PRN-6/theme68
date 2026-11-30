use theme68_windows_integration::to_wide_null;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, SendMessageTimeoutW, SMTO_NORMAL,
};

/// Result of probing Windows desktop `WorkerW` host availability for experimental
/// animated wallpaper hosting behind desktop icons.
#[derive(Debug, Clone)]
pub struct WorkerWProbeResult {
    pub supported: bool,
    pub host_hwnd: Option<isize>,
    pub reason: String,
}

/// Safely probes whether a `WorkerW` desktop layer exists behind `SHELLDLL_DefView`.
/// Never modifies Explorer binaries or hooks protected processes.
pub fn probe_workerw_host() -> WorkerWProbeResult {
    unsafe {
        let progman_w = to_wide_null("Progman");
        let Ok(progman) = FindWindowW(PCWSTR(progman_w.as_ptr()), PCWSTR::null()) else {
            return WorkerWProbeResult {
                supported: false,
                host_hwnd: None,
                reason: "Progman window unavailable in current desktop session".to_string(),
            };
        };

        let mut _result = 0usize;
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0x0D),
            LPARAM(1),
            SMTO_NORMAL,
            500,
            Some(&mut _result),
        );

        let mut found_worker: isize = 0;
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let defview_w = to_wide_null("SHELLDLL_DefView");
            if FindWindowExW(
                Some(hwnd),
                None,
                PCWSTR(defview_w.as_ptr()),
                PCWSTR::null(),
            )
            .is_ok()
            {
                let worker_w = to_wide_null("WorkerW");
                if let Ok(worker) =
                    FindWindowExW(None, Some(hwnd), PCWSTR(worker_w.as_ptr()), PCWSTR::null())
                {
                    *(lparam.0 as *mut isize) = worker.0 as isize;
                    return BOOL(0);
                }
            }
            BOOL(1)
        }

        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut found_worker as *mut isize as isize));

        if found_worker != 0 {
            WorkerWProbeResult {
                supported: true,
                host_hwnd: Some(found_worker),
                reason: "WorkerW desktop layer located".to_string(),
            }
        } else {
            WorkerWProbeResult {
                supported: false,
                host_hwnd: None,
                reason: "WorkerW layer unavailable on this Windows shell layout; static fallback active".to_string(),
            }
        }
    }
}
