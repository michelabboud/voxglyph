//! Comprehensive integration tests for VoxGlyph (core library, rendering, audio lip-sync, TTS, HTTP API).

use glam::Vec3;

use voxglyph::prelude::*;
use voxglyph::sdf::{sd_ellipsoid, sd_sphere, smin};

#[cfg(feature = "audio")]
fn encode_pcm_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let q = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

#[test]
fn sdf_primitives_obey_distance_bounds() {
    assert!((sd_sphere(Vec3::ZERO, Vec3::ZERO, 1.0) + 1.0).abs() < 1e-5);
    assert!(sd_sphere(Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO, 1.0).abs() < 1e-5);
    assert!((sd_sphere(Vec3::new(2.0, 0.0, 0.0), Vec3::ZERO, 1.0) - 1.0).abs() < 1e-5);

    assert!(sd_ellipsoid(Vec3::ZERO, Vec3::ZERO, Vec3::new(1.0, 1.2, 0.9)) < 0.0);
    assert!(
        sd_ellipsoid(
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::ZERO,
            Vec3::new(1.0, 1.2, 0.9)
        ) > 0.0
    );

    let hard = 0.2_f32.min(0.25);
    let smooth = smin(0.2, 0.25, 0.2);
    assert!(smooth <= hard);
}

#[test]
fn library_engine_builder_renders_ansi_rgb_and_transparent_rgba() {
    let mut engine = VoxGlyphEngine::builder()
        .character(CharacterKind::Fish)
        .palette(PaletteKind::Ocean)
        .expression(ExpressionKind::Happy)
        .mode(RenderMode::HalfBlock)
        .idle(false)
        .build();

    engine.step(0.016);
    let ansi = engine.render_ansi(40, 16);
    assert!(ansi.contains('▀'));

    let lines = engine.render_lines(40, 16);
    assert_eq!(lines.len(), 16);

    let plain = engine.render_plain_ascii(40, 16);
    assert!(!plain.contains('\x1b'));

    let rgb = engine.render_rgb(64, 64);
    assert_eq!(rgb.len(), 64 * 64 * 3);

    let rgba = engine.render_rgba(64, 64, true);
    assert_eq!(rgba.len(), 64 * 64 * 4);
    let transparent_bg = rgba.chunks_exact(4).filter(|p| p[3] == 0).count();
    let opaque_fg = rgba.chunks_exact(4).filter(|p| p[3] == 255).count();
    assert!(
        transparent_bg > 200,
        "background pixels should be transparent"
    );
    assert!(opaque_fg > 400, "avatar pixels should be opaque");
}

