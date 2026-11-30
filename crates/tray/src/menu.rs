use theme68_common::{PerformanceProfile, ThemeSummary};
use theme68_windows_integration::to_wide_null;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, PostMessageW, SetForegroundWindow,
    SetMenuDefaultItem, TrackPopupMenuEx, HMENU, MF_CHECKED, MF_DISABLED, MF_GRAYED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    WM_NULL,
};

const CMD_OPEN_DASHBOARD: u32 = 1001;
const CMD_PAUSE_ANIMATIONS: u32 = 1002;
const CMD_RESUME_ANIMATIONS: u32 = 1003;
const CMD_ECO: u32 = 1004;
const CMD_BALANCED: u32 = 1010;
const CMD_ULTRA: u32 = 1011;
const CMD_ENABLE_GAMING_MODE: u32 = 1005;
const CMD_RESTORE_DEFAULTS: u32 = 1006;
const CMD_START_WITH_WINDOWS: u32 = 1007;
const CMD_SETTINGS: u32 = 1008;
const CMD_EXIT: u32 = 1009;
const CMD_THEME_BASE: u32 = 2000;

/// Actions triggered by the native system tray icon or context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    OpenDashboard,
    SwitchTheme(String),
    PauseAnimations,
    ResumeAnimations,
    SetProfile(PerformanceProfile),
    ToggleGamingMode,
    RestoreDefaultWindowsAppearance,
    ToggleStartWithWindows,
    OpenSettings,
    ExitApp,
}

/// Live state rendered into the native Win32 tray menu and tooltip.
#[derive(Debug, Clone)]
pub struct TrayMenuState {
    pub active_theme_id: Option<String>,
    pub active_theme_name: Option<String>,
    pub profile: PerformanceProfile,
    pub animations_paused: bool,
    pub startup_enabled: bool,
    pub themes: Vec<ThemeSummary>,
}

