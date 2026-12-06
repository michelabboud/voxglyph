//! VoxGlyph CLI — real-time 3D SDF talking avatars in your terminal and browser.

use std::io::{self, BufRead, IsTerminal};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use clap::{Parser, ValueEnum};

use voxglyph::audio::decoder::decode_audio_file;
use voxglyph::audio::lipsync::LipSyncTrack;
use voxglyph::audio::player::AudioPlayer;
use voxglyph::audio::tts::{TtsBackendKind, TtsConfig, synthesize};
use voxglyph::render::canvas::{encode_frame, encode_lines};
use voxglyph::render::terminal::{InputAction, TerminalDisplay};
use voxglyph::render::{
    Camera, FrameBuffer, RaymarchConfig, RenderMode, render_scene, render_scene_into,
};
use voxglyph::sdf::characters::{AvatarRig, CharacterKind, ExpressionKind};
use voxglyph::sdf::material::PaletteKind;
use voxglyph::sdf::scene::{MorphHeadScene, MorphTimeline, SingleHeadScene};
use voxglyph::server::{AppState, serve};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
enum AnimateMode {
    #[default]
    Idle,
    Expressions,
    Talk,
    Morph,
}

#[derive(Debug, Parser)]
#[command(
    name = "voxglyph",
    version,
    about = "Real-time 3D SDF talking avatars in your terminal and browser — powered by Rust",
    long_about = None
)]
struct Cli {
    /// Character archetype to render
    #[arg(short = 'c', long, value_enum, default_value_t = CharacterKind::Human)]
    character: CharacterKind,

    /// Color palette (defaults to the character's signature palette when omitted)
    #[arg(short = 'p', long, value_enum)]
    palette: Option<PaletteKind>,

    /// Terminal rendering mode (ascii, half-block, braille)
    #[arg(short = 'm', long, value_enum, default_value_t = RenderMode::HalfBlock)]
    mode: RenderMode,

    /// Initial facial expression
    #[arg(short = 'e', long, value_enum, default_value_t = ExpressionKind::Neutral)]
    expression: ExpressionKind,

    /// Animation preset for terminal mode
    #[arg(long, value_enum, default_value_t = AnimateMode::Idle)]
    animate: AnimateMode,

    /// Enable continuous liquid 3D SDF morphing across all characters
    #[arg(long)]
    morph: bool,

    /// Render a single static frame to stdout and exit
    #[arg(long)]
    r#static: bool,

    /// Launch interactive keyboard-controlled terminal studio
    #[arg(short = 'i', long)]
    interactive: bool,

    /// Disable ANSI truecolor escape codes (plain monochrome output)
    #[arg(long)]
    no_color: bool,

    /// Optional cel/toon shading quantization bands (e.g. 3 or 4)
    #[arg(long)]
    cel_bands: Option<u8>,

    /// Disable ambient occlusion for maximum FPS on low-power CPUs
    #[arg(long)]
    no_ao: bool,

    /// Target framerate for terminal playback
    #[arg(long, default_value_t = 60)]
    fps: u32,

    /// Override terminal width in columns
    #[arg(long)]
    width: Option<usize>,

    /// Override terminal height in rows
    #[arg(long)]
    height: Option<usize>,

    /// Stop animation automatically after N seconds
    #[arg(long)]
    duration: Option<f32>,

    /// Synthesize text via TTS and speak with real-time FFT lip-sync
    #[arg(short = 's', long)]
    speak: Option<String>,

    /// Lip-sync directly to an audio file (WAV, MP3, OGG, FLAC)
    #[arg(long)]
    speak_audio: Option<PathBuf>,

    /// Read lines from stdin and speak each line with live lip-sync
    #[arg(long)]
    stdin: bool,

    /// Mute audio playback (run lip-sync using silent clock — useful in headless CI)
    #[arg(long)]
    silent: bool,

    /// Text-to-speech backend
    #[arg(long, value_enum, default_value_t = TtsBackendKind::Espeak)]
    tts_backend: TtsBackendKind,

    /// Voice name or ID for TTS backend
    #[arg(long)]
    tts_voice: Option<String>,

    /// Model name or path (OpenAI, Kokoro, Chatterbox, ElevenLabs, or Piper .onnx)
    #[arg(long)]
    tts_model: Option<String>,

    /// Custom OpenAI-compatible TTS endpoint URL (e.g. http://localhost:8880/v1/audio/speech)
    #[arg(long)]
    tts_url: Option<String>,

    /// API key for cloud TTS providers (or use OPENAI_API_KEY / ELEVENLABS_API_KEY)
    #[arg(long)]
    tts_api_key: Option<String>,

    /// Start the live HTTP + WebSocket studio server
    #[arg(long)]
    serve: bool,

