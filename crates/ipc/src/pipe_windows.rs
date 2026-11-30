use crate::protocol::{decode_frame, encode_frame, IpcRequest, IpcResponse};
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use theme68_common::{Result, Theme68Error, MAX_IPC_MESSAGE_BYTES};
use theme68_security::{current_user_sid_string, PipeSecurityDescriptor};
use theme68_windows_integration::to_wide_null;
use tracing::{debug, error, warn};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_BROKEN_PIPE, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FlushFileBuffers, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL,
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_NONE,
    OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};

const PIPE_BUFFER_BYTES: u32 = 64 * 1024;
const MAX_CONCURRENT_IPC_WORKERS: usize = 16;

/// Returns the per-user Windows Named Pipe path for `theme68-core.exe`.
pub fn default_pipe_name() -> Result<String> {
    let sid = current_user_sid_string()?;
    let sanitized: String = sid
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Ok(format!(r"\\.\pipe\theme68-core-{sanitized}"))
}

pub type RequestHandler = Arc<dyn Fn(IpcRequest) -> IpcResponse + Send + Sync>;

/// Multi-client Windows Named Pipe IPC server restricted to the current authorized user SID.
pub struct NamedPipeServer {
    pipe_name: String,
    shutdown: Arc<AtomicBool>,
    accept_thread: Option<JoinHandle<()>>,
}

impl NamedPipeServer {
    /// Starts the Named Pipe listener on a dedicated background thread.
    pub fn start(pipe_name: String, handler: RequestHandler) -> Result<Self> {
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = Arc::clone(&shutdown);
        let name_clone = pipe_name.clone();

        let (ready, bound) = mpsc::sync_channel(1);

        let accept_thread = thread::Builder::new()
            .name("theme68-ipc-server".to_string())
            .spawn(move || {
                run_server_loop(&name_clone, shutdown_clone, handler, ready);
            })
            .map_err(|e| Theme68Error::Ipc(format!("failed to spawn IPC thread: {e}")))?;

        bound
            .recv()
            .map_err(|_| Theme68Error::Ipc("listener exited during startup".into()))??;
        Ok(Self {
            pipe_name,
            shutdown,
            accept_thread: Some(accept_thread),
        })
    }

    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    /// Signals the IPC server to stop accepting connections and waits for the listener thread.
    pub fn stop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        if let Some(handle) = self.accept_thread.take() {
            // Accept can enter ConnectNamedPipe between a stop check and our wake.
            while !handle.is_finished() {
                let _ = wake_pipe_listener(&self.pipe_name);
                thread::sleep(std::time::Duration::from_millis(2));
            }
            let _ = handle.join();
        }
    }
}

