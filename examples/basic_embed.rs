//! Minimal zero-bloat library embedding example (works with `--no-default-features`).
//!
//! Run with:
//!   cargo run --example basic_embed --no-default-features

use voxglyph::prelude::*;

fn main() {
    let mut engine = VoxGlyphEngine::builder()
        .character(CharacterKind::Robot)
        .palette(PaletteKind::Robot)
        .expression(ExpressionKind::Happy)
        .mode(RenderMode::HalfBlock)
        .idle(false)
        .build();

    engine.nudge_tilt(0.15, 0.04);
    engine.set_mouth(0.55, 1.05, 0.15);
    engine.step(0.016);

    // 1. Render truecolor Half-Block HD frame for any terminal/TUI.
    let ansi = engine.render_ansi(64, 24);
    println!("{ansi}");

    // 2. Render raw RGBA32 with transparent background for games/GUIs/overlays.
    let rgba = engine.render_rgba(128, 128, true);
    let opaque_pixels = rgba.chunks_exact(4).filter(|px| px[3] == 255).count();
    eprintln!(
        "Rendered 128x128 RGBA32 buffer ({} bytes, {} foreground pixels).",
        rgba.len(),
        opaque_pixels
    );
}
