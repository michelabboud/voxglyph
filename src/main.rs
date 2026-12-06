//! VoxGlyph CLI — real-time 3D SDF talking avatars in your terminal and browser.

use std::io::{self, BufRead, IsTerminal};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use clap::{Parser, ValueEnum};

use voxglyph::audio::decoder::decode_audio_file;
use voxglyph::audio::lipsync::LipSyncTrack;
use voxglyph::audio::player::AudioPlayer;
use voxglyph::audio::stt::{SttBackendKind, SttConfig, transcribe};
use voxglyph::audio::tts::{TtsBackendKind, TtsConfig, synthesize};
use voxglyph::render::canvas::{encode_frame, encode_lines};
use voxglyph::render::terminal::{InputAction, TerminalDisplay};
use voxglyph::render::{
    Camera, FrameBuffer, RaymarchConfig, RenderMode, render_scene, render_scene_into,
};
use voxglyph::sdf::characters::{AvatarRig, ExpressionKind};
use voxglyph::sdf::material::PaletteKind;
use voxglyph::sdf::plugin::{CharacterPlugin, CharacterRegistry};
use voxglyph::sdf::scene::{PluginHeadScene, PluginMorphScene, PluginMorphTimeline};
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
    about = "Real-time 3D SDF talking avatars (10 classic + 25 anime + plugins) in your terminal and browser",
    long_about = None
)]
struct Cli {
    /// Character ID to render (any classic, anime, or loaded plugin character; see --list-characters)
    #[arg(short = 'c', long, default_value = "human")]
    character: String,

    /// Character group filter for interactive cycling, morphing, and listing (all, classic, anime, or plugin group)
    #[arg(short = 'g', long, default_value = "all")]
    group: String,

    /// List all available characters grouped by category and exit
    #[arg(long)]
    list_characters: bool,

    /// Load one or more external JSON character plugin files
    #[arg(long)]
    plugin: Vec<PathBuf>,

    /// Load all `*.json` character plugin files from a directory
    #[arg(long)]
    plugin_dir: Option<PathBuf>,

    /// Override color palette (omit to use each character's signature palette/anime colors)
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

    /// Enable continuous liquid 3D SDF morphing across characters in the active --group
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

    /// Speech-to-Text (STT) backend (web-speech, openai, whisper-cli)
    #[arg(long, value_enum, default_value_t = SttBackendKind::WebSpeech)]
    stt_backend: SttBackendKind,

    /// STT model name or path (e.g. whisper-1, base.en, large-v3-turbo)
    #[arg(long)]
    stt_model: Option<String>,

    /// STT language hint (e.g. en, ja, fr)
    #[arg(long)]
    stt_language: Option<String>,

    /// Custom OpenAI-compatible STT endpoint URL (e.g. http://localhost:8000/v1/audio/transcriptions)
    #[arg(long)]
    stt_url: Option<String>,

    /// API key for cloud STT providers (or use OPENAI_API_KEY)
    #[arg(long)]
    stt_api_key: Option<String>,

    /// Transcribe an audio file to text using the configured STT backend and exit
    #[arg(long)]
    transcribe: Option<PathBuf>,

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

    // Initialize registry with 10 classic + 25 anime characters + any external JSON plugins.
    let mut registry = CharacterRegistry::with_builtins();
    for path in &cli.plugin {
        registry.load_json_file(path)?;
    }
    if let Some(dir) = &cli.plugin_dir {
        registry.load_plugin_dir(dir)?;
    }

    if cli.list_characters {
        print_character_catalog(&registry, &cli.group);
        return Ok(());
    }

    let active_char = match registry.get(&cli.character) {
        Some(c) => c,
        None => {
            bail!(
                "unknown character '{}'. Run `voxglyph --list-characters` to see all {} available characters.",
                cli.character,
                registry.len()
            );
        }
    };

    let use_plugin_colors = cli.palette.is_none();
    let palette = cli.palette.unwrap_or_else(|| active_char.default_palette());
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
    let stt_cfg = SttConfig {
        backend: cli.stt_backend,
        model: cli.stt_model.clone(),
        language: cli.stt_language.clone(),
        api_url: cli.stt_url.clone(),
        api_key: cli.stt_api_key.clone(),
    };

    if let Some(audio_path) = cli.transcribe.as_ref() {
        let text = transcribe(audio_path, &stt_cfg).await?;
        println!("{text}");
        return Ok(());
    }

    if cli.bench {
        run_benchmark(&cli, active_char, palette, use_plugin_colors, &config);
        return Ok(());
    }

