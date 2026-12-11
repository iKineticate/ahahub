// Release builds are a GUI app: no console window. Debug builds keep the
// console so logs stay visible while working on the overlay.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod buttons;
mod glow;
mod overlay;
mod single_instance;
mod uiaccess;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::Result;
use slint::{Color, ComponentHandle, Image, Timer, TimerMode, VecModel};

use single_instance::SingleInstance;
use uiaccess::prepare_uiaccess_token;

slint::include_modules!();

/// Used for the single-instance mutex name and diagnostics.
pub const APP_NAME: &str = env!("CARGO_PKG_NAME");

// Distance from the right screen edge, in physical pixels.
const SCREEN_MARGIN: i32 = 16;

fn to_row(d: &buttons::ButtonDef) -> ButtonData {
    ButtonData {
        code: d.id.code().into(),
        label: d.label.into(),
        badge_text: d.badge.as_ref().map(|b| b.text).unwrap_or("").into(),
        badge_color: d
            .badge
            .as_ref()
            .map(|b| Color::from_rgb_u8(b.color.0, b.color.1, b.color.2))
            .unwrap_or(Color::from_rgb_u8(0xff, 0x8a, 0x3d)),
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // Single instance first, then the UIAccess relaunch. The relaunch spawns a
    // child that must be able to create the mutex itself, so the guard is
    // released while it is spawned and re-taken if the relaunch does not happen
    // (e.g. it failed and we keep running in this process).
    let _single_instance = {
        let mut guard = SingleInstance::new()?;
        let needs_relaunch = !uiaccess::check_for_ui_access().unwrap_or(false);
        if needs_relaunch {
            guard.release();
        }

        // Windows "super always-on-top": give the window a UIAccess token so it
        // can stay above full-screen and other topmost windows.
        let _uiaccess_token =
            prepare_uiaccess_token().inspect(|_| log::info!("successful acquisition of Uiaccess"));

        if needs_relaunch {
            SingleInstance::new()?
        } else {
            guard
        }
    };

    let ui = MainWindow::new()?;

    // Build the button model. The initial order is a rough guess; the real
    // order is computed from measured pixel widths further down.
    let defs = buttons::sorted_buttons();
    let rows: Vec<ButtonData> = defs.iter().map(to_row).collect();
    let model = Rc::new(VecModel::from(rows));
    ui.set_buttons(model.clone().into());

    // Glow masks, one per row in the same order as `buttons` (empty at first,
    // filled once the real widths are known).
    let glow_model = Rc::new(VecModel::from(Vec::<Image>::new()));
    ui.set_glow_masks(glow_model.clone().into());

    // Width-based sorting: once every row has reported its real (label + badge)
    // width, reorder the model so the widest row is at the top, and build the
    // per-row glow masks from the measured widths.
    let widths: Rc<RefCell<HashMap<String, f32>>> = Rc::new(RefCell::new(HashMap::new()));
    let applied = Rc::new(Cell::new(false));
    let defs_rc = Rc::new(defs);
    ui.on_button_measured({
        let weak = ui.as_weak();
        let model = model.clone();
        let glow_model = glow_model.clone();
        let widths = widths.clone();
        let applied = applied.clone();
        let defs = defs_rc.clone();
        move |code, width| {
            if applied.get() {
                return;
            }
            widths.borrow_mut().insert(code.to_string(), width);
            if widths.borrow().len() < defs.len() {
                return;
            }
            applied.set(true);

            let mut ordered: Vec<&buttons::ButtonDef> = defs.iter().collect();
            let w = widths.borrow();
            ordered.sort_by(|a, b| {
                let wa = w.get(a.id.code()).copied().unwrap_or(0.0);
                let wb = w.get(b.id.code()).copied().unwrap_or(0.0);
                wb.partial_cmp(&wa).unwrap_or(std::cmp::Ordering::Equal)
            });
            let new_rows: Vec<ButtonData> = ordered.iter().map(|d| to_row(d)).collect();
            let masks: Vec<Image> = ordered
                .iter()
                .map(|d| glow::make_glow_mask(w.get(d.id.code()).copied().unwrap_or(120.0)))
                .collect();
            let widest = ordered
                .first()
                .and_then(|d| w.get(d.id.code()).copied())
                .unwrap_or(200.0);
            drop(w);
            model.set_vec(new_rows);
            glow_model.set_vec(masks);
            if let Some(ui) = weak.upgrade() {
                ui.set_widest_button(widest);
            }
        }
    });

    // Drive the flowing-gradient clock. 30 fps is plenty for such a slow,
    // smooth flow and roughly halves the per-frame GPU work versus 60 fps.
    let weak = ui.as_weak();
    let start = Instant::now();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(33), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_flow_time(start.elapsed().as_secs_f32());
        }
    });

    // Wire clicks to actions (strum EnumString / FromStr).
    ui.on_button_clicked({
        let weak = ui.as_weak();
        move |code| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let Some(id) = buttons::ButtonId::from_code(&code) else {
                return;
            };
            match id.run() {
                buttons::Action::Quit => {
                    let _ = slint::quit_event_loop();
                }
                buttons::Action::NextScheme => {
                    let theme = ui.global::<Theme>();
                    let count = theme.get_scheme_count().max(1);
                    let next = (theme.get_scheme() + 1) % count;
                    theme.set_scheme(next);
                    log::info!("gradient scheme -> {next}");
                }
                buttons::Action::Continue => {}
            }
        }
    });

    // The native window only exists after the event loop has started, so defer
    // the raw-handle work (restyle + dock) to a single-shot timer.
    let weak = ui.as_weak();
    let setup = Timer::default();
    setup.start(
        TimerMode::SingleShot,
        Duration::from_millis(50),
        move || {
            if let Some(ui) = weak.upgrade() {
                if let Err(e) = overlay::initialize_overlay(&ui) {
                    log::error!("overlay initialize failed: {e}");
                }
                if let Err(e) = overlay::dock_right(&ui, SCREEN_MARGIN) {
                    log::error!("overlay dock failed: {e}");
                }
            }
        },
    );

    // Once the window has been laid out, bump `measure-tick` so every row
    // reports its measured width. That drives the width-based sort above.
    let weak = ui.as_weak();
    let measure = Timer::default();
    measure.start(
        TimerMode::SingleShot,
        Duration::from_millis(150),
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_measure_tick(1);
            }
        },
    );

    // The measured width changes the window's size a few frames after startup,
    // which moves its right edge. Re-check the docking position periodically;
    // `ensure_docked` does nothing when the window is already in place.
    let weak = ui.as_weak();
    let redock = Timer::default();
    redock.start(TimerMode::Repeated, Duration::from_millis(250), move || {
        if let Some(ui) = weak.upgrade()
            && let Err(e) = overlay::ensure_docked(&ui, SCREEN_MARGIN)
        {
            log::error!("overlay re-dock failed: {e}");
        }
    });

    // After the sort has settled, reveal the buttons with a staggered,
    // game-HUD-style entrance animation.
    let weak = ui.as_weak();
    let reveal = Timer::default();
    reveal.start(
        TimerMode::SingleShot,
        Duration::from_millis(300),
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_show_in(true);
            }
        },
    );

    ui.run()?;
    Ok(())
}
