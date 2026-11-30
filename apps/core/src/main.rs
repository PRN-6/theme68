#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod overlay_host;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    if let Err(err) = run() {
        tracing::error!("Fatal theme68-core error: {err}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("theme68-core is only supported on Windows.");
    std::process::exit(1);
}

#[cfg(windows)]
struct LaunchOptions {
    startup: bool,
    open_dashboard: bool,
    route: Option<String>,
    smoke_exit_ms: Option<u64>,
    restore_defaults_and_exit: bool,
}

#[cfg(windows)]
fn parse_args() -> LaunchOptions {
    let mut opts = LaunchOptions {
        startup: false,
        open_dashboard: false,
        route: None,
        smoke_exit_ms: None,
        restore_defaults_and_exit: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--startup" => opts.startup = true,
            "--open-dashboard" => opts.open_dashboard = true,
            "--route" => opts.route = args.next(),
            "--smoke-exit-ms" => {
                if let Some(val) = args.next() {
                    opts.smoke_exit_ms = val.parse::<u64>().ok();
                }
            }
            "--restore-defaults-and-exit" => opts.restore_defaults_and_exit = true,
            _ => {}
        }
    }
    opts
}

#[cfg(windows)]
fn init_logging(paths: &theme68_common::AppPaths) {
    let log_file = paths.logs_dir.join("theme68-core.log");
    // Rotate oversized log (> 2 MiB) so disk usage stays bounded.
    if let Ok(meta) = std::fs::metadata(&log_file) {
        if meta.len() > 2 * 1024 * 1024 {
            let backup = paths.logs_dir.join("theme68-core.prev.log");
            let _ = std::fs::remove_file(&backup);
            let _ = std::fs::rename(&log_file, backup);
        }
    }

    if let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_file)
    {
        let _ = tracing_subscriber::fmt()
            .with_writer(std::sync::Mutex::new(file))
            .with_ansi(false)
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
            )
            .try_init();
    }
}

#[cfg(windows)]
fn run() -> theme68_common::Result<()> {
    use std::sync::{Arc, Mutex};
    use theme68_common::AppPaths;
    use theme68_ipc::{
        default_pipe_name, IpcCommand, IpcRequest, NamedPipeClient, NamedPipeServer,
    };
    use theme68_security::current_user_sid_string;
    use theme68_windows_integration::{repair_invalid_startup_entry, SingleInstanceGuard};

    let opts = parse_args();
    let paths = AppPaths::resolve_default()?;
    paths.ensure_dirs()?;
    init_logging(&paths);

    let sid_suffix = current_user_sid_string()?;
    let mutex_name = format!("Local\\theme68-core-{sid_suffix}");
    let Some(_instance_guard) = SingleInstanceGuard::try_acquire(&mutex_name)? else {
        tracing::info!("Another theme68-core instance is already running.");
        if opts.restore_defaults_and_exit {
            let reply = NamedPipeClient::default_for_current_user()?
                .send(&IpcRequest::new(1, IpcCommand::RestoreWindowsDefaults))?;
            if !reply.ok {
                return Err(theme68_common::Theme68Error::Ipc(
                    reply.error.unwrap_or_else(|| "restore failed".into()),
                ));
            }
        } else if opts.open_dashboard {
            if let Ok(client) = NamedPipeClient::default_for_current_user() {
                let _ = client.send(&IpcRequest::new(
                    1,
                    IpcCommand::OpenDashboard { route: opts.route },
                ));
            }
        }
        return Ok(());
    };

    if opts.restore_defaults_and_exit {
        let mut rt = engine::CoreRuntime::initialize(paths)?;
        return rt.restore_windows_defaults();
    }

    if let Ok(true) = repair_invalid_startup_entry() {
        tracing::warn!("Cleaned up stale Windows startup registry entry.");
    }

    let mut runtime = engine::CoreRuntime::initialize(paths)?;
    runtime.sync_modules();
    let runtime = Arc::new(Mutex::new(runtime));

    let pipe_name = default_pipe_name()?;
    let ipc_runtime = Arc::clone(&runtime);
    let mut ipc_server = NamedPipeServer::start(
        pipe_name.clone(),
        Arc::new(move |req| engine::handle_ipc_request(&ipc_runtime, req)),
    )?;
    tracing::info!("theme68-core IPC listening on {pipe_name}");

    let open_on_start = opts.open_dashboard
        || (opts.startup
            && runtime
                .lock()
                .unwrap()
                .config
                .general
                .launch_dashboard_on_startup);

    let exit_res = window::run_message_loop(
        Arc::clone(&runtime),
        open_on_start,
        opts.route,
        opts.smoke_exit_ms,
    );

    ipc_server.stop();
    if let Ok(mut rt) = runtime.lock() {
        rt.shutdown();
    }
    exit_res
}
