pub mod protocol;

#[cfg(windows)]
pub mod pipe_windows;

#[cfg(windows)]
pub use pipe_windows::{default_pipe_name, NamedPipeClient, NamedPipeServer};
pub use protocol::*;