    /// Bind host for `--serve`
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Bind port for `--serve`
    #[arg(long, default_value_t = 8765)]
    port: u16,

    /// Run a real CPU FPS benchmark across ASCII, Half-Block HD, and Braille modes
    #[arg(long)]
    bench: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let palette = cli
        .palette
        .unwrap_or_else(|| cli.character.default_palette());
    let truecolor = !cli.no_color;
    let config = RaymarchConfig {
        ao: !cli.no_ao,
        cel_bands: cli.cel_bands,
        ..Default::default()
    };
    let tts_cfg = TtsConfig {
        backend: cli.tts_backend,
        voice: cli.tts_voice.clone(),
        model: cli.tts_model.clone(),
        api_url: cli.tts_url.clone(),
        api_key: cli.tts_api_key.clone(),
    };

    if cli.bench {
        run_benchmark(&cli, palette, &config);
        return Ok(());
    }

    if cli.serve {
        let state = AppState::new(
            cli.character,
            cli.expression,
            palette,
            cli.morph || cli.animate == AnimateMode::Morph,
            tts_cfg,
        );
        return serve(&cli.host, cli.port, state).await;
    }

    if cli.r#static {
        run_static(&cli, palette, truecolor, &config);
        return Ok(());
    }

    if let Some(audio_path) = cli.speak_audio.as_ref() {
        return run_speak_audio(&cli, audio_path, palette, truecolor, &config);
    }

    if let Some(text) = cli.speak.as_ref() {
        let path = synthesize(text, &tts_cfg).await?;
        let res = run_speak_audio(&cli, &path, palette, truecolor, &config);
        let _ = std::fs::remove_file(&path);
        return res;
    }

    if cli.stdin {
        return run_stdin_loop(&cli, &tts_cfg, palette, truecolor, &config).await;
    }

    run_terminal_loop(&cli, palette, truecolor, &config)
}

fn resolve_dims(cli: &Cli, reserve_status: bool) -> (usize, usize) {
    let (term_w, term_h) = if io::stdout().is_terminal() {
        TerminalDisplay::size()
    } else {
        (80, 28)
    };
    let w = cli.width.unwrap_or(term_w).clamp(20, 320);
    let max_h = if reserve_status {
        term_h.saturating_sub(1).max(10)
    } else {
        term_h
    };
    let h = cli.height.unwrap_or(max_h).clamp(10, 140);
    (w, h)
}

fn run_static(cli: &Cli, palette: PaletteKind, truecolor: bool, config: &RaymarchConfig) {
    let (cols, rows) = (cli.width.unwrap_or(80), cli.height.unwrap_or(32));
    let mut rig = AvatarRig::new();
    rig.idle_enabled = false;
    rig.set_expression_instant(cli.expression);
    rig.manual_tilt = Some(glam::Vec3::new(0.03, 0.12, 0.0));

    let scene = SingleHeadScene::new(cli.character, &rig);
    let fb = render_scene(
        &scene,
        cols,
        rows,
        cli.mode,
        &Camera::default(),
        palette,
        config,
    );
    println!("{}", encode_frame(&fb, cli.mode, truecolor));
}

fn run_speak_audio(
    cli: &Cli,
    audio_path: &std::path::Path,
    palette: PaletteKind,
    truecolor: bool,
    config: &RaymarchConfig,
) -> Result<()> {
    let decoded = decode_audio_file(audio_path)?;
    let track = LipSyncTrack::analyze(&decoded, 25.0);
    let duration = track.duration_secs;

    let interactive = io::stdout().is_terminal();
    let mut display = if interactive {
        Some(TerminalDisplay::enter(true)?)
    } else {
        None
    };

    let mut player = AudioPlayer::start(audio_path, duration, cli.silent);
    let camera = Camera::default();
    let mut rig = AvatarRig::new();
    rig.set_expression(cli.expression);
    let frame_period = Duration::from_secs_f64(1.0 / cli.fps.clamp(10, 240) as f64);
    let mut last_frame = Instant::now();
    let mut fb = FrameBuffer::new(4, 4);

    while player.is_playing() {
        let now = Instant::now();
        let dt = (now - last_frame).as_secs_f32().clamp(0.001, 0.1);
        last_frame = now;

        let t = player.position_secs();
        let pose = track.sample(t);
        rig.set_mouth(pose.openness, pose.width, pose.pucker);
        rig.update(dt);

        if let Some(disp) = display.as_mut() {
            let (cols, rows) = resolve_dims(cli, true);
            let (pw, ph) = cli.mode.pixel_dims(cols, rows);
            if fb.width != pw || fb.height != ph {
                fb = FrameBuffer::new(pw, ph);
            }
            let scene = SingleHeadScene::new(cli.character, &rig);
            render_scene_into(&scene, &mut fb, cli.mode, &camera, palette, config);
            let lines = encode_lines(&fb, cli.mode, truecolor);
            let status = format!(
                " VoxGlyph | {} | {} | speaking {:.1}s / {:.1}s | [q] quit",
                cli.character.name(),
                cli.mode.name(),
                t.min(duration),
                duration
            );
            disp.draw(&lines, Some(&status))?;

            if let Ok(Some(InputAction::Quit)) = TerminalDisplay::poll_action(Duration::ZERO) {
                break;
            }
        }

        let elapsed = now.elapsed();
        if elapsed < frame_period {
            std::thread::sleep(frame_period - elapsed);
        }
    }

    player.stop();
    if let Some(mut disp) = display {
        disp.restore();
    }
    Ok(())
}

