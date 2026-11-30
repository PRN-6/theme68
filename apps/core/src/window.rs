use crate::engine::{
    handle_tray_action, CoreRuntime, WM_CORE_OPEN_DASHBOARD, WM_CORE_REFRESH_TRAY,
    WM_CORE_SYNC_TIMERS,
};
use crate::overlay_host::WM_CORE_APPLY_OVERLAY_MOVES;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use theme68_common::{Result, Theme68Error};
use theme68_tray::{TrayController, WM_TRAY_CALLBACK};
use theme68_windows_integration::to_wide_null;
use tracing::{error, info, warn};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    RegisterPowerSettingNotification, UnregisterPowerSettingNotification, POWERBROADCAST_SETTING,
};
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::System::SystemServices::GUID_SESSION_DISPLAY_STATUS;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, KillTimer, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SetTimer, SetWindowLongPtrW, TranslateMessage, CREATESTRUCTW,
    CW_USEDEFAULT, EVENT_SYSTEM_FOREGROUND, GWLP_USERDATA, HMENU, MSG, PBT_APMPOWERSTATUSCHANGE,
    PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, PBT_POWERSETTINGCHANGE, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_CLOSE, WM_CREATE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSEXW,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

const WM_ENVIRONMENT_CHANGED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 203;
const TIMER_ENV_CHECK_ID: usize = 1;
const TIMER_SMOKE_EXIT_ID: usize = 2;
const WTS_SESSION_LOCK: u32 = 0x7;
const WTS_SESSION_UNLOCK: u32 = 0x8;

static HOOK_TARGET_HWND: AtomicIsize = AtomicIsize::new(0);

struct WindowContext {
    runtime: Arc<Mutex<CoreRuntime>>,
    tray: TrayController,
    taskbar_created_msg: u32,
    env_timer_armed: bool,
}

/// Runs the native event-driven Win32 message loop for `theme68-core.exe`.
///
/// Uses an invisible top-level window (with `WS_EX_TOOLWINDOW`, never shown) so Windows delivers
/// broadcast events (`TaskbarCreated`, `WM_POWERBROADCAST`, `WM_SETTINGCHANGE`, `WM_DISPLAYCHANGE`,
/// and `WM_WTSSESSION_CHANGE`) without creating any taskbar button.
pub fn run_message_loop(
    runtime: Arc<Mutex<CoreRuntime>>,
    open_dashboard_on_start: bool,
    initial_route: Option<String>,
    smoke_exit_ms: Option<u64>,
) -> Result<()> {
    unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null())
            .map_err(|e| Theme68Error::Windows(format!("GetModuleHandleW failed: {e}")))?;

        let class_name = to_wide_null("theme68_CoreHiddenWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };

        if RegisterClassExW(&wc) == 0 {
            return Err(Theme68Error::Windows(
                "RegisterClassExW failed for theme68-core".to_string(),
            ));
        }

        let taskbar_created_wide = to_wide_null("TaskbarCreated");
        let taskbar_created_msg = RegisterWindowMessageW(PCWSTR(taskbar_created_wide.as_ptr()));

        let initial_tooltip = runtime.lock().unwrap().tray_tooltip();
        let pending = PendingInit {
            runtime: Arc::clone(&runtime),
            taskbar_created_msg,
            initial_tooltip,
        };

        let title = to_wide_null("theme68 Core Engine");
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            Some(HMENU::default()),
            Some(hinstance.into()),
            Some(std::ptr::from_ref(&pending).cast()),
        )
        .map_err(|e| Theme68Error::Windows(format!("CreateWindowExW failed: {e}")))?;

        {
            let mut rt = runtime.lock().unwrap();
            rt.main_hwnd = hwnd.0 as isize;
            rt.overlay_host.set_notify_hwnd(hwnd.0 as isize);
        }
        HOOK_TARGET_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
        let fg_hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let display_notification = RegisterPowerSettingNotification(
            windows::Win32::Foundation::HANDLE(hwnd.0),
            &GUID_SESSION_DISPLAY_STATUS,
            windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE,
        );
        if let Err(err) = &display_notification {
            warn!("Display notifications unavailable: {err}");
        }
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        if let Some(ms) = smoke_exit_ms {
            let _ = SetTimer(Some(hwnd), TIMER_SMOKE_EXIT_ID, ms.max(50) as u32, None);
        }

        if open_dashboard_on_start {
            let mut rt = runtime.lock().unwrap();
            if let Err(err) = rt.launch_or_focus_dashboard(initial_route) {
                warn!("Could not auto-launch dashboard: {err}");
            }
        }
        let _ = PostMessageW(Some(hwnd), WM_CORE_SYNC_TIMERS, WPARAM(0), LPARAM(0));

        let mut msg = MSG::default();
        let result = loop {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => {
                    break Err(Theme68Error::Windows(format!(
                        "GetMessageW failed: {}",
                        std::io::Error::last_os_error()
                    )))
                }
                0 => break Ok(()),
                _ => {}
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        };
        HOOK_TARGET_HWND.store(0, Ordering::SeqCst);
        if !fg_hook.is_invalid() {
            let _ = UnhookWinEvent(fg_hook);
        }
        if let Ok(handle) = display_notification {
            let _ = UnregisterPowerSettingNotification(handle);
        }
        result
    }
}

