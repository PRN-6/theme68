#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{Manager, RunEvent, State, WindowEvent};
use theme68_common::{
    EngineStateSnapshot, ModuleId, PerformanceProfile, SystemMetrics, ThemeSummary, CORE_EXE_NAME,
};
use theme68_configuration::AppConfig;
use theme68_ipc::{IpcCommand, IpcPayload, IpcRequest, NamedPipeClient};
use theme68_security::current_user_sid_string;
use theme68_windows_integration::{spawn_detached_executable, SingleInstanceGuard};

struct DashboardState {
    next_request_id: AtomicU64,
    initial_route: Option<String>,
}

impl DashboardState {
    fn next_id(&self) -> u64 {
        self.next_request_id.fetch_add(1, Ordering::Relaxed)
    }
}

fn send_core_command(state: &DashboardState, command: IpcCommand) -> Result<IpcPayload, String> {
    let client = NamedPipeClient::default_for_current_user().map_err(|e| e.to_string())?;
    let req = IpcRequest::new(state.next_id(), command);
    let resp = client.send(&req).map_err(|e| e.to_string())?;
    if !resp.ok {
        return Err(resp
            .error
            .unwrap_or_else(|| "core returned an unspecified error".to_string()));
    }
    Ok(resp.payload.unwrap_or(IpcPayload::Ack))
}