async fn run_stdin_loop(
    cli: &Cli,
    tts_cfg: &TtsConfig,
    palette: PaletteKind,
    truecolor: bool,
    config: &RaymarchConfig,
) -> Result<()> {
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = synthesize(trimmed, tts_cfg).await?;
        let res = run_speak_audio(cli, &path, palette, truecolor, config);
        let _ = std::fs::remove_file(&path);
        res?;
    }
    Ok(())
}

fn run_terminal_loop(
    cli: &Cli,
    initial_palette: PaletteKind,
    truecolor: bool,
    config: &RaymarchConfig,
) -> Result<()> {
    let mut display = TerminalDisplay::enter(true)?;
    let camera = Camera::default();
    let mut rig = AvatarRig::new();
    rig.set_expression(cli.expression);

    let mut char_idx = CharacterKind::ALL
        .iter()
        .position(|&c| c == cli.character)
        .unwrap_or(0);
    let mut pal_idx = PaletteKind::ALL
        .iter()
        .position(|&p| p == initial_palette)
        .unwrap_or(0);
    let mut mode = cli.mode;
    let mut morph_active = cli.morph || cli.animate == AnimateMode::Morph;
    let mut morph_tl = MorphTimeline::new(cli.character, 2.2, 1.6);
    let mut paused = false;

    let frame_period = Duration::from_secs_f64(1.0 / cli.fps.clamp(10, 240) as f64);
    let start_time = Instant::now();
    let mut last_tick = Instant::now();
    let mut fps_timer = Instant::now();
    let mut fps_frames = 0u32;
    let mut measured_fps = 0u32;
    let mut expr_timer = 0.0_f32;
    let mut expr_idx = ExpressionKind::ALL
        .iter()
        .position(|&e| e == cli.expression)
        .unwrap_or(0);
    let mut fb = FrameBuffer::new(4, 4);

    loop {
        if let Some(limit) = cli.duration {
            if start_time.elapsed().as_secs_f32() >= limit {
                break;
            }
        }

        // Handle all pending key events without blocking.
        while let Ok(Some(action)) = TerminalDisplay::poll_action(Duration::ZERO) {
            match action {
                InputAction::Quit => return Ok(()),
                InputAction::TogglePause => paused = !paused,
                InputAction::NextCharacter => {
                    char_idx = (char_idx + 1) % CharacterKind::ALL.len();
                    morph_active = false;
                }
                InputAction::PrevCharacter => {
                    char_idx = (char_idx + CharacterKind::ALL.len() - 1) % CharacterKind::ALL.len();
                    morph_active = false;
                }
                InputAction::ToggleMode => mode = mode.next(),
                InputAction::NextPalette => {
                    pal_idx = (pal_idx + 1) % PaletteKind::ALL.len();
                }
                InputAction::ToggleMorph => {
                    morph_active = !morph_active;
                    if morph_active {
                        morph_tl = MorphTimeline::new(CharacterKind::ALL[char_idx], 2.2, 1.6);
                    }
                }
                InputAction::SetExpression(i) => {
                    if let Some(&e) = ExpressionKind::ALL.get(i) {
                        expr_idx = i;
                        rig.set_expression(e);
                    }
                }
                InputAction::Tilt(dyaw, dpitch) => {
                    rig.nudge_tilt(dyaw as f32 * 0.12, dpitch as f32 * 0.10);
                }
                InputAction::ResetView => rig.reset_tilt(),
            }
        }

        let now = Instant::now();
        let dt = (now - last_tick).as_secs_f32().clamp(0.001, 0.1);
        last_tick = now;

        if !paused {
            match cli.animate {
                AnimateMode::Expressions => {
                    expr_timer += dt;
                    if expr_timer >= 2.6 {
                        expr_timer = 0.0;
                        expr_idx = (expr_idx + 1) % ExpressionKind::ALL.len();
                        rig.set_expression(ExpressionKind::ALL[expr_idx]);
                    }
                }
                AnimateMode::Talk => {
                    let t = start_time.elapsed().as_secs_f32();
                    let open = ((t * 9.5).sin().abs() * 0.55 + (t * 4.1).sin().max(0.0) * 0.45)
                        .clamp(0.0, 0.95);
                    let width = 0.9 + (t * 3.3).cos() * 0.22;
                    let pucker = (t * 2.7).sin().max(0.0) * 0.55;
                    rig.set_mouth(open, width, pucker);
                }
                AnimateMode::Idle | AnimateMode::Morph => {}
            }

            rig.update(dt);
            if morph_active {
                morph_tl.update(dt);
            }
        }

        let (cols, rows) = resolve_dims(cli, true);
        let (pw, ph) = mode.pixel_dims(cols, rows);
        if fb.width != pw || fb.height != ph {
            fb = FrameBuffer::new(pw, ph);
        }

        let palette = PaletteKind::ALL[pal_idx];
        let label = if morph_active {
            let (a, b, alpha) = morph_tl.current_pair();
            let scene = MorphHeadScene::new(a, b, alpha, &rig);
            render_scene_into(&scene, &mut fb, mode, &camera, palette, config);
            morph_tl.status_label()
        } else {
            let ch = CharacterKind::ALL[char_idx];
            let scene = SingleHeadScene::new(ch, &rig);
            render_scene_into(&scene, &mut fb, mode, &camera, palette, config);
            format!("character: {}", ch.name())
        };

        let lines = encode_lines(&fb, mode, truecolor);
        fps_frames += 1;
        if fps_timer.elapsed() >= Duration::from_millis(500) {
            measured_fps = (fps_frames as f32 / fps_timer.elapsed().as_secs_f32()).round() as u32;
            fps_frames = 0;
            fps_timer = Instant::now();
        }

        let status = if cli.interactive {
            format!(
                " VoxGlyph | {label} | expr: {} | mode: {} | pal: {} | {measured_fps} FPS | [Tab] char [1-8] expr [m] mode [c] pal [l] morph [Arrows] tilt [q] quit",
                rig.expr_kind.name(),
                mode.name(),
                palette.name()
            )
        } else {
            format!(
                " VoxGlyph | {label} | expr: {} | mode: {} | pal: {} | {measured_fps} FPS | [q] quit",
                rig.expr_kind.name(),
                mode.name(),
                palette.name()
            )
        };
        let truncated_status: String = status.chars().take(cols).collect();
        display.draw(&lines, Some(&truncated_status))?;

        let elapsed = now.elapsed();
        if elapsed < frame_period {
            std::thread::sleep(frame_period - elapsed);
        }
    }

    display.restore();
    Ok(())
}

