//! Everything that talks to Windows about windows — ours and other apps'.
//!
//! - `overlay`: the HUD's own window (styles, docking, staying on top);
//! - `target` / `size` / `topmost`: the window the user is working in.
//!
//! Every function here takes an `HWND`; turning a Slint window into one is the
//! job of `crate::view::window_handle`, so this module never depends on Slint.

mod overlay;
mod size;
mod target;
mod topmost;

pub use overlay::{dock_right, ensure_docked, initialize_overlay, keep_on_top};

use size::WindowSize;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

/// Toggles always-on-top on the focused window and reports the new state
/// (`true` = now topmost). The focus is restored afterwards, so clicking a HUD
/// row never leaves the desktop in a different state.
pub fn toggle_topmost_of_focused_window(hud_window: HWND) -> Result<bool, String> {
    apply_to_focused_window(hud_window, |focused_window| {
        // The guard only protects the "pin" direction: a window that fills the
        // screen has nothing left to be raised above. Un-pinning is always
        // allowed — otherwise a window pinned while normal could never be
        // released after it became maximised or fullscreen.
        if !topmost::is_topmost(focused_window) {
            let window_size = WindowSize::from_window(focused_window);
            if window_size.fills_screen() {
                return Err(format!(
                    "focused window is {window_size:?} and fills the screen"
                ));
            }
        }
        topmost::toggle_topmost(focused_window)
    })
}

/// The window that has the focus right now.
///
/// Showing the HUD activates it once (its no-activate style is applied a moment
/// later), so call this *before* creating the UI to remember what must get the
/// focus back.
pub fn get_foreground_window() -> HWND {
    unsafe { GetForegroundWindow() }
}

/// Gives the focus back to `window` (no-op when it already has it).
pub fn restore_foreground(window: HWND) {
    if window.is_invalid() {
        return;
    }
    unsafe {
        if GetForegroundWindow() != window {
            let _ = SetForegroundWindow(window);
        }
    }
}

/// Runs `operation` on the window that currently has the focus, then puts the
/// HUD back on top and restores the focus to that window.
fn apply_to_focused_window<T>(
    hud_window: HWND,
    operation: impl FnOnce(HWND) -> Result<T, String>,
) -> Result<T, String> {
    let focused_window = target::focused_window(hud_window).ok_or("no focused window")?;
    let operation_result = operation(focused_window)?;

    // The operation may have raised another window above the HUD; the 250 ms
    // watchdog would fix that too, but it should never disappear from sight.
    let _ = overlay::keep_on_top(hud_window);
    restore_foreground(focused_window);

    Ok(operation_result)
}
