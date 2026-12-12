use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{ITaskbarList, TaskbarList};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetSystemMetrics, GetWindowLongW, GetWindowRect,
    HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetWindowDisplayAffinity, SetWindowLongW, SetWindowPos, WDA_EXCLUDEFROMCAPTURE,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_THICKFRAME,
    WindowFromPoint,
};

/// Turns the window into a desktop overlay: no taskbar button, no Alt-Tab
/// entry, never activated by clicks, always top-most, fixed size, and (release
/// builds only) hidden from screen capture.
///
/// Transparency is not handled here: `ui/main.slint` sets the window's
/// `background: transparent`, which the winit backend turns into a transparent
/// (blur-behind) window.
pub fn initialize_overlay(hud_window: HWND) -> Result<(), String> {
    unsafe {
        // Extended styles: tool window (keeps it out of Alt-Tab and the
        // taskbar) and no activation (clicks must not pull focus away from the
        // game/app). The windowing backend sets WS_EX_APPWINDOW to force a
        // taskbar button, so drop that flag — otherwise the tool-window style
        // is overridden.
        let ex_style = GetWindowLongW(hud_window, GWL_EXSTYLE);
        SetWindowLongW(
            hud_window,
            GWL_EXSTYLE,
            (ex_style & !(WS_EX_APPWINDOW.0 as i32))
                | WS_EX_TOOLWINDOW.0 as i32
                | WS_EX_NOACTIVATE.0 as i32,
        );

        // Plain styles: no resize frame, no maximize box.
        let style = GetWindowLongW(hud_window, GWL_STYLE);
        SetWindowLongW(
            hud_window,
            GWL_STYLE,
            style & !(WS_THICKFRAME.0 as i32 | WS_MAXIMIZEBOX.0 as i32),
        );

        // Flush the style changes, keep it top-most, don't activate it.
        SetWindowPos(
            hud_window,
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
        if let Err(e) = remove_taskbar_button(hud_window) {
            log::warn!("taskbar entry removal failed: {e}");
        }

        // Keep the overlay out of screenshots and screen recordings. Only in
        // release builds: a debug build stays capturable so the UI can be
        // inspected while iterating on it.
        if !cfg!(debug_assertions)
            && let Err(e) = SetWindowDisplayAffinity(hud_window, WDA_EXCLUDEFROMCAPTURE)
        {
            log::warn!("content protection unavailable: {e}");
        }
    }

    log::info!("Overlay initialized (skip-taskbar, content-protected, fixed size).");
    Ok(())
}

/// Removes the window's taskbar button via `ITaskbarList::DeleteTab`.
fn remove_taskbar_button(window: HWND) -> windows::core::Result<()> {
    unsafe {
        // The windowing backend usually initialises COM already; S_FALSE and
        // RPC_E_CHANGED_MODE are both harmless for a TaskbarList instance.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let taskbar: ITaskbarList = CoCreateInstance(&TaskbarList, None, CLSCTX_ALL)?;
        taskbar.HrInit()?;
        taskbar.DeleteTab(window)
    }
}

/// Docks the window to the right edge of the primary screen, vertically centred.
/// Coordinates are physical pixels, like `SetWindowPos` expects.
pub fn dock_right(hud_window: HWND, margin: i32) -> Result<(), String> {
    if place_right(hud_window, margin)? {
        log::info!("Overlay docked to the right edge of the screen.");
    }
    Ok(())
}

/// Idempotent variant for the periodic watchdog: the window is moved back into
/// place after a size change.
pub fn ensure_docked(hud_window: HWND, margin: i32) -> Result<(), String> {
    if place_right(hud_window, margin)? {
        log::debug!("Overlay re-docked after a size change.");
    }
    Ok(())
}

/// Puts the HUD back at the top of the topmost band when something covers it.
///
/// Another window can be raised above the HUD at any time (a game going
/// fullscreen, a window that was just pinned), which would make the HUD
/// unusable. Probing first matters: SetWindowPos costs ~250 us because it
/// re-orders the window, while the probe is ~3 us.
pub fn keep_on_top(hud_window: HWND) -> Result<(), String> {
    if is_covered(hud_window)? {
        super::topmost::make_topmost(hud_window)?;
    }
    Ok(())
}

/// Whether any window sits above the HUD at its own centre.
fn is_covered(hud_window: HWND) -> Result<bool, String> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hud_window, &mut rect) }
        .map_err(|e| format!("GetWindowRect failed: {e}"))?;

    let centre = POINT {
        x: rect.left + (rect.right - rect.left) / 2,
        y: rect.top + (rect.bottom - rect.top) / 2,
    };
    let hit = unsafe { GetAncestor(WindowFromPoint(centre), GA_ROOT) };
    Ok(hit != hud_window)
}

/// Moves the window to its docked position. Returns whether it actually moved
/// (false when it is already in place).
fn place_right(hud_window: HWND, margin: i32) -> Result<bool, String> {
    unsafe {
        let mut window_rect = RECT::default();
        GetWindowRect(hud_window, &mut window_rect)
            .map_err(|e| format!("GetWindowRect failed: {e}"))?;
        let window_width = window_rect.right - window_rect.left;
        let window_height = window_rect.bottom - window_rect.top;

        let screen_width = GetSystemMetrics(SM_CXSCREEN);
        let screen_height = GetSystemMetrics(SM_CYSCREEN);

        let target_x = screen_width - window_width - margin;
        let target_y = (screen_height - window_height) / 2;

        // Already in place (e.g. a periodic re-dock check): nothing to do.
        if window_rect.left == target_x && window_rect.top == target_y {
            return Ok(false);
        }

        SetWindowPos(
            hud_window,
            Some(HWND_TOPMOST),
            target_x,
            target_y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .map_err(|e| format!("SetWindowPos failed: {e}"))?;
    }

    Ok(true)
}