fn run_benchmark(cli: &Cli, palette: PaletteKind, config: &RaymarchConfig) {
    let cols = cli.width.unwrap_or(80);
    let rows = cli.height.unwrap_or(30);
    let camera = Camera::default();
    let mut rig = AvatarRig::new();
    rig.set_expression(cli.expression);
    let threads = rayon::current_num_threads();

    println!(
        "VoxGlyph CPU Raymarching Benchmark (character: {}, cols: {}, rows: {}, threads: {})",
        cli.character.name(),
        cols,
        rows,
        threads
    );
    println!("{:-<76}", "");

    for mode in [
        RenderMode::Ascii,
        RenderMode::HalfBlock,
        RenderMode::Braille,
    ] {
        let (pw, ph) = mode.pixel_dims(cols, rows);
        let mut fb = FrameBuffer::new(pw, ph);
        let iters = match mode {
            RenderMode::Ascii => 200,
            RenderMode::HalfBlock => 120,
            RenderMode::Braille => 40,
        };

        // Warmup
        rig.update(0.016);
        let scene = SingleHeadScene::new(cli.character, &rig);
        render_scene_into(&scene, &mut fb, mode, &camera, palette, config);

        let start = Instant::now();
        for _ in 0..iters {
            rig.update(0.016);
            let scene = SingleHeadScene::new(cli.character, &rig);
            render_scene_into(&scene, &mut fb, mode, &camera, palette, config);
            let _encoded = encode_frame(&fb, mode, true);
        }
        let elapsed = start.elapsed().as_secs_f64();
        let fps = iters as f64 / elapsed;
        let ms = (elapsed / iters as f64) * 1000.0;
        println!(
            "  {:12} | grid {:>3}x{:<3} ({:>6} rays) | {:>6.2} ms/frame | {:>7.1} FPS",
            mode.name(),
            pw,
            ph,
            pw * ph,
            ms,
            fps
        );
    }
}