unsafe extern "system" fn foreground_win_event_proc(
    _hwineventhook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _idobject: i32,
    _idchild: i32,
    _ideventthread: u32,
    _dwmseventtime: u32,
) {
    let target = HOOK_TARGET_HWND.load(Ordering::Relaxed);
    if target != 0 {
        let _ = PostMessageW(
            Some(HWND(target as *mut core::ffi::c_void)),
            WM_ENVIRONMENT_CHANGED,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

unsafe fn sync_env_timer(hwnd: HWND, needed: bool, armed: &mut bool) {
    if needed && !*armed {
        let _ = SetTimer(Some(hwnd), TIMER_ENV_CHECK_ID, 2000, None);
        *armed = true;
    } else if !needed && *armed {
        let _ = KillTimer(Some(hwnd), TIMER_ENV_CHECK_ID);
        *armed = false;
    }
}

struct PendingInit {
    runtime: Arc<Mutex<CoreRuntime>>,
    taskbar_created_msg: u32,
    initial_tooltip: String,
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        if !cs.lpCreateParams.is_null() {
            // CreateWindowExW delivers WM_CREATE synchronously on this thread.
            let pending = &*cs.lpCreateParams.cast::<PendingInit>();
            match TrayController::new(hwnd, &pending.initial_tooltip) {
                Ok(mut tray) => {
                    if let Err(err) = tray.install() {
                        warn!(
                            "Initial tray icon registration deferred ({err}); will retry on TaskbarCreated."
                        );
                    }
                    let ctx = Box::new(WindowContext {
                        runtime: Arc::clone(&pending.runtime),
                        tray,
                        taskbar_created_msg: pending.taskbar_created_msg,
                        env_timer_armed: false,
                    });
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);
                }
                Err(err) => {
                    error!("Failed to load tray icon resource: {err}");
                    return LRESULT(-1);
                }
            }
        }
        return LRESULT(0);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowContext;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    // TrackPopupMenuEx pumps nested messages. Keep the runtime alive independently
    // of the window, which can be destroyed while the menu is open.
    if msg == WM_TRAY_CALLBACK {
        let runtime = Arc::clone(&(*ptr).runtime);
        let menu_state = runtime.lock().unwrap().tray_menu_state();
        if let Some(action) = TrayController::handle_tray_message(hwnd, wparam, lparam, &menu_state)
        {
            if GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0 && handle_tray_action(&runtime, action) {
                let _ = DestroyWindow(hwnd);
            }
        }
        return LRESULT(0);
    }
    if msg == WM_SETTINGCHANGE {
        // Windows may send this synchronously during a journalled registry update.
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(hwnd),
            WM_ENVIRONMENT_CHANGED,
            WPARAM(0),
            LPARAM(0),
        );
        return LRESULT(0);
    }
    let ctx = &mut *ptr;

    if msg == ctx.taskbar_created_msg && ctx.taskbar_created_msg != 0 {
        info!("Explorer TaskbarCreated received; restoring tray icon.");
        if let Err(err) = ctx.tray.handle_taskbar_created() {
            error!("Failed restoring tray icon after Explorer restart: {err}");
        }
        return LRESULT(0);
    }

    match msg {
        WM_CORE_REFRESH_TRAY => {
            let tip = ctx.runtime.lock().unwrap().tray_tooltip();
            ctx.tray.set_tooltip(&tip);
            LRESULT(0)
        }
        WM_CORE_SYNC_TIMERS => {
            let needed = ctx.runtime.lock().unwrap().needs_periodic_timer();
            sync_env_timer(hwnd, needed, &mut ctx.env_timer_armed);
            LRESULT(0)
        }
        WM_CORE_APPLY_OVERLAY_MOVES => {
            ctx.runtime.lock().unwrap().apply_pending_overlay_moves();
            LRESULT(0)
        }
        WM_CORE_OPEN_DASHBOARD => {
            let mut rt = ctx.runtime.lock().unwrap();
            let route = rt.pending_dashboard_route.take();
            if let Err(err) = rt.launch_or_focus_dashboard(route) {
                error!("Failed launching dashboard on IPC request: {err}");
                rt.last_error = Some(err.to_string());
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_ENV_CHECK_ID {
                ctx.runtime
                    .lock()
                    .unwrap()
                    .refresh_environment_and_metrics();
                let tip = ctx.runtime.lock().unwrap().tray_tooltip();
                ctx.tray.set_tooltip(&tip);
            } else if wparam.0 == TIMER_SMOKE_EXIT_ID {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_WTSSESSION_CHANGE => {
            let mut rt = ctx.runtime.lock().unwrap();
            match wparam.0 as u32 {
                WTS_SESSION_LOCK => {
                    rt.session_locked = true;
                    rt.refresh_environment_and_metrics();
                }
                WTS_SESSION_UNLOCK => {
                    rt.session_locked = false;
                    rt.refresh_environment_and_metrics();
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            let mut rt = ctx.runtime.lock().unwrap();
            match wparam.0 as u32 {
                PBT_APMSUSPEND => {
                    rt.display_off = true;
                    rt.refresh_environment_and_metrics();
                }
                PBT_APMRESUMEAUTOMATIC => {
                    rt.display_off = false;
                    rt.refresh_environment_and_metrics();
                }
                PBT_APMPOWERSTATUSCHANGE => rt.refresh_environment_and_metrics(),
                PBT_POWERSETTINGCHANGE if lparam.0 != 0 => {
                    let setting = lparam.0 as *const POWERBROADCAST_SETTING;
                    if (*setting).PowerSetting == GUID_SESSION_DISPLAY_STATUS
                        && (*setting).DataLength == 4
                    {
                        let data = std::ptr::addr_of!((*setting).Data)
                            .cast::<u32>()
                            .read_unaligned();
                        rt.display_off = data == 0;
                        rt.refresh_environment_and_metrics();
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_ENVIRONMENT_CHANGED => {
            let tip = {
                let mut rt = ctx.runtime.lock().unwrap();
                rt.refresh_environment_and_metrics();
                rt.tray_tooltip()
            };
            ctx.tray.set_tooltip(&tip);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(Some(hwnd), TIMER_ENV_CHECK_ID);
            let _ = KillTimer(Some(hwnd), TIMER_SMOKE_EXIT_ID);
            let _ = WTSUnRegisterSessionNotification(hwnd);
            ctx.tray.remove();
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