#[test]
fn all_50_half_body_anime_characters_render_distinctly_and_groups_work() {
    let reg = CharacterRegistry::with_builtins();
    assert_eq!(
        reg.len(),
        108,
        "expected 10 classic + 24 heads + 24 realistic + 50 anime characters"
    );

    let classic = reg.characters_in_group("classic");
    let heads_f = reg.characters_in_group("heads-female");
    let heads_m = reg.characters_in_group("heads-male");
    let heads_all = reg.characters_in_group("heads");
    let real_f = reg.characters_in_group("realistic-female");
    let real_m = reg.characters_in_group("realistic-male");
    let real_all = reg.characters_in_group("realistic");
    let female = reg.characters_in_group("anime-female");
    let male = reg.characters_in_group("anime-male");
    let anime_all = reg.characters_in_group("anime");
    assert_eq!(classic.len(), 10);
    assert_eq!(heads_f.len(), 12);
    assert_eq!(heads_m.len(), 12);
    assert_eq!(heads_all.len(), 24);
    assert_eq!(real_f.len(), 12);
    assert_eq!(real_m.len(), 12);
    assert_eq!(real_all.len(), 24);
    assert_eq!(female.len(), 25);
    assert_eq!(male.len(), 25);
    assert_eq!(anime_all.len(), 50);

    // Style archetype groups must be populated
    for style in ["warriors", "mages", "school", "glam", "scifi", "fantasy"] {
        assert!(
            !reg.characters_in_group(style).is_empty(),
            "style group '{style}' should not be empty"
        );
    }

    let rig = AvatarRig::new();
    let cam = Camera::default();
    let cfg = RaymarchConfig::default();

    let mut renders = Vec::with_capacity(anime_all.len());
    for ch in &anime_all {
        let scene = PluginHeadScene::new(ch.clone(), &rig, true);
        let fb = render_scene(
            &scene,
            48,
            24,
            RenderMode::HalfBlock,
            &cam,
            ch.default_palette(),
            &cfg,
        );
        let hits = fb.pixels.iter().filter(|p| p.hit).count();
        assert!(
            hits > 350,
            "half-body anime character {} rendered too few pixels ({hits})",
            ch.id()
        );
        // Verify shoulders/chest actually appear in the lower half of the framebuffer!
        let lower_hits = fb.pixels[fb.pixels.len() / 2..]
            .iter()
            .filter(|p| p.hit)
            .count();
        assert!(
            lower_hits > 120,
            "half-body anime character {} missing chest/shoulders in lower frame ({lower_hits})",
            ch.id()
        );
        renders.push((
            ch.id().to_string(),
            encode_frame(&fb, RenderMode::HalfBlock, true),
        ));
    }

    for i in 0..renders.len() {
        for j in (i + 1)..renders.len() {
            assert_ne!(
                renders[i].1, renders[j].1,
                "anime characters {} and {} produced identical renders",
                renders[i].0, renders[j].0
            );
        }
    }
}

#[test]
fn all_24_realistic_half_body_human_avatars_render_distinctly() {
    let reg = CharacterRegistry::with_builtins();
    let realistic = reg.characters_in_group("realistic");
    assert_eq!(realistic.len(), 24);

    let rig = AvatarRig::new();
    let cam = Camera::default();
    let cfg = RaymarchConfig::default();

    let mut renders = Vec::with_capacity(realistic.len());
    for ch in &realistic {
        let scene = PluginHeadScene::new(ch.clone(), &rig, true);
        let fb = render_scene(
            &scene,
            48,
            24,
            RenderMode::HalfBlock,
            &cam,
            ch.default_palette(),
            &cfg,
        );
        let hits = fb.pixels.iter().filter(|p| p.hit).count();
        assert!(
            hits > 350,
            "realistic avatar {} rendered too few pixels ({hits})",
            ch.id()
        );
        let lower_hits = fb.pixels[fb.pixels.len() / 2..]
            .iter()
            .filter(|p| p.hit)
            .count();
        assert!(
            lower_hits > 120,
            "realistic avatar {} missing chest/shoulders ({lower_hits})",
            ch.id()
        );
        renders.push((
            ch.id().to_string(),
            encode_frame(&fb, RenderMode::HalfBlock, true),
        ));
    }

    for i in 0..renders.len() {
        for j in (i + 1)..renders.len() {
            assert_ne!(
                renders[i].1, renders[j].1,
                "realistic avatars {} and {} produced identical renders",
                renders[i].0, renders[j].0
            );
        }
    }
}

#[test]
fn all_24_human_heads_render_distinctly() {
    let reg = CharacterRegistry::with_builtins();
    let heads = reg.characters_in_group("heads");
    assert_eq!(heads.len(), 24);

    let rig = AvatarRig::new();
    let cam = Camera::default();
    let cfg = RaymarchConfig::default();

    let mut renders = Vec::with_capacity(heads.len());
    for ch in &heads {
        let scene = PluginHeadScene::new(ch.clone(), &rig, true);
        let fb = render_scene(
            &scene,
            48,
            24,
            RenderMode::HalfBlock,
            &cam,
            ch.default_palette(),
            &cfg,
        );
        let hits = fb.pixels.iter().filter(|p| p.hit).count();
        assert!(
            hits > 350,
            "human head {} rendered too few pixels ({hits})",
            ch.id()
        );
        renders.push((
            ch.id().to_string(),
            encode_frame(&fb, RenderMode::HalfBlock, true),
        ));
    }

    for i in 0..renders.len() {
        for j in (i + 1)..renders.len() {
            assert_ne!(
                renders[i].1, renders[j].1,
                "human heads {} and {} produced identical renders",
                renders[i].0, renders[j].0
            );
        }
    }
}