impl Drop for NamedPipeServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_server_loop(
    pipe_name: &str,
    shutdown: Arc<AtomicBool>,
    handler: RequestHandler,
    ready: mpsc::SyncSender<Result<()>>,
) {
    let security = match PipeSecurityDescriptor::for_current_user() {
        Ok(sd) => sd,
        Err(err) => {
            let _ = ready.send(Err(err));
            return;
        }
    };
    let pipe_wide = to_wide_null(pipe_name);

    let active_workers = Arc::new(AtomicUsize::new(0));
    let mut ready = Some(ready);
    while !shutdown.load(Ordering::SeqCst) {
        let sa = security.as_security_attributes();
        let pipe = unsafe {
            CreateNamedPipeW(
                PCWSTR(pipe_wide.as_ptr()),
                if ready.is_some() {
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE
                } else {
                    PIPE_ACCESS_DUPLEX
                },
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                16,
                PIPE_BUFFER_BYTES,
                PIPE_BUFFER_BYTES,
                1500,
                Some(&sa),
            )
        };

        if pipe == INVALID_HANDLE_VALUE {
            if let Some(sender) = ready.take() {
                let _ = sender.send(Err(Theme68Error::Ipc(format!(
                    "could not bind pipe: {}",
                    std::io::Error::last_os_error()
                ))));
                return;
            }
            error!("CreateNamedPipeW failed: {:?}", unsafe { GetLastError() });
            thread::sleep(std::time::Duration::from_millis(100));
            continue;
        }

        if let Some(sender) = ready.take() {
            let _ = sender.send(Ok(()));
        }
        let connected = unsafe {
            match ConnectNamedPipe(pipe, None) {
                Ok(()) => true,
                Err(_) => GetLastError() == ERROR_PIPE_CONNECTED,
            }
        };

        if shutdown.load(Ordering::SeqCst) {
            unsafe {
                let _ = DisconnectNamedPipe(pipe);
                let _ = CloseHandle(pipe);
            }
            break;
        }

        if !connected {
            unsafe {
                let _ = CloseHandle(pipe);
            }
            continue;
        }

        let handler_ref = Arc::clone(&handler);
        let workers_ref = Arc::clone(&active_workers);
        // Moving an owned handle into the closure also closes it if spawn fails.
        let owned = unsafe { OwnedHandle::from_raw_handle(pipe.0) };
        if active_workers.load(Ordering::Acquire) >= MAX_CONCURRENT_IPC_WORKERS {
            warn!("IPC worker limit reached ({MAX_CONCURRENT_IPC_WORKERS}); rejecting connection");
            unsafe {
                let _ = DisconnectNamedPipe(HANDLE(owned.as_raw_handle()));
            }
            continue;
        }
        active_workers.fetch_add(1, Ordering::AcqRel);
        if let Err(err) = thread::Builder::new()
            .name("theme68-ipc-conn".to_string())
            .spawn(move || {
                struct WorkerDropGuard(Arc<AtomicUsize>);
                impl Drop for WorkerDropGuard {
                    fn drop(&mut self) {
                        self.0.fetch_sub(1, Ordering::AcqRel);
                    }
                }
                let _guard = WorkerDropGuard(workers_ref);
                handle_client_connection(owned, &handler_ref);
            })
        {
            active_workers.fetch_sub(1, Ordering::AcqRel);
            error!("could not start IPC worker: {err}");
        }
    }
}

fn handle_client_connection(owned: OwnedHandle, handler: &RequestHandler) {
    let pipe = HANDLE(owned.as_raw_handle());
    let mut stream = std::fs::File::from(owned);
    let response = match read_framed_bytes(&mut stream) {
        Ok(body) => match decode_frame::<IpcRequest>(&body) {
            Ok(req) => match req.validate() {
                Ok(()) => handler(req),
                Err(err) => {
                    warn!("Rejected invalid IPC request: {err}");
                    IpcResponse::err(req.request_id, err.to_string())
                }
            },
            Err(err) => {
                warn!("Malformed IPC payload: {err}");
                IpcResponse::err(0, err.to_string())
            }
        },
        Err(err) => {
            debug!("IPC connection closed before frame complete: {err}");
            unsafe {
                let _ = DisconnectNamedPipe(pipe);
            }
            return;
        }
    };

    if let Ok(encoded) = encode_frame(&response) {
        let _ = stream.write_all(&encoded);
    }

    unsafe {
        let _ = FlushFileBuffers(pipe);
        let _ = DisconnectNamedPipe(pipe);
    }
}

fn wake_pipe_listener(pipe_name: &str) -> Result<()> {
    let wide = to_wide_null(pipe_name);
    unsafe {
        if let Ok(handle) = CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ) {
            let _ = CloseHandle(handle);
        }
    }
    Ok(())
}

/// Client for sending synchronous bounded requests over Windows Named Pipes.
#[derive(Debug, Clone)]
pub struct NamedPipeClient {
    pipe_name: String,
    connect_timeout_ms: u32,
}

impl NamedPipeClient {
    pub fn new(pipe_name: String) -> Self {
        Self {
            pipe_name,
            connect_timeout_ms: 1500,
        }
    }

    pub fn default_for_current_user() -> Result<Self> {
        Ok(Self::new(default_pipe_name()?))
    }

