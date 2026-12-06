//! Minimal Rust library demo: connect VoxGlyph directly to any TTS backend + live lip-sync.
//!
//! Run offline with eSpeak-NG (zero API keys):
//!   cargo run --example tts_lipsync_demo -- "Hello! I am Aria speaking with real-time FFT lip-sync."
//!
//! Or connect to OpenAI / local Kokoro / Chatterbox via environment variables:
//!   TTS_BACKEND=openai TTS_URL=http://localhost:8880/v1/audio/speech TTS_MODEL=kokoro TTS_VOICE=af_bella \
//!     cargo run --example tts_lipsync_demo -- "Running locally with neural speech!"

use std::io::IsTerminal;
use std::time::{Duration, Instant};

use anyhow::Result;
use voxglyph::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let text = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "Hello! I am VoxGlyph speaking with real-time 3D lip-sync.".to_string());

    let character_id = std::env::var("VOXGLYPH_CHARACTER").unwrap_or_else(|_| "aria_head".into());
    let tts_backend = std::env::var("TTS_BACKEND")
        .ok()
        .and_then(|s| TtsBackendKind::from_name(&s))
        .unwrap_or(TtsBackendKind::Espeak);

    let tts_cfg = TtsConfig {
        backend: tts_backend,
        voice: std::env::var("TTS_VOICE").ok(),
        model: std::env::var("TTS_MODEL").ok(),
        api_url: std::env::var("TTS_URL").ok(),
        api_key: std::env::var("TTS_API_KEY").ok(),
    };

    // 1. Synthesize speech to an audio file (WAV/MP3/OGG/FLAC) via pluggable TTS.
    let audio_path = synthesize(&text, &tts_cfg).await?;

    // 2. Decode audio in pure Rust (`symphonia`) & compute FFT viseme track (`rustfft`).
    let decoded = decode_audio_file(&audio_path)?;
    let track = LipSyncTrack::analyze(&decoded, 25.0);
    let duration = track.duration_secs;

    // 3. Build a VoxGlyphEngine for any of the 108 characters (or a custom plugin).
    let mut engine = VoxGlyphEngine::builder()
        .character_id(&character_id)
        .expression(ExpressionKind::Happy)
        .mode(RenderMode::HalfBlock)
        .build();
    engine.attach_lipsync(track);

    // 4. Play audio + render lip-synced 3D frames at 60 FPS!
    let mut display = if std::io::stdout().is_terminal() {
        Some(TerminalDisplay::enter(true)?)
    } else {
        None
    };
    let mut player = AudioPlayer::start(&audio_path, duration, false);
    let mut last = Instant::now();

    while player.is_playing() {
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().clamp(0.001, 0.05);
        last = now;

        engine.seek_lipsync(player.position_secs());
        engine.step(dt);

        if let Some(disp) = display.as_mut() {
            let (cols, rows) = TerminalDisplay::size();
            let lines = engine.render_lines(cols, rows.saturating_sub(1));
            let status = format!(
                " VoxGlyph TTS Demo | {} | {:.1}s / {:.1}s | [q] quit",
                character_id,
                player.position_secs().min(duration),
                duration
            );
            disp.draw(&lines, Some(&status))?;
            if let Ok(Some(InputAction::Quit)) = TerminalDisplay::poll_action(Duration::ZERO) {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }

    player.stop();
    let _ = std::fs::remove_file(&audio_path);
    Ok(())
}
