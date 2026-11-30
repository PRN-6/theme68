pub mod error;
pub mod fs;
pub mod paths;
pub mod types;

pub use error::{Result, Theme68Error};
pub use fs::write_atomic;
pub use paths::AppPaths;
pub use types::*;

/// Application name used in filesystem paths, registry keys, and UI.
pub const APP_NAME: &str = "theme68";
/// Application tagline.
pub const APP_TAGLINE: &str = "Your Windows. Your Style. Zero Bloat.";
/// Core engine executable filename.
pub const CORE_EXE_NAME: &str = "theme68-core.exe";
/// Dashboard executable filename.
pub const UI_EXE_NAME: &str = "theme68-ui.exe";
/// Theme pack file extension (without leading dot).
pub const THEME_EXTENSION: &str = "theme68";
/// Manifest filename inside a `.theme68` pack.
pub const MANIFEST_FILENAME: &str = "theme.json";
/// Current supported theme manifest schema version.
pub const CURRENT_THEME_SCHEMA_VERSION: u32 = 1;
/// Current application version.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// IPC protocol version.
pub const IPC_PROTOCOL_VERSION: u32 = 1;
/// Maximum allowed IPC message size in bytes (1 MiB).
pub const MAX_IPC_MESSAGE_BYTES: usize = 1024 * 1024;