#[test]
fn rust_and_json_character_plugins_and_custom_groups_work() {
    use std::path::Path;
    use std::sync::Arc;

    struct DemoRustPlugin;
    impl CharacterPlugin for DemoRustPlugin {
        fn id(&self) -> &str {
            "demo_rust_bot"
        }
        fn display_name(&self) -> &str {
            "Demo Rust Bot"
        }
        fn group(&self) -> &str {
            "plugins"
        }
        fn eval(&self, p: Vec3, _pose: &CharacterPose) -> SdfHit {
            SdfHit::new(sd_sphere(p, Vec3::ZERO, 0.95), MaterialId::Accent)
        }
    }

    let mut engine = VoxGlyphEngine::builder()
        .mode(RenderMode::HalfBlock)
        .idle(false)
        .build();

    engine.register_plugin(Arc::new(DemoRustPlugin));
    let loaded = engine
        .load_plugin_file(Path::new("examples/plugins/cyber_fox.json"))
        .expect("load cyber_fox.json");
    assert_eq!(loaded, vec!["cyber_fox"]);

    engine.create_group("my_squad", &["kitsune_bride", "demo_rust_bot", "cyber_fox"]);
    assert_eq!(engine.registry().characters_in_group("my_squad").len(), 3);

    assert!(engine.set_character_id("cyber_fox"));
    let ansi_json = engine.render_ansi(40, 16);
    assert!(ansi_json.contains('▀'));

    assert!(engine.set_character_id("demo_rust_bot"));
    let ansi_rust = engine.render_ansi(40, 16);
    assert_ne!(ansi_json, ansi_rust);

    engine.set_group("my_squad");
    engine.set_morph(true);
    engine.step(2.8);
    let morph_frame = engine.render_ansi(40, 16);
    assert!(morph_frame.contains('▀'));
}

#[test]
fn all_10_characters_render_distinctly_from_front() {
    let rig = AvatarRig::new();
    let cam = Camera::default();
    let cfg = RaymarchConfig::default();

    let mut plain_renders = Vec::new();
    for &ch in CharacterKind::ALL {
        let scene = SingleHeadScene::new(ch, &rig);
        assert!(
            scene.eval(Vec3::ZERO).dist < 0.0,
            "{} origin should be inside head",
            ch.name()
        );
        assert!(scene.eval(Vec3::new(0.0, 0.0, 3.0)).dist > 1.0);

        let fb = render_scene(
            &scene,
            48,
            22,
            RenderMode::Ascii,
            &cam,
            ch.default_palette(),
            &cfg,
        );
        let hits = fb.pixels.iter().filter(|p| p.hit).count();
        assert!(
            hits > 150,
            "character {} rendered too few hit pixels ({hits})",
            ch.name()
        );
        plain_renders.push((ch.name(), encode_plain_ascii(&fb)));
    }

    for i in 0..plain_renders.len() {
        for j in (i + 1)..plain_renders.len() {
            assert_ne!(
                plain_renders[i].1, plain_renders[j].1,
                "characters {} and {} produced identical renders",
                plain_renders[i].0, plain_renders[j].0
            );
        }
    }
}

