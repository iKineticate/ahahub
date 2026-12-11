//! Button catalogue and action dispatch for the overlay hub.
//!
//! Each button is a **main label** (rendered with the flowing gradient) plus an
//! optional **badge** (a secondary text with a fixed color), shown on the right.
//!
//! `strum` (EnumIter + FromRepr) manages the enum: adding a variant to
//! [`ButtonId`] automatically includes it in iteration and in code<->variant
//! mapping — there is no `ALL` array to keep in sync.
//!
//! To add a new button:
//!   1. Add a variant to [`ButtonId`] (next unused discriminant).
//!   2. Give it a main label in [`ButtonId::label`].
//!   3. Optionally give it a badge (text + fixed color) in [`ButtonId::badge`].
//!   4. Give it an action in [`ButtonId::run`].
//!
//! The final on-screen order is sorted by the **measured** pixel width of each
//! row (main + badge), reported back from the UI. See `src/main.rs`.

use strum::{EnumIter, EnumString, IntoEnumIterator, IntoStaticStr};

/// Fixed badge colors.
const BLUE: (u8, u8, u8) = (0x4d, 0x9d, 0xff);
const RED: (u8, u8, u8) = (0xff, 0x5c, 0x5c);
const ORANGE: (u8, u8, u8) = (0xff, 0x8a, 0x3d);

/// Stable id for every button. The id that travels to the UI is the **variant
/// name as a string** (`id.code()` via strum `IntoStaticStr`, parsed back with
/// strum `EnumString`/`FromStr`), so no `#[repr]` or manual code table is
/// needed — adding a variant is enough.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, EnumString, IntoStaticStr)]
pub enum ButtonId {
    WindowsTop,
    WindowsTransparent,
    WindowsOverlay,
    WindowMinimize,
    WindowMaximize,
    Terminal,
    Alacritty,
    Gradient,
    Hide,
    Settings,
    Exit,
}

/// An optional secondary text with a fixed color, shown on the right of the
/// button (like the counters in the reference UI).
#[derive(Debug, Clone)]
pub struct Badge {
    pub text: &'static str,
    /// Fixed RGB color, independent of the flowing gradient.
    pub color: (u8, u8, u8),
}

/// A button's static definition.
#[derive(Debug, Clone)]
pub struct ButtonDef {
    pub id: ButtonId,
    /// Main text, rendered with the flowing gradient.
    pub label: &'static str,
    /// Secondary text with a fixed color, shown on the right.
    pub badge: Option<Badge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// The action was handled; keep the overlay running.
    Continue,
    /// Shut the overlay down.
    Quit,
    /// Switch to the next gradient colour scheme.
    NextScheme,
}

impl ButtonId {
    /// All buttons, in declaration order (strum `EnumIter`).
    pub fn all() -> impl Iterator<Item = ButtonId> {
        ButtonId::iter()
    }

    /// The stable string id sent to the UI: the variant name
    /// (strum `IntoStaticStr`).
    pub fn code(self) -> &'static str {
        self.into()
    }

    /// Parse a string id from the UI back into a [`ButtonId`]
    /// (strum `EnumString` / `FromStr`).
    pub fn from_code(code: &str) -> Option<Self> {
        code.parse().ok()
    }

    /// Main text (gradient-colored).
    pub fn label(self) -> &'static str {
        match self {
            ButtonId::WindowsTop => "Window",
            ButtonId::WindowsTransparent => "Window",
            ButtonId::WindowsOverlay => "Window",
            ButtonId::WindowMinimize => "Window",
            ButtonId::WindowMaximize => "Window",
            ButtonId::Terminal => "Terminal",
            ButtonId::Alacritty => "Alacritty",
            ButtonId::Gradient => "Gradient",
            ButtonId::Hide => "Hide",
            ButtonId::Settings => "Settings",
            ButtonId::Exit => "Exit",
        }
    }

    /// Optional fixed-color secondary text shown on the right of the button.
    pub fn badge(self) -> Option<Badge> {
        match self {
            ButtonId::WindowsTop => Some(Badge {
                text: "Top",
                color: ORANGE,
            }),
            ButtonId::WindowsTransparent => Some(Badge {
                text: "Transparent",
                color: BLUE,
            }),
            ButtonId::WindowsOverlay => Some(Badge {
                text: "Overlay",
                color: BLUE,
            }),
            ButtonId::WindowMinimize => Some(Badge {
                text: "Minimize",
                color: RED,
            }),
            ButtonId::WindowMaximize => Some(Badge {
                text: "Maximize",
                color: ORANGE,
            }),
            _ => None,
        }
    }

    /// Runs the button's action. Wire the real feature for each id here.
    pub fn run(self) -> Action {
        match self {
            ButtonId::Exit => return Action::Quit,
            ButtonId::WindowsTop => log::info!("[action] Window Top"),
            ButtonId::WindowsTransparent => log::info!("[action] Window Transparent"),
            ButtonId::WindowsOverlay => log::info!("[action] Window Overlay"),
            ButtonId::WindowMinimize => log::info!("[action] Window Minimize"),
            ButtonId::WindowMaximize => log::info!("[action] Window Maximize"),
            ButtonId::Terminal => log::info!("[action] Terminal"),
            ButtonId::Alacritty => log::info!("[action] Terminal Alacritty"),
            ButtonId::Gradient => return Action::NextScheme,
            ButtonId::Hide => log::info!("[action] Hide"),
            ButtonId::Settings => log::info!("[action] Settings"),
        }
        Action::Continue
    }
}

/// Visual width weight of a string. CJK and other wide glyphs count as 2,
/// everything else as 1 — a close-enough proxy for rendered width.
fn visual_weight(s: &str) -> usize {
    s.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

/// A cheap initial guess used before the real measured widths arrive.
pub fn sorted_buttons() -> Vec<ButtonDef> {
    let mut defs: Vec<ButtonDef> = ButtonId::all()
        .map(|id| ButtonDef {
            id,
            label: id.label(),
            badge: id.badge(),
        })
        .collect();
    defs.sort_by_key(|d| {
        let total = visual_weight(d.label) + d.badge.as_ref().map_or(0, |b| visual_weight(b.text));
        std::cmp::Reverse(total)
    });
    defs
}
