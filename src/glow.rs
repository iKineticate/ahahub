//! Per-row glow masks.
//!
//! Each button's halo is a smooth rounded-rectangle alpha mask, generated once
//! per row width. The UI colorizes it with the flowing gradient (`Image`'s
//! `colorize` treats the image as an alpha mask), so the glow costs one
//! textured quad per row: no blur passes, no banding, no solid body.

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Glow margin around the button (logical px). Must match `glow-margin` in
/// `ui/button.slint`, because the UI stretches the mask to `button + 2 * margin`.
pub const GLOW_MARGIN: f32 = 32.0;

/// Button height (logical px). Must match `button-height` in `ui/main.slint`.
pub const BUTTON_HEIGHT: f32 = 40.0;

/// Corner radius of the glow's core. Larger = rounder, less "rectangle".
const RADIUS: f32 = 14.0;
/// Distance over which the core brightens from the edge toward the centre.
const INNER_RAMP: f32 = 24.0;
/// Alpha at the button's outline. Below 1 so the interior never reads as a
/// flat, solid body; the mask is 0 at `GLOW_MARGIN` outside it.
const EDGE_ALPHA: f32 = 0.38;
/// Alpha added at the centre (peak = `EDGE_ALPHA + CORE_BOOST`).
const CORE_BOOST: f32 = 0.44;
/// Exponent of the outer tail. Lower = longer and softer.
const OUTER_FALLOFF: f32 = 1.3;

/// Builds the glow mask for a row that is `button_w` logical px wide.
pub fn make_glow_mask(button_w: f32) -> Image {
    let button_w = button_w.max(8.0);
    let w = (button_w + 2.0 * GLOW_MARGIN).ceil() as u32;
    let h = (BUTTON_HEIGHT + 2.0 * GLOW_MARGIN).ceil() as u32;
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);

    let cx = w as f32 / 2.0;
    let cy = h as f32 / 2.0;
    let hx = button_w / 2.0;
    let hy = BUTTON_HEIGHT / 2.0;

    let pixels = buf.make_mut_slice();
    for y in 0..h {
        for x in 0..w {
            let px = x as f32 + 0.5 - cx;
            let py = y as f32 + 0.5 - cy;
            let d = rounded_rect_distance(px, py, hx, hy);

            let alpha = if d <= 0.0 {
                EDGE_ALPHA + CORE_BOOST * (-d / INNER_RAMP).min(1.0)
            } else {
                let t = (d / GLOW_MARGIN).min(1.0);
                EDGE_ALPHA * (1.0 - t).max(0.0).powf(OUTER_FALLOFF)
            };
            let a8 = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
            pixels[(y * w + x) as usize] = Rgba8Pixel {
                r: 255,
                g: 255,
                b: 255,
                a: a8,
            };
        }
    }

    Image::from_rgba8(buf)
}

/// Signed distance from a point to the rounded rectangle `±(hx, hy)` with
/// corner radius `RADIUS` (negative inside).
fn rounded_rect_distance(px: f32, py: f32, hx: f32, hy: f32) -> f32 {
    let qx = px.abs() - (hx - RADIUS).max(0.0);
    let qy = py.abs() - (hy - RADIUS).max(0.0);
    let outside = (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt();
    outside + qx.max(qy).min(0.0) - RADIUS
}