#[test]
fn expressions_and_mouth_override_visibly_deform_render() {
    let cam = Camera::default();
    let cfg = RaymarchConfig::default();

    let mut rig_neutral = AvatarRig::new();
    rig_neutral.set_expression_instant(ExpressionKind::Neutral);
    let fb_neutral = render_scene(
        &SingleHeadScene::new(CharacterKind::Human, &rig_neutral),
        56,
        26,
        RenderMode::Ascii,
        &cam,
        PaletteKind::Studio,
        &cfg,
    );

    let mut rig_surprised = AvatarRig::new();
    rig_surprised.set_expression_instant(ExpressionKind::Surprised);
    rig_surprised.set_mouth(0.95, 0.80, 0.70);
    let fb_surprised = render_scene(
        &SingleHeadScene::new(CharacterKind::Human, &rig_surprised),
        56,
        26,
        RenderMode::Ascii,
        &cam,
        PaletteKind::Studio,
        &cfg,
    );

    assert_ne!(
        encode_plain_ascii(&fb_neutral),
        encode_plain_ascii(&fb_surprised)
    );
}

#[test]
fn liquid_morph_blends_smoothly_between_characters() {
    let rig = AvatarRig::new();
    let mut tl = MorphTimeline::new(CharacterKind::Human, 0.5, 1.0);
    tl.update(1.0);
    let (a, b, alpha) = tl.current_pair();
    assert_eq!(a, CharacterKind::Human);
    assert_ne!(a, b);
    assert!(alpha > 0.2 && alpha < 0.8);

    let scene_a = SingleHeadScene::new(a, &rig);
    let scene_b = SingleHeadScene::new(b, &rig);
    let scene_mid = MorphHeadScene::new(a, b, 0.5, &rig);

    let p = Vec3::new(0.4, 0.6, 0.5);
    let da = scene_a.eval(p).dist;
    let db = scene_b.eval(p).dist;
    let dm = scene_mid.eval(p).dist;
    assert!((dm - 0.5 * (da + db)).abs() < 1e-4);
}

#[test]
fn all_three_terminal_render_modes_encode_expected_dimensions() {
    let rig = AvatarRig::new();
    let scene = SingleHeadScene::new(CharacterKind::Robot, &rig);
    let cam = Camera::default();
    let cfg = RaymarchConfig::default();

    for mode in [
        RenderMode::Ascii,
        RenderMode::HalfBlock,
        RenderMode::Braille,
    ] {
        let fb = render_scene(&scene, 40, 16, mode, &cam, PaletteKind::Robot, &cfg);
        let lines = encode_lines(&fb, mode, true);
        assert_eq!(
            lines.len(),
            16,
            "mode {} should output 16 rows",
            mode.name()
        );
        let full = encode_frame(&fb, mode, true);
        assert!(
            full.contains("\x1b[38;2;"),
            "mode {} should emit truecolor ANSI",
            mode.name()
        );
        if mode == RenderMode::HalfBlock {
            assert!(full.contains('▀'));
        }
        if mode == RenderMode::Braille {
            assert!(full.chars().any(|c| ('\u{2800}'..='\u{28FF}').contains(&c)));
        }
    }
}

#[cfg(feature = "audio")]
#[test]
fn symphonia_wav_decode_and_fft_lipsync_distinguish_silence_vowel_and_sibilant() {
    use std::f32::consts::TAU;

    let sr = 16_000u32;
    let n_seg = (sr as f32 * 0.4) as usize;
    let mut samples = Vec::with_capacity(n_seg * 3);

    samples.extend(std::iter::repeat_n(0.0_f32, n_seg));
    for i in 0..n_seg {
        let t = i as f32 / sr as f32;
        samples.push((TAU * 300.0 * t).sin() * 0.75);
    }
    for i in 0..n_seg {
        let t = i as f32 / sr as f32;
        samples.push((TAU * 4200.0 * t).sin() * 0.75);
    }

    let wav_bytes = encode_pcm_wav(&samples, sr);
    let decoded: AudioBuffer = decode_audio_bytes(wav_bytes, Some("wav")).expect("decode wav");
    assert_eq!(decoded.sample_rate, sr);
    assert!((decoded.duration_secs() - 1.2).abs() < 0.02);

    let track = LipSyncTrack::analyze(&decoded, 25.0);
    let silence_pose = track.sample(0.20);
    let vowel_pose = track.sample(0.60);
    let sibilant_pose = track.sample(1.00);

    assert!(silence_pose.openness < 0.05);
    assert!(vowel_pose.openness > 0.55 && vowel_pose.pucker > 0.35);
    assert!(sibilant_pose.width > vowel_pose.width && sibilant_pose.pucker < vowel_pose.pucker);

    // Also verify VoxGlyphEngine attached lip-sync progression.
    let mut engine = VoxGlyphEngine::new(CharacterKind::Human);
    engine.attach_lipsync(track);
    assert!(engine.is_speaking());
    engine.seek_lipsync(0.60);
    let (open, _, pucker) = engine.rig.mouth_override.expect("mouth active");
    assert!(open > 0.55 && pucker > 0.35);
    engine.clear_lipsync();
    assert!(!engine.is_speaking());
}