    if cli.serve {
        let state = AppState::with_registry(
            active_char.id(),
            &cli.group,
            cli.expression,
            palette,
            use_plugin_colors,
            cli.morph || cli.animate == AnimateMode::Morph,
            registry,
            tts_cfg,
            stt_cfg,
        );
        return serve(&cli.host, cli.port, state).await;
    }

    if cli.r#static {
        run_static(
            &cli,
            active_char,
            palette,
            use_plugin_colors,
            truecolor,
            &config,
        );
        return Ok(());
    }

    if let Some(audio_path) = cli.speak_audio.as_ref() {
        return run_speak_audio(
            &cli,
            active_char,
            audio_path,
            palette,
            use_plugin_colors,
            truecolor,
            &config,
        );
    }

    if let Some(text) = cli.speak.as_ref() {
        let path = synthesize(text, &tts_cfg).await?;
        let res = run_speak_audio(
            &cli,
            active_char,
            &path,
            palette,
            use_plugin_colors,
            truecolor,
            &config,
        );
        let _ = std::fs::remove_file(&path);
        return res;
    }

    if cli.stdin {
        return run_stdin_loop(
            &cli,
            active_char,
            &tts_cfg,
            palette,
            use_plugin_colors,
            truecolor,
            &config,
        )
        .await;
    }

    run_terminal_loop(
        &cli,
        &registry,
        active_char,
        palette,
        use_plugin_colors,
        truecolor,
        &config,
    )
}

