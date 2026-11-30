#[cfg(windows)]
pub mod appearance;
#[cfg(windows)]
pub mod environment;
#[cfg(windows)]
pub mod metrics;
#[cfg(windows)]
pub mod process;
#[cfg(windows)]
pub mod registry;
#[cfg(windows)]
pub mod single_instance;
#[cfg(windows)]
pub mod startup;
#[cfg(windows)]
pub mod wallpaper;

#[cfg(windows)]
pub use appearance::*;
#[cfg(windows)]
pub use environment::*;
#[cfg(windows)]
pub use metrics::SystemMetricsCollector;
#[cfg(windows)]
pub use process::*;
#[cfg(windows)]
pub use registry::*;
#[cfg(windows)]
pub use single_instance::SingleInstanceGuard;
#[cfg(windows)]
pub use startup::*;
#[cfg(windows)]
pub use wallpaper::*;

/// Converts a Rust string to a NUL-terminated UTF-16 buffer for Win32 API calls.
pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
