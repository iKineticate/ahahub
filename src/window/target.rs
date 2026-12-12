//! Resolves the window a HUD action should apply to.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetClassNameW, GetForegroundWindow,
};

/// Desktop / shell windows that must never become a target.
const SHELL_CLASSES: [&str; 4] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];

/// The window that currently has the focus — the app the user is working in.
/// Returns `None` when the desktop or the HUD itself has the focus.
pub fn focused_window(hud_window: HWND) -> Option<HWND> {
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_invalid() {
        return None;
    }

    let top_level = unsafe { GetAncestor(foreground, GA_ROOT) };
    let top_level = if top_level.is_invalid() {
        foreground
    } else {
        top_level
    };

    if top_level == hud_window || is_shell_window(top_level) {
        return None;
    }
    Some(top_level)
}

fn is_shell_window(window: HWND) -> bool {
    let mut class_name = [0u16; 128];
    let length = unsafe { GetClassNameW(window, &mut class_name) };
    if length <= 0 {
        return false;
    }
    let class_name = String::from_utf16_lossy(&class_name[..length as usize]);
    SHELL_CLASSES.contains(&class_name.as_str())
}