fn resolve_core_executable() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let sibling = dir.join(CORE_EXE_NAME);
    if sibling.exists() {
        return Some(sibling);
    }
    for ancestor in exe.ancestors().take(5) {
        for profile in ["debug", "release"] {
            let candidate = ancestor.join("target").join(profile).join(CORE_EXE_NAME);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn ensure_core_connected() {
    let Ok(client) = NamedPipeClient::default_for_current_user() else {
        return;
    };
    if client.send(&IpcRequest::new(1, IpcCommand::Ping)).is_err() {
        if let Some(core_exe) = resolve_core_executable() {
            let _ = spawn_detached_executable(&core_exe, &[]);
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline {
                if client.send(&IpcRequest::new(2, IpcCommand::Ping)).is_ok() {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
    let _ = client.send(&IpcRequest::new(
        3,
        IpcCommand::RegisterDashboardPid {
            pid: std::process::id(),
        },
    ));
}

fn unregister_dashboard_from_core() {
    if let Ok(client) = NamedPipeClient::default_for_current_user() {
        let _ = client.send(&IpcRequest::new(
            999_999,
            IpcCommand::UnregisterDashboardPid {
                pid: std::process::id(),
            },
        ));
    }
}

#[tauri::command]
fn get_initial_route(state: State<'_, DashboardState>) -> Option<String> {
    state.initial_route.clone()
}

#[tauri::command]
fn get_snapshot(state: State<'_, DashboardState>) -> Result<EngineStateSnapshot, String> {
    match send_core_command(&state, IpcCommand::GetSnapshot)? {
        IpcPayload::Snapshot { snapshot } => Ok(*snapshot),
        other => Err(format!("unexpected IPC payload: {other:?}")),
    }
}

#[tauri::command]
fn get_metrics(state: State<'_, DashboardState>) -> Result<SystemMetrics, String> {
    match send_core_command(&state, IpcCommand::GetMetrics)? {
        IpcPayload::Metrics { metrics } => Ok(metrics),
        other => Err(format!("unexpected IPC payload: {other:?}")),
    }
}

#[tauri::command]
fn get_config(state: State<'_, DashboardState>) -> Result<AppConfig, String> {
    match send_core_command(&state, IpcCommand::GetConfig)? {
        IpcPayload::Config { config } => Ok(*config),
        other => Err(format!("unexpected IPC payload: {other:?}")),
    }
}

#[tauri::command]
fn update_config(state: State<'_, DashboardState>, config: AppConfig) -> Result<(), String> {
    send_core_command(
        &state,
        IpcCommand::UpdateConfig {
            config: Box::new(config),
        },
    )?;
    Ok(())
}

#[tauri::command]
fn set_performance_profile(
    state: State<'_, DashboardState>,
    profile: PerformanceProfile,
) -> Result<(), String> {
    send_core_command(&state, IpcCommand::SetPerformanceProfile { profile })?;
    Ok(())
}

#[tauri::command]
fn set_module_enabled(
    state: State<'_, DashboardState>,
    module: ModuleId,
    enabled: bool,
) -> Result<(), String> {
    send_core_command(&state, IpcCommand::SetModuleEnabled { module, enabled })?;
    Ok(())
}

#[tauri::command]
fn pause_animations(state: State<'_, DashboardState>) -> Result<(), String> {
    send_core_command(&state, IpcCommand::PauseAnimations)?;
    Ok(())
}

#[tauri::command]
fn resume_animations(state: State<'_, DashboardState>) -> Result<(), String> {
    send_core_command(&state, IpcCommand::ResumeAnimations)?;
    Ok(())
}

#[tauri::command]
fn list_themes(state: State<'_, DashboardState>) -> Result<Vec<ThemeSummary>, String> {
    match send_core_command(&state, IpcCommand::ListThemes)? {
        IpcPayload::Themes { themes } => Ok(themes),
        other => Err(format!("unexpected IPC payload: {other:?}")),
    }
}

#[tauri::command]
fn apply_theme(state: State<'_, DashboardState>, theme_id: String) -> Result<(), String> {
    send_core_command(&state, IpcCommand::ApplyTheme { theme_id })?;
    Ok(())
}

#[tauri::command]
fn preview_theme(state: State<'_, DashboardState>, theme_id: String) -> Result<(), String> {
    send_core_command(&state, IpcCommand::PreviewTheme { theme_id })?;
    Ok(())
}

#[tauri::command]
fn revert_preview(state: State<'_, DashboardState>) -> Result<(), String> {
    send_core_command(&state, IpcCommand::RevertPreview)?;
    Ok(())
}

#[tauri::command]
fn edit_theme(
    state: State<'_, DashboardState>,
    theme_id: String,
    name: String,
    author: String,
    description: String,
) -> Result<ThemeSummary, String> {
    match send_core_command(
        &state,
        IpcCommand::EditTheme {
            theme_id,
            name,
            author,
            description,
        },
    )? {
        IpcPayload::ThemeSummary { theme } => Ok(theme),
        other => Err(format!("unexpected IPC payload: {other:?}")),
    }
}

#[tauri::command]
fn import_theme(
    state: State<'_, DashboardState>,
    archive_path: String,
) -> Result<ThemeSummary, String> {
    match send_core_command(&state, IpcCommand::ImportTheme { archive_path })? {
        IpcPayload::ThemeSummary { theme } => Ok(theme),
        other => Err(format!("unexpected IPC payload: {other:?}")),
    }
}

#[tauri::command]
fn export_theme(
    state: State<'_, DashboardState>,
    theme_id: String,
    destination_path: String,
) -> Result<(), String> {
    send_core_command(
        &state,
        IpcCommand::ExportTheme {
            theme_id,
            destination_path,
        },
    )?;
    Ok(())
}

#[tauri::command]
fn create_theme_from_current(
    state: State<'_, DashboardState>,
    theme_id: String,
    name: String,
    author: String,
    description: String,
) -> Result<ThemeSummary, String> {
    match send_core_command(
        &state,
        IpcCommand::CreateThemeFromCurrent {
            theme_id,
            name,
            author,
            description,
        },
    )? {
        IpcPayload::ThemeSummary { theme } => Ok(theme),
        other => Err(format!("unexpected IPC payload: {other:?}")),
    }
}

#[tauri::command]
fn duplicate_theme(
    state: State<'_, DashboardState>,
    source_theme_id: String,
    new_theme_id: String,
    new_name: String,
) -> Result<ThemeSummary, String> {
    match send_core_command(
        &state,
        IpcCommand::DuplicateTheme {
            source_theme_id,
            new_theme_id,
            new_name,
        },
    )? {
        IpcPayload::ThemeSummary { theme } => Ok(theme),
        other => Err(format!("unexpected IPC payload: {other:?}")),
    }
}

#[tauri::command]
fn delete_theme(state: State<'_, DashboardState>, theme_id: String) -> Result<(), String> {
    send_core_command(&state, IpcCommand::DeleteTheme { theme_id })?;
    Ok(())
}

#[tauri::command]
fn restore_windows_defaults(state: State<'_, DashboardState>) -> Result<(), String> {
    send_core_command(&state, IpcCommand::RestoreWindowsDefaults)?;
    Ok(())
}

#[tauri::command]
fn set_startup_enabled(state: State<'_, DashboardState>, enabled: bool) -> Result<(), String> {
    send_core_command(&state, IpcCommand::SetStartupEnabled { enabled })?;
    Ok(())
}

#[tauri::command]
fn preview_sound(state: State<'_, DashboardState>, wav_path: String) -> Result<(), String> {
    send_core_command(&state, IpcCommand::PreviewSound { wav_path })?;
    Ok(())
}

#[tauri::command]
fn shutdown_core(state: State<'_, DashboardState>) -> Result<(), String> {
    send_core_command(&state, IpcCommand::ShutdownCore)?;
    Ok(())
}

fn parse_cli() -> (Option<String>, Option<u64>) {
    let mut route = None;
    let mut smoke_exit_ms = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--route" => route = args.next(),
            "--smoke-exit-ms" => {
                if let Some(val) = args.next() {
                    smoke_exit_ms = val.parse::<u64>().ok();
                }
            }
            _ => {}
        }
    }
    (route, smoke_exit_ms)
}

fn main() {
    let sid = current_user_sid_string().unwrap_or_else(|_| "user".to_string());
    let guard_name = format!("Local\\theme68-dashboard-{sid}");
    let Ok(Some(_single_instance)) = SingleInstanceGuard::try_acquire(&guard_name) else {
        return;
    };

    let (initial_route, smoke_exit_ms) = parse_cli();
    ensure_core_connected();

    let app = tauri::Builder::default()
        .manage(DashboardState {
            next_request_id: AtomicU64::new(10),
            initial_route,
        })
        .setup(move |app| {
            if let Some(ms) = smoke_exit_ms {
                let handle = app.handle().clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(ms.max(100)));
                    if let Some(win) = handle.get_webview_window("main") {
                        let _ = win.close();
                    }
                    handle.exit(0);
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_route,
            get_snapshot,
            get_metrics,
            get_config,
            update_config,
            set_performance_profile,
            set_module_enabled,
            pause_animations,
            resume_animations,
            list_themes,
            apply_theme,
            preview_theme,
            revert_preview,
            edit_theme,
            import_theme,
            export_theme,
            create_theme_from_current,
            duplicate_theme,
            delete_theme,
            restore_windows_defaults,
            set_startup_enabled,
            preview_sound,
            shutdown_core,
        ])
        .build(tauri::generate_context!())
        .expect("error building theme68 dashboard");

    app.run(|app_handle, event| {
        if let RunEvent::WindowEvent {
            event: WindowEvent::CloseRequested { .. },
            ..
        } = event
        {
            unregister_dashboard_from_core();
            app_handle.exit(0);
        } else if let RunEvent::Exit = event {
            unregister_dashboard_from_core();
        }
    });
}
