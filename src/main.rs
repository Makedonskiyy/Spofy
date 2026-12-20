//! Standalone interactive Win32 preview window for `spofy-trainer`.
//!
//! Run `cargo run --release` (or `spofy-preview.exe`) to test every submenu,
//! theme, floating 320x180 Studio Preview PNG card, hotkey, and procedural UI
//! sound cue directly on desktop without attaching to a host game.

fn main() {
    spofy_trainer::run_preview_window();
}
