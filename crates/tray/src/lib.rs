#[cfg(windows)]
pub mod icon;
#[cfg(windows)]
pub mod menu;
#[cfg(windows)]
pub mod tray_controller;

#[cfg(windows)]
pub use menu::{TrayAction, TrayMenuState};
#[cfg(windows)]
pub use tray_controller::{TrayController, WM_TRAY_CALLBACK};
