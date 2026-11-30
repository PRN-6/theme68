use crate::icon::OwnedTrayIcon;
use crate::menu::{show_tray_context_menu, TrayAction, TrayMenuState};
use theme68_common::{Result, Theme68Error};
use windows::Win32::Foundation::{GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
};

/// Custom window message ID used for Shell_NotifyIconW callbacks.
pub const WM_TRAY_CALLBACK: u32 = WM_APP + 101;
const TRAY_ICON_ID: u32 = 1;
const NIN_SELECT: u32 = 0x0400;
const NIN_KEYSELECT: u32 = 0x0401;

/// Manages the native Win32 system tray icon lifecycle, tooltip status,
/// Explorer restart recovery, and click/menu interactions.
pub struct TrayController {
    hwnd: HWND,
    icon: OwnedTrayIcon,
    installed: bool,
    tooltip: String,
}

impl TrayController {
    pub fn new(hwnd: HWND, initial_tooltip: &str) -> Result<Self> {
        let icon = OwnedTrayIcon::load_embedded()?;
        Ok(Self {
            hwnd,
            icon,
            installed: false,
            tooltip: initial_tooltip.to_string(),
        })
    }

    pub fn is_installed(&self) -> bool {
        self.installed
    }

    /// Registers (or re-registers after Explorer restart) the tray icon with the Windows shell.
    pub fn install(&mut self) -> Result<()> {
        let mut data = self.build_notify_data(&self.tooltip, NIF_MESSAGE | NIF_ICON | NIF_TIP);
        unsafe {
            if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                let err = GetLastError();
                return Err(Theme68Error::Windows(format!(
                    "Shell_NotifyIconW(NIM_ADD) failed (GetLastError={:?})",
                    err
                )));
            }
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
        self.installed = true;
        Ok(())
    }

    /// Re-installs the tray icon when Explorer restarts and broadcasts `TaskbarCreated`.
    pub fn handle_taskbar_created(&mut self) -> Result<()> {
        self.installed = false;
        self.install()
    }

    /// Updates the tray icon tooltip text dynamically.
    pub fn set_tooltip(&mut self, tooltip: &str) {
        if self.tooltip == tooltip {
            return;
        }
        self.tooltip.clear();
        self.tooltip.push_str(tooltip);
        if !self.installed {
            return;
        }
        let data = self.build_notify_data(tooltip, NIF_TIP | NIF_SHOWTIP);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    /// Handles `WM_TRAY_CALLBACK` messages from the Windows taskbar.
    pub fn handle_tray_message(
        hwnd: HWND,
        _wparam: WPARAM,
        lparam: LPARAM,
        state: &TrayMenuState,
    ) -> Option<TrayAction> {
        // Under NOTIFYICON_VERSION_4, LOWORD(lParam) carries the mouse/keyboard event.
        let event = (lparam.0 as u32) & 0xFFFF;
        match event {
            WM_LBUTTONDBLCLK | WM_LBUTTONUP | NIN_SELECT | NIN_KEYSELECT => {
                Some(TrayAction::OpenDashboard)
            }
            WM_CONTEXTMENU => show_tray_context_menu(hwnd, state),
            _ => None,
        }
    }

    /// Explicitly removes the tray icon before window destruction.
    pub fn remove(&mut self) {
        if self.installed {
            let data = self.build_notify_data("", NIF_MESSAGE);
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            }
            self.installed = false;
        }
    }

    fn build_notify_data(
        &self,
        tooltip: &str,
        u_flags: windows::Win32::UI::Shell::NOTIFY_ICON_DATA_FLAGS,
    ) -> NOTIFYICONDATAW {
        let mut tip = [0u16; 128];
        for (dst, src) in tip.iter_mut().take(127).zip(tooltip.encode_utf16()) {
            *dst = src;
        }

        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            uFlags: u_flags,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: self.icon.hicon(),
            szTip: tip,
            ..Default::default()
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        self.remove();
    }
}