/// Displays the native Win32 context menu at the cursor position and returns the chosen action.
pub fn show_tray_context_menu(hwnd: HWND, state: &TrayMenuState) -> Option<TrayAction> {
    unsafe {
        let Ok(root) = CreatePopupMenu() else {
            return None;
        };
        let Ok(theme_submenu) = CreatePopupMenu() else {
            let _ = DestroyMenu(root);
            return None;
        };

        // Status indicator header (disabled info row).
        let theme_label = state
            .active_theme_name
            .as_deref()
            .unwrap_or("Default Windows");
        let anim_label = if state.animations_paused {
            "Paused"
        } else {
            "Active"
        };
        let status_text = format!(
            "theme68 • {} • {} ({})",
            theme_label,
            state.profile.display_name(),
            anim_label
        );
        append_string(root, 0, &status_text, MF_STRING | MF_DISABLED | MF_GRAYED);
        append_sep(root);

        append_string(
            root,
            CMD_OPEN_DASHBOARD as usize,
            "Open Dashboard",
            MF_STRING,
        );
        let _ = SetMenuDefaultItem(root, CMD_OPEN_DASHBOARD, 0);

        // Quick Theme Switcher submenu.
        if state.themes.is_empty() {
            append_string(
                theme_submenu,
                0,
                "No theme packs installed",
                MF_STRING | MF_DISABLED | MF_GRAYED,
            );
        } else {
            for (idx, theme) in state.themes.iter().take(64).enumerate() {
                let is_active = state.active_theme_id.as_deref() == Some(theme.id.as_str());
                let flags = if is_active {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                };
                append_string(
                    theme_submenu,
                    (CMD_THEME_BASE as usize) + idx,
                    &theme.name,
                    flags,
                );
            }
        }
        let submenu_title = to_wide_null("Quick Theme Switcher");
        if AppendMenuW(
            root,
            MF_POPUP,
            theme_submenu.0 as usize,
            PCWSTR(submenu_title.as_ptr()),
        )
        .is_err()
        {
            let _ = DestroyMenu(theme_submenu);
        }

        append_sep(root);

        let pause_flags = if state.animations_paused {
            MF_STRING | MF_CHECKED | MF_GRAYED
        } else {
            MF_STRING
        };
        append_string(
            root,
            CMD_PAUSE_ANIMATIONS as usize,
            "Pause Animations",
            pause_flags,
        );

        let resume_flags = if state.animations_paused {
            MF_STRING
        } else {
            MF_STRING | MF_GRAYED
        };
        append_string(
            root,
            CMD_RESUME_ANIMATIONS as usize,
            "Resume Animations",
            resume_flags,
        );

        append_sep(root);

        for (cmd, profile, label) in [
            (CMD_ECO, PerformanceProfile::Eco, "Enable Eco Mode"),
            (
                CMD_BALANCED,
                PerformanceProfile::Balanced,
                "Enable Balanced Mode",
            ),
            (CMD_ULTRA, PerformanceProfile::Ultra, "Enable Ultra Mode"),
        ] {
            let flags = if state.profile == profile {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            append_string(root, cmd as usize, label, flags);
        }
        let gaming_flags = if state.profile == PerformanceProfile::Gaming {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        append_string(
            root,
            CMD_ENABLE_GAMING_MODE as usize,
            "Enable Gaming Mode",
            gaming_flags,
        );

        append_sep(root);

        append_string(
            root,
            CMD_RESTORE_DEFAULTS as usize,
            "Restore Windows Appearance",
            MF_STRING,
        );

        let startup_flags = if state.startup_enabled {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        append_string(
            root,
            CMD_START_WITH_WINDOWS as usize,
            "Start with Windows",
            startup_flags,
        );

        append_string(root, CMD_SETTINGS as usize, "Settings", MF_STRING);
        append_sep(root);
        append_string(root, CMD_EXIT as usize, "Exit theme68", MF_STRING);

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);

        let selected = TrackPopupMenuEx(
            root,
            (TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        );
        // Standard Win32 notification workaround so the menu dismisses cleanly on outside click.
        let _ = PostMessageW(Some(hwnd), WM_NULL, Default::default(), Default::default());

        let _ = DestroyMenu(root);

        let cmd = selected.0 as u32;
        if cmd == 0 {
            return None;
        }
        match cmd {
            CMD_OPEN_DASHBOARD => Some(TrayAction::OpenDashboard),
            CMD_PAUSE_ANIMATIONS => Some(TrayAction::PauseAnimations),
            CMD_RESUME_ANIMATIONS => Some(TrayAction::ResumeAnimations),
            CMD_ECO => Some(TrayAction::SetProfile(PerformanceProfile::Eco)),
            CMD_BALANCED => Some(TrayAction::SetProfile(PerformanceProfile::Balanced)),
            CMD_ULTRA => Some(TrayAction::SetProfile(PerformanceProfile::Ultra)),
            CMD_ENABLE_GAMING_MODE => Some(TrayAction::ToggleGamingMode),
            CMD_RESTORE_DEFAULTS => Some(TrayAction::RestoreDefaultWindowsAppearance),
            CMD_START_WITH_WINDOWS => Some(TrayAction::ToggleStartWithWindows),
            CMD_SETTINGS => Some(TrayAction::OpenSettings),
            CMD_EXIT => Some(TrayAction::ExitApp),
            n if n >= CMD_THEME_BASE => {
                let idx = (n - CMD_THEME_BASE) as usize;
                state
                    .themes
                    .get(idx)
                    .map(|t| TrayAction::SwitchTheme(t.id.clone()))
            }
            _ => None,
        }
    }
}

unsafe fn append_string(
    menu: HMENU,
    id: usize,
    text: &str,
    flags: windows::Win32::UI::WindowsAndMessaging::MENU_ITEM_FLAGS,
) {
    let wide = to_wide_null(text);
    let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
}

unsafe fn append_sep(menu: HMENU) {
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
}
