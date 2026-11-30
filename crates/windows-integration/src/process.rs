use crate::to_wide_null;
use std::path::Path;
use theme68_common::{Result, Theme68Error};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
use windows::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, OpenProcess, CREATE_NO_WINDOW, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, STARTUPINFOW,
};

/// Spawns an executable cleanly without creating a console window and returns its PID.
pub fn spawn_detached_executable(exe_path: &Path, args: &[&str]) -> Result<u32> {
    if !exe_path.exists() {
        return Err(Theme68Error::NotFound(format!(
            "executable not found: {}",
            exe_path.display()
        )));
    }

    let mut cmd_line = format!("\"{}\"", exe_path.display());
    for arg in args {
        cmd_line.push(' ');
        if arg.contains(' ') {
            cmd_line.push('"');
            cmd_line.push_str(arg);
            cmd_line.push('"');
        } else {
            cmd_line.push_str(arg);
        }
    }

    let mut cmd_wide = to_wide_null(&cmd_line);
    let working_dir = exe_path
        .parent()
        .map(|p| to_wide_null(&p.to_string_lossy()));

    let si = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut pi = PROCESS_INFORMATION::default();

    unsafe {
        CreateProcessW(
            PCWSTR::null(),
            Some(PWSTR(cmd_wide.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW,
            None,
            working_dir
                .as_ref()
                .map_or(PCWSTR::null(), |w| PCWSTR(w.as_ptr())),
            &si,
            &mut pi,
        )
        .map_err(|e| {
            Theme68Error::Windows(format!(
                "CreateProcessW('{}') failed: {e}",
                exe_path.display()
            ))
        })?;

        let pid = pi.dwProcessId;
        let _ = CloseHandle(pi.hThread);
        let _ = CloseHandle(pi.hProcess);
        Ok(pid)
    }
}

/// Checks whether a process with `pid` is still active.
pub fn is_process_alive(pid: u32) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut exit_code = 0u32;
        let alive = GetExitCodeProcess(handle, &mut exit_code).is_ok()
            && exit_code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(handle);
        alive
    }
}
