//! The Slint side of the app: the button model the UI renders, the glow assets
//! it draws, and the one place where a Slint window becomes a Win32 handle.
//!
//! Nothing here touches window management — `crate::window` owns that, and it
//! only ever sees `HWND`s.

mod buttons;
mod glow;

pub use buttons::{Action, ButtonDef, ButtonId, sorted_buttons};
pub use glow::make_glow_mask;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{Color, ComponentHandle};
use windows::Win32::Foundation::HWND;

use crate::{ButtonData, MainWindow};

/// The Win32 handle behind the Slint window.
///
/// This is the bridge between the two worlds: the UI layer owns the Slint
/// window, the window layer only knows `HWND`.
pub fn window_handle(ui: &MainWindow) -> Result<HWND, String> {
    let persistent_handle = ui.window().window_handle();

    let borrowed_handle = persistent_handle
        .window_handle()
        .map_err(|e| format!("Get window handle failed: {e}"))?;

    match borrowed_handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut _)),
        _ => Err("Unsupported window handle".into()),
    }
}

/// Turns a button definition into the struct the Slint UI renders.
pub fn to_row(button: &ButtonDef) -> ButtonData {
    ButtonData {
        code: button.id.code().into(),
        label: button.label.into(),
        badge_text: button
            .badge
            .as_ref()
            .map(|badge| badge.text)
            .unwrap_or("")
            .into(),
        badge_color: button
            .badge
            .as_ref()
            .map(|badge| Color::from_rgb_u8(badge.color.0, badge.color.1, badge.color.2))
            .unwrap_or(Color::from_rgb_u8(0xff, 0x8a, 0x3d)),
    }
}
