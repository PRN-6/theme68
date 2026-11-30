use crate::engine::{
    handle_tray_action, CoreRuntime, WM_CORE_OPEN_DASHBOARD, WM_CORE_REFRESH_TRAY,
};
use std::sync::{Arc, Mutex};
use theme68_common::{Result, Theme68Error};
use theme68_tray::{TrayController, WM_TRAY_CALLBACK};
use theme68_windows_integration::to_wide_null;
use tracing::{error, info, warn};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, KillTimer, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SetTimer, SetWindowLongPtrW, TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT, GWLP_USERDATA,
    HMENU, MSG, PBT_APMPOWERSTATUSCHANGE, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND,
    PBT_POWERSETTINGCHANGE, WM_CLOSE, WM_CREATE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSEXW,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

const TIMER_ENV_CHECK_ID: usize = 1;
const TIMER_SMOKE_EXIT_ID: usize = 2;
const WTS_SESSION_LOCK: u32 = 0x7;
const WTS_SESSION_UNLOCK: u32 = 0x8;

struct WindowContext {
    runtime: Arc<Mutex<CoreRuntime>>,
    tray: TrayController,
    taskbar_created_msg: u32,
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
        let boxed_runtime = Box::into_raw(Box::new(PendingInit {
            runtime: Arc::clone(&runtime),
            taskbar_created_msg,
            initial_tooltip,
        }));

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
            Some(boxed_runtime.cast()),
        )
        .map_err(|e| {
            let _ = Box::from_raw(boxed_runtime);
            Theme68Error::Windows(format!("CreateWindowExW failed: {e}"))
        })?;

        runtime.lock().unwrap().main_hwnd = hwnd.0 as isize;
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        let _ = SetTimer(Some(hwnd), TIMER_ENV_CHECK_ID, 2000, None);
        if let Some(ms) = smoke_exit_ms {
            let _ = SetTimer(Some(hwnd), TIMER_SMOKE_EXIT_ID, ms.max(50) as u32, None);
        }

        if open_dashboard_on_start {
            let mut rt = runtime.lock().unwrap();
            if let Err(err) = rt.launch_or_focus_dashboard(initial_route) {
                warn!("Could not auto-launch dashboard: {err}");
            }
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        Ok(())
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
            let pending = Box::from_raw(cs.lpCreateParams.cast::<PendingInit>());
            match TrayController::new(hwnd, &pending.initial_tooltip) {
                Ok(mut tray) => {
                    if let Err(err) = tray.install() {
                        warn!(
                            "Initial tray icon registration deferred ({err}); will retry on TaskbarCreated."
                        );
                    }
                    let ctx = Box::new(WindowContext {
                        runtime: pending.runtime,
                        tray,
                        taskbar_created_msg: pending.taskbar_created_msg,
                    });
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);
                }
                Err(err) => {
                    error!("Failed to load tray icon resource: {err}");
                }
            }
        }
        return LRESULT(0);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowContext;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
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
        WM_TRAY_CALLBACK => {
            let menu_state = ctx.runtime.lock().unwrap().tray_menu_state();
            if let Some(action) = ctx.tray.handle_tray_message(wparam, lparam, &menu_state) {
                let should_exit = handle_tray_action(&ctx.runtime, action);
                if should_exit {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_CORE_REFRESH_TRAY => {
            let tip = ctx.runtime.lock().unwrap().tray_tooltip();
            ctx.tray.set_tooltip(&tip);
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
                PBT_APMRESUMEAUTOMATIC | PBT_APMPOWERSTATUSCHANGE | PBT_POWERSETTINGCHANGE => {
                    rt.display_off = false;
                    rt.refresh_environment_and_metrics();
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            ctx.runtime
                .lock()
                .unwrap()
                .refresh_environment_and_metrics();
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
