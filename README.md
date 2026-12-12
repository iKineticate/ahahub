# ahahub

**English** | [中文](README-zh.md)

A visual-effects Windows HUD with window management and more.

![The HUD](screenshots/overlay-glow-idle.png)

## Requirements

- Windows 10 or 11
- Rust 1.85+ (the crate uses edition 2024)
- An **elevated** session if you want UIAccess: on start the app tries to
  relaunch itself with a UIAccess token, which is what lets the HUD sit on top
  of fullscreen games. Without it the HUD still works, but fullscreen apps can
  cover it.

## Build and run

```powershell
cargo run              # debug: console logs, window stays capturable
cargo build --release  # optimized binary
```

Debug builds are deliberately capturable so the UI can be inspected while
working on it; release builds hide themselves from screen capture.

## Buttons

The on-screen order is by measured width, so this list is not the visual order.

| Row | Badge | What it does |
| --- | --- | --- |
| Window | Top | Toggles always-on-top on the focused window |
| Window | Focus | *placeholder* |
| Window | Minimize | *placeholder* |
| Window | Maximize | *placeholder* |
| Window | Transparent | *placeholder* |
| Window | Overlay | *placeholder* |
| Terminal | — | *placeholder* |
| Alacritty | — | *placeholder* |
| Gradient | — | Cycles the gradient scheme |
| Keycast | — | *placeholder — on-screen key display* |
| Hide | — | *placeholder* |
| Settings | — | *placeholder* |
| Exit | — | Quits the HUD |

Placeholders log an `[action]` line and do nothing else.

## Project layout

```
src/
├─ main.rs              app wiring: UI setup, timers, click dispatch
├─ single_instance.rs   one HUD per session (global mutex)
├─ uiaccess.rs          elevated "super always-on-top" relaunch
├─ view/                the Slint side
│  ├─ buttons.rs        button catalogue and action dispatch
│  ├─ glow.rs           per-row glow masks
│  └─ mod.rs            MainWindow → HWND bridge, row conversion
└─ window/              everything that talks to Windows about windows
   ├─ overlay.rs        our own window: styles, docking, staying on top
   ├─ target.rs         which window has the focus
   ├─ size.rs           Normal / Maximized / Fullscreen classification
   └─ topmost.rs        always-on-top state

ui/                     Slint UI sources
├─ main.slint           window layout, timers, width measurement
├─ button.slint         one row: glow, label, badge, hover
└─ theme.slint          OKLCH gradient engine and the five schemes
```

## Notes

- Window actions always target the window that has the focus when a row is
  clicked. The HUD never takes that focus, so clicking a row leaves the desktop
  exactly as it was — focus included.
- "Fullscreen" is detected geometrically (the visible frame equals the monitor
  rect, via `DwmGetWindowAttribute`), because borderless fullscreen windows are
  not marked as maximized.
- Colours are computed in OKLCH inside Slint, which keeps the gradient from
  passing through grey.

## License

MIT — see [LICENSE](LICENSE). UI built with [Slint](https://slint.dev) under the Slint Royalty-free License.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