#[cfg(feature = "server")]
#[tokio::test]
async fn axum_server_health_state_and_audio_upload_routes() {
    use std::f32::consts::TAU;

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    let state = AppState::new(
        CharacterKind::Human,
        ExpressionKind::Neutral,
        PaletteKind::Studio,
        false,
        TtsConfig::default(),
    );
    let app = build_router(state);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["character"], "human");
    assert_eq!(json["total_characters"], 108);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters?group=anime-female")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["characters"].as_array().unwrap().len(), 25);

    // GET & POST /api/audio-config live-switch TTS and STT providers
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/audio-config")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"tts_backend":"openai","tts_voice":"af_bella","tts_url":"http://localhost:8880/v1/audio/speech","stt_backend":"openai","stt_model":"whisper-1","stt_language":"ja"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["tts_backend"], "openai");
    assert_eq!(json["tts_voice"], "af_bella");
    assert_eq!(json["stt_backend"], "openai");
    assert_eq!(json["stt_language"], "ja");

    let plugin_json = std::fs::read_to_string("examples/plugins/cyber_fox.json").unwrap();
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/plugins")
                .header("content-type", "application/json")
                .body(Body::from(plugin_json))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["loaded"][0], "cyber_fox");

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/state")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"character":"robot","expression":"happy","palette":"neon","morph":true}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["character"], "robot");
    assert_eq!(json["expression"], "happy");
    assert_eq!(json["palette"], "neon");
    assert_eq!(json["morph"], true);

    let sr = 16_000u32;
    let samples: Vec<f32> = (0..4000)
        .map(|i| (TAU * 440.0 * (i as f32 / sr as f32)).sin() * 0.6)
        .collect();
    let wav = encode_pcm_wav(&samples, sr);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/speak-audio?ext=wav")
                .header("content-type", "application/octet-stream")
                .body(Body::from(wav))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "speaking");
    assert!(json["frames_count"].as_u64().unwrap() >= 8);

    let resp = app
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let html = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    assert!(std::str::from_utf8(&html).unwrap().contains("VOXGLYPH"));
}

#[cfg(feature = "tts")]
#[tokio::test]
async fn espeak_tts_end_to_end_when_installed() {
    let available = std::process::Command::new("espeak-ng")
        .arg("--version")
        .output()
        .is_ok();
    if !available {
        return;
    }

    let cfg = TtsConfig {
        backend: TtsBackendKind::Espeak,
        ..Default::default()
    };
    let path = synthesize("Hello from VoxGlyph in Rust.", &cfg)
        .await
        .expect("espeak-ng synthesis should succeed");
    let decoded = decode_audio_file(&path).expect("decode espeak wav");
    let _ = std::fs::remove_file(&path);
    assert!(decoded.duration_secs() > 0.3);

    let track = LipSyncTrack::analyze(&decoded, 25.0);
    let peak_open = track
        .frames
        .iter()
        .map(|f| f.openness)
        .fold(0.0_f32, f32::max);
    assert!(peak_open > 0.5);
}
