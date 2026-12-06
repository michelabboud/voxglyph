//! Library example: drive VoxGlyph's 3D avatar mouth from raw audio samples using `LipSyncTrack`.
//!
//! Run with:
//!   cargo run --example lipsync_embed --no-default-features --features audio

use std::f32::consts::TAU;
use voxglyph::prelude::*;

fn main() {
    // Synthesize a 1-second vocal-like test waveform (alternating low vowel and high sibilant).
    let sr = 16_000u32;
    let samples: Vec<f32> = (0..sr)
        .map(|i| {
            let t = i as f32 / sr as f32;
            if t < 0.2 {
                0.0
            } else if t < 0.6 {
                (TAU * 320.0 * t).sin() * 0.7
            } else {
                (TAU * 3600.0 * t).sin() * 0.6
            }
        })
        .collect();

    let audio = AudioBuffer {
        samples,
        sample_rate: sr,
    };
    let track = LipSyncTrack::analyze(&audio, 25.0);

    let mut engine = VoxGlyphEngine::builder()
        .character(CharacterKind::Alien)
        .mode(RenderMode::Ascii)
        .build();
    engine.attach_lipsync(track);

    for step_idx in 0..5 {
        engine.step(0.2);
        let mouth = engine.rig.mouth_override.unwrap_or((0.0, 1.0, 0.0));
        println!(
            "t={:.1}s | speaking={} | open={:.2} width={:.2} pucker={:.2}",
            (step_idx + 1) as f32 * 0.2,
            engine.is_speaking(),
            mouth.0,
            mouth.1,
            mouth.2
        );
    }
}