    pub fn send(&self, request: &IpcRequest) -> Result<IpcResponse> {
        request.validate()?;
        let frame = encode_frame(request)?;
        let pipe_wide = to_wide_null(&self.pipe_name);

        let handle = unsafe {
            let mut attempt = 0;
            loop {
                match CreateFileW(
                    PCWSTR(pipe_wide.as_ptr()),
                    FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0,
                    FILE_SHARE_NONE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                ) {
                    Ok(h) => break h,
                    Err(err) => {
                        if GetLastError() == ERROR_PIPE_BUSY && attempt < 3 {
                            attempt += 1;
                            let _ =
                                WaitNamedPipeW(PCWSTR(pipe_wide.as_ptr()), self.connect_timeout_ms);
                            continue;
                        }
                        return Err(Theme68Error::Ipc(format!(
                            "could not connect to theme68-core pipe '{}': {err}",
                            self.pipe_name
                        )));
                    }
                }
            }
        };

        let mut stream = PipeHandleStream(handle);
        stream
            .write_all(&frame)
            .map_err(|e| Theme68Error::Ipc(format!("failed writing IPC request: {e}")))?;
        stream
            .flush()
            .map_err(|e| Theme68Error::Ipc(format!("failed flushing IPC request: {e}")))?;

        let resp_body = read_framed_bytes(&mut stream)?;
        decode_frame::<IpcResponse>(&resp_body)
    }
}

struct PipeHandleStream(HANDLE);

impl Drop for PipeHandleStream {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

impl Read for PipeHandleStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut bytes_read = 0u32;
        let to_read = buf.len().min(u32::MAX as usize) as u32;
        unsafe {
            match ReadFile(
                self.0,
                Some(&mut buf[..to_read as usize]),
                Some(&mut bytes_read),
                None,
            ) {
                Ok(()) => Ok(bytes_read as usize),
                Err(err) => {
                    if GetLastError() == ERROR_BROKEN_PIPE {
                        Ok(0)
                    } else {
                        Err(std::io::Error::other(format!("ReadFile failed: {err}")))
                    }
                }
            }
        }
    }
}

impl Write for PipeHandleStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut written = 0u32;
        let to_write = buf.len().min(u32::MAX as usize) as u32;
        unsafe {
            WriteFile(
                self.0,
                Some(&buf[..to_write as usize]),
                Some(&mut written),
                None,
            )
            .map_err(|e| std::io::Error::other(format!("WriteFile failed: {e}")))?;
        }
        Ok(written as usize)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn read_framed_bytes(reader: &mut impl Read) -> Result<Vec<u8>> {
    let mut header = [0u8; 4];
    reader
        .read_exact(&mut header)
        .map_err(|e| Theme68Error::Ipc(format!("failed reading IPC frame header: {e}")))?;
    let len = u32::from_le_bytes(header) as usize;
    if len == 0 || len > MAX_IPC_MESSAGE_BYTES {
        return Err(Theme68Error::Ipc(format!(
            "rejected IPC frame size {len} (limit {MAX_IPC_MESSAGE_BYTES})"
        )));
    }
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .map_err(|e| Theme68Error::Ipc(format!("failed reading IPC frame body: {e}")))?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{IpcCommand, IpcPayload};

    #[test]
    fn roundtrips_over_secured_named_pipe() {
        let pipe = format!(r"\\.\pipe\theme68-test-{}", std::process::id());
        let handler: RequestHandler = Arc::new(|req| match req.command {
            IpcCommand::Ping => IpcResponse::success(
                req.request_id,
                IpcPayload::Pong {
                    core_pid: std::process::id(),
                    core_version: "0.1.0".to_string(),
                },
            ),
            _ => IpcResponse::err(req.request_id, "unsupported"),
        });

        let mut server = NamedPipeServer::start(pipe.clone(), handler).unwrap();
        assert!(NamedPipeServer::start(
            pipe.clone(),
            Arc::new(|req| IpcResponse::err(req.request_id, "unexpected listener"))
        )
        .is_err());

        let client = NamedPipeClient::new(pipe);
        let resp = client.send(&IpcRequest::new(42, IpcCommand::Ping)).unwrap();
        assert!(resp.ok);
        assert_eq!(resp.request_id, 42);
        match resp.payload.unwrap() {
            IpcPayload::Pong { core_pid, .. } => assert_eq!(core_pid, std::process::id()),
            other => panic!("unexpected payload: {other:?}"),
        }

        server.stop();
    }
}