fn print_character_catalog(registry: &CharacterRegistry, group_filter: &str) {
    let groups: Vec<String> = if group_filter.eq_ignore_ascii_case("all") {
        registry.groups()
    } else {
        vec![group_filter.to_ascii_lowercase()]
    };

    println!("VoxGlyph Character Catalog ({} total):", registry.len());
    for g in groups {
        let chars = registry.characters_in_group(&g);
        if chars.is_empty() {
            continue;
        }
        println!("\n[{}] ({} characters)", g.to_uppercase(), chars.len());
        for c in chars {
            println!(
                "  {:14} {:20} {}",
                c.id(),
                c.display_name(),
                c.description()
            );
        }
    }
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

fn run_static(
    cli: &Cli,
    character: Arc<dyn CharacterPlugin>,
    palette: PaletteKind,
    use_plugin_colors: bool,
    truecolor: bool,
    config: &RaymarchConfig,
) {
    let (cols, rows) = (cli.width.unwrap_or(80), cli.height.unwrap_or(32));
    let mut rig = AvatarRig::new();
    rig.idle_enabled = false;
    rig.set_expression_instant(cli.expression);
    rig.manual_tilt = Some(glam::Vec3::new(0.03, 0.12, 0.0));

    let scene = PluginHeadScene::new(character, &rig, use_plugin_colors);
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
    character: Arc<dyn CharacterPlugin>,
    audio_path: &std::path::Path,
    palette: PaletteKind,
    use_plugin_colors: bool,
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
            let scene = PluginHeadScene::new(Arc::clone(&character), &rig, use_plugin_colors);
            render_scene_into(&scene, &mut fb, cli.mode, &camera, palette, config);
            let lines = encode_lines(&fb, cli.mode, truecolor);
            let status = format!(
                " VoxGlyph | {} [{}] | {} | speaking {:.1}s / {:.1}s | [q] quit",
                character.id(),
                character.group(),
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
    character: Arc<dyn CharacterPlugin>,
    tts_cfg: &TtsConfig,
    palette: PaletteKind,
    use_plugin_colors: bool,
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
        let res = run_speak_audio(
            cli,
            Arc::clone(&character),
            &path,
            palette,
            use_plugin_colors,
            truecolor,
            config,
        );
        let _ = std::fs::remove_file(&path);
        res?;
    }
    Ok(())
}

fn run_terminal_loop(
    cli: &Cli,
    registry: &CharacterRegistry,
    initial_char: Arc<dyn CharacterPlugin>,
    initial_palette: PaletteKind,
    initial_use_plugin_colors: bool,
    truecolor: bool,
    config: &RaymarchConfig,
) -> Result<()> {
    let mut display = TerminalDisplay::enter(true)?;
    let camera = Camera::default();
    let mut rig = AvatarRig::new();
    rig.set_expression(cli.expression);

    let mut group_names = vec!["all".to_string()];
    group_names.extend(registry.groups());
    let mut group_idx = group_names
        .iter()
        .position(|g| g.eq_ignore_ascii_case(&cli.group))
        .unwrap_or(0);

    let mut roster = registry.characters_in_group(&group_names[group_idx]);
    if roster.is_empty() {
        roster = registry.all();
    }
    let mut char_idx = roster
        .iter()
        .position(|c| c.id() == initial_char.id())
        .unwrap_or(0);

    let mut use_plugin_colors = initial_use_plugin_colors;
    let mut pal_idx = PaletteKind::ALL
        .iter()
        .position(|&p| p == initial_palette)
        .unwrap_or(0);
    let mut mode = cli.mode;
    let mut morph_active = cli.morph || cli.animate == AnimateMode::Morph;
    let mut morph_tl =
        PluginMorphTimeline::new(roster.clone(), Some(roster[char_idx].id()), 2.2, 1.6);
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
        if let Some(limit) = cli.duration
            && start_time.elapsed().as_secs_f32() >= limit
        {
            break;
        }

        while let Ok(Some(action)) = TerminalDisplay::poll_action(Duration::ZERO) {
            match action {
                InputAction::Quit => return Ok(()),
                InputAction::TogglePause => paused = !paused,
                InputAction::NextCharacter => {
                    char_idx = (char_idx + 1) % roster.len();
                    morph_active = false;
                }
                InputAction::PrevCharacter => {
                    char_idx = (char_idx + roster.len() - 1) % roster.len();
                    morph_active = false;
                }
                InputAction::NextGroup => {
                    group_idx = (group_idx + 1) % group_names.len();
                    let next_roster = registry.characters_in_group(&group_names[group_idx]);
                    if !next_roster.is_empty() {
                        roster = next_roster;
                        char_idx = 0;
                        morph_tl = PluginMorphTimeline::new(roster.clone(), None, 2.2, 1.6);
                    }
                }
                InputAction::ToggleMode => mode = mode.next(),
                InputAction::NextPalette => {
                    use_plugin_colors = false;
                    pal_idx = (pal_idx + 1) % PaletteKind::ALL.len();
                }
                InputAction::ToggleMorph => {
                    morph_active = !morph_active;
                    if morph_active {
                        morph_tl = PluginMorphTimeline::new(
                            roster.clone(),
                            Some(roster[char_idx].id()),
                            2.2,
                            1.6,
                        );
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

        let palette = if use_plugin_colors {
            roster[char_idx].default_palette()
        } else {
            PaletteKind::ALL[pal_idx]
        };

        let label = if morph_active && let Some((a, b, alpha)) = morph_tl.current_pair() {
            let scene = PluginMorphScene::new(a, b, alpha, &rig, use_plugin_colors);
            render_scene_into(&scene, &mut fb, mode, &camera, palette, config);
            morph_tl.status_label()
        } else {
            let ch = Arc::clone(&roster[char_idx]);
            let scene = PluginHeadScene::new(Arc::clone(&ch), &rig, use_plugin_colors);
            render_scene_into(&scene, &mut fb, mode, &camera, palette, config);
            format!("{} [{}]", ch.id(), ch.group())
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
                " VoxGlyph | {label} (grp:{}) | expr:{} | {} | {measured_fps} FPS | [Tab] char [g] grp [1-8] expr [m] mode [c] pal [l] morph [q] quit",
                group_names[group_idx],
                rig.expr_kind.name(),
                mode.name(),
            )
        } else {
            format!(
                " VoxGlyph | {label} | expr:{} | {} | {measured_fps} FPS | [q] quit",
                rig.expr_kind.name(),
                mode.name(),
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

fn run_benchmark(
    cli: &Cli,
    character: Arc<dyn CharacterPlugin>,
    palette: PaletteKind,
    use_plugin_colors: bool,
    config: &RaymarchConfig,
) {
    let cols = cli.width.unwrap_or(80);
    let rows = cli.height.unwrap_or(30);
    let camera = Camera::default();
    let mut rig = AvatarRig::new();
    rig.set_expression(cli.expression);
    let threads = rayon::current_num_threads();

    println!(
        "VoxGlyph CPU Raymarching Benchmark (character: {} [{}], cols: {}, rows: {}, threads: {})",
        character.id(),
        character.group(),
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

        rig.update(0.016);
        let scene = PluginHeadScene::new(Arc::clone(&character), &rig, use_plugin_colors);
        render_scene_into(&scene, &mut fb, mode, &camera, palette, config);

        let start = Instant::now();
        for _ in 0..iters {
            rig.update(0.016);
            let scene = PluginHeadScene::new(Arc::clone(&character), &rig, use_plugin_colors);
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
