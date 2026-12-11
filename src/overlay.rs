use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::ComponentHandle;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{ITaskbarList, TaskbarList};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetSystemMetrics, GetWindowLongW, GetWindowRect, HWND_TOPMOST,
    SM_CXSCREEN, SM_CYSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetWindowDisplayAffinity, SetWindowLongW, SetWindowPos, WDA_EXCLUDEFROMCAPTURE,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_THICKFRAME,
};

#[cfg(target_os = "windows")]
use crate::MainWindow;

fn get_hwnd(ui: &MainWindow) -> Result<HWND, String> {
    let persistent_handle = ui.window().window_handle();

    let borrowed_handle = persistent_handle
        .window_handle()
        .map_err(|e| format!("Get window handle failed: {e}"))?;

    match borrowed_handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut _)),
        _ => Err("Unsupported window handle".into()),
    }
}

/// Turns the window into a desktop overlay, mirroring winit's
/// `with_skip_taskbar` / `with_content_protected` / `with_resizable(false)`:
///
/// - no taskbar button and no Alt-Tab entry;
/// - never steals focus and stays top-most;
/// - excluded from screen captures in release builds (Windows 10 2004+;
///   debug builds stay capturable so the UI can be inspected);
/// - cannot be resized by the user.
///
/// Transparency itself is not handled here: `ui/main.slint` sets the Window's
/// `background: transparent`, which the winit backend turns into a transparent
/// (blur-behind) window.
#[cfg(target_os = "windows")]
pub fn initialize_overlay(ui: &MainWindow) -> Result<(), String> {
    let hwnd = get_hwnd(ui)?;

    unsafe {
        // Extended styles: tool window (keeps it out of Alt-Tab and the
        // taskbar) and no activation (clicks must not pull focus away from the
        // game/app). The windowing backend sets WS_EX_APPWINDOW to force a
        // taskbar button, so drop that flag — otherwise the tool-window style
        // is overridden.
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            (ex_style & !(WS_EX_APPWINDOW.0 as i32))
                | WS_EX_TOOLWINDOW.0 as i32
                | WS_EX_NOACTIVATE.0 as i32,
        );

        // Plain styles: no resize frame, no maximize box.
        let style = GetWindowLongW(hwnd, GWL_STYLE);
        SetWindowLongW(
            hwnd,
            GWL_STYLE,
            style & !(WS_THICKFRAME.0 as i32 | WS_MAXIMIZEBOX.0 as i32),
        );

        // Flush the style changes, keep it top-most, don't activate it.
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )
        .map_err(|e| format!("SetWindowPos failed: {e}"))?;

        // WS_EX_TOOLWINDOW does not remove a taskbar button that the window
        // already created when it was shown, so delete the entry explicitly.
        if let Err(e) = remove_taskbar_button(hwnd) {
            log::warn!("taskbar entry removal failed: {e}");
        }

        // Keep the overlay out of screenshots and screen recordings. Only in
        // release builds: a debug build stays capturable so the UI can be
        // inspected while iterating on it.
        if !cfg!(debug_assertions)
            && let Err(e) = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)
        {
            log::warn!("content protection unavailable: {e}");
        }
    }

    log::info!("Overlay initialized (skip-taskbar, content-protected, fixed size).");
    Ok(())
}

/// Removes the window's taskbar button via `ITaskbarList::DeleteTab` — the same
/// mechanism winit's `with_skip_taskbar` uses.
fn remove_taskbar_button(hwnd: HWND) -> windows::core::Result<()> {
    unsafe {
        // The windowing backend usually initialises COM already; S_FALSE and
        // RPC_E_CHANGED_MODE are both harmless for a TaskbarList instance.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let taskbar: ITaskbarList = CoCreateInstance(&TaskbarList, None, CLSCTX_ALL)?;
        taskbar.HrInit()?;
        taskbar.DeleteTab(hwnd)
    }
}

/// Dock the window to the right edge of the primary screen, vertically centred.
///
/// All coordinates here are physical pixels, which is what
/// `GetSystemMetrics`, `GetWindowRect` and `SetWindowPos` all use.
#[cfg(target_os = "windows")]
pub fn dock_right(ui: &MainWindow, margin: i32) -> Result<(), String> {
    if place_right(ui, margin)? {
        log::info!("Overlay docked to the right edge of the screen.");
    }
    Ok(())
}

/// Idempotent variant for the periodic watchdog: the window is moved back into
/// place after a size change, but only mentioned at debug level.
#[cfg(target_os = "windows")]
pub fn ensure_docked(ui: &MainWindow, margin: i32) -> Result<(), String> {
    if place_right(ui, margin)? {
        log::debug!("Overlay re-docked after a size change.");
    }
    Ok(())
}

/// Moves the window to its docked position. Returns whether it actually moved
/// (false when it is already in place).
#[cfg(target_os = "windows")]
fn place_right(ui: &MainWindow, margin: i32) -> Result<bool, String> {
    let hwnd = get_hwnd(ui)?;

    unsafe {
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).map_err(|e| format!("GetWindowRect failed: {e}"))?;
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);

        let x = screen_w - width - margin;
        let y = (screen_h - height) / 2;

        // Already in place (e.g. a periodic re-dock check): nothing to do.
        if rect.left == x && rect.top == y {
            return Ok(false);
        }

        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .map_err(|e| format!("SetWindowPos failed: {e}"))?;
    }

    Ok(true)
}
