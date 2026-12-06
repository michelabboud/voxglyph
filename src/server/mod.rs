//! Live HTTP + WebSocket studio server powered by `axum`.
//!
//! Endpoints:
//! - `GET  /`                 -> Embedded interactive Web Studio UI
//! - `GET  /api/health`       -> Server health & active avatar metadata
//! - `GET  /api/characters`   -> List all characters & groups (classic, 50 anime, plugins)
//! - `POST /api/plugins`      -> Dynamically register JSON character plugin(s) at runtime
//! - `POST /api/state`        -> Update character, group, expression, palette, or liquid morphing
//! - `GET  /api/audio-config` -> Inspect active TTS & STT provider settings
//! - `POST /api/audio-config` -> Live-switch TTS and/or STT backend, voice, model, language, URL
//! - `POST /api/speak`        -> Synthesize TTS audio, run FFT lip-sync, and broadcast live
//! - `POST /api/speak-audio`  -> Accept raw WAV/MP3/OGG/FLAC bytes, run FFT lip-sync, broadcast
//! - `POST /api/transcribe`   -> Run configured STT backend on uploaded audio bytes
//! - `GET  /ws`               -> Bi-directional WebSocket (JSON control + binary RGB frame stream)

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Json};
use axum::routing::{get, post};
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::sync::{RwLock, broadcast};
use tower_http::cors::CorsLayer;

use crate::audio::decoder::{decode_audio_bytes, decode_audio_file};
use crate::audio::lipsync::{LipSyncFrame, LipSyncTrack, MouthPose};
use crate::audio::stt::{SttBackendKind, SttConfig, transcribe_bytes};
use crate::audio::tts::{TtsBackendKind, TtsConfig, synthesize};
use crate::render::{Camera, FrameBuffer, RaymarchConfig, RenderMode, render_scene_into};
use crate::sdf::characters::{AvatarRig, CharacterKind, ExpressionKind};
use crate::sdf::material::PaletteKind;
use crate::sdf::plugin::{CharacterMetadata, CharacterRegistry};
use crate::sdf::scene::{PluginHeadScene, PluginMorphScene, PluginMorphTimeline};

const WEB_UI_HTML: &str = include_str!("web_ui.html");

#[derive(Debug, Clone)]
pub struct ActiveSpeech {
    pub track: LipSyncTrack,
    pub started_at: Instant,
}

#[derive(Debug)]
pub struct AvatarState {
    pub character_id: String,
    pub group: String,
    pub expression: ExpressionKind,
    pub palette: PaletteKind,
    pub use_plugin_colors: bool,
    pub morph: bool,
    pub active_speech: Option<ActiveSpeech>,
    pub live_mic: Option<MouthPose>,
}

/// Server application state shared across Axum handlers.
pub struct AppState {
    pub avatar: RwLock<AvatarState>,
    pub registry: RwLock<CharacterRegistry>,
    pub tts: RwLock<TtsConfig>,
    pub stt: RwLock<SttConfig>,
    pub tx: broadcast::Sender<String>,
}

impl AppState {
    /// Construct server state with a classic [`CharacterKind`] and default built-in registry.
    pub fn new(
        character: CharacterKind,
        expression: ExpressionKind,
        palette: PaletteKind,
        morph: bool,
        tts: TtsConfig,
    ) -> Arc<Self> {
        Self::with_registry(
            character.name(),
            "all",
            expression,
            palette,
            true,
            morph,
            CharacterRegistry::with_builtins(),
            tts,
            SttConfig::default(),
        )
    }

    /// Construct server state with a custom [`CharacterRegistry`], TTS config, and STT config.
    #[allow(clippy::too_many_arguments)]
    pub fn with_registry(
        character_id: &str,
        group: &str,
        expression: ExpressionKind,
        palette: PaletteKind,
        use_plugin_colors: bool,
        morph: bool,
        registry: CharacterRegistry,
        tts: TtsConfig,
        stt: SttConfig,
    ) -> Arc<Self> {
        let resolved_id = registry
            .get(character_id)
            .map(|c| c.id().to_string())
            .unwrap_or_else(|| "human".to_string());
        let (tx, _) = broadcast::channel(64);
        Arc::new(Self {
            avatar: RwLock::new(AvatarState {
                character_id: resolved_id,
                group: group.to_ascii_lowercase(),
                expression,
                palette,
                use_plugin_colors,
                morph,
                active_speech: None,
                live_mic: None,
            }),
            registry: RwLock::new(registry),
            tts: RwLock::new(tts),
            stt: RwLock::new(stt),
            tx,
        })
    }
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
    character: String,
    group: String,
    expression: &'static str,
    palette: &'static str,
    morph: bool,
    total_characters: usize,
    tts_backend: &'static str,
    stt_backend: &'static str,
}

#[derive(Debug, Serialize)]
struct CharactersResponse {
    groups: Vec<String>,
    characters: Vec<CharacterMetadata>,
}

#[derive(Debug, Deserialize)]
pub struct CharactersQuery {
    pub group: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct StateUpdateRequest {
    pub character: Option<String>,
    pub group: Option<String>,
    pub expression: Option<String>,
    pub palette: Option<String>,
    pub morph: Option<bool>,
}

#[derive(Debug, Serialize)]
struct AudioConfigView {
    tts_backend: &'static str,
    tts_voice: Option<String>,
    tts_model: Option<String>,
    tts_url: Option<String>,
    tts_has_api_key: bool,
    stt_backend: &'static str,
    stt_model: Option<String>,
    stt_language: Option<String>,
    stt_url: Option<String>,
    stt_has_api_key: bool,
}

#[derive(Debug, Deserialize)]
pub struct AudioConfigUpdateRequest {
    pub tts_backend: Option<String>,
    pub tts_voice: Option<String>,
    pub tts_model: Option<String>,
    pub tts_url: Option<String>,
    pub tts_api_key: Option<String>,
    pub stt_backend: Option<String>,
    pub stt_model: Option<String>,
    pub stt_language: Option<String>,
    pub stt_url: Option<String>,
    pub stt_api_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SpeakRequest {
    pub text: String,
    pub voice: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AudioUploadQuery {
    pub ext: Option<String>,
}

#[derive(Debug, Serialize)]
struct SpeakResponse {
    status: &'static str,
    duration_secs: f32,
    frames_count: usize,
}

#[derive(Debug, Serialize)]
struct SpeakBroadcast<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'a str,
    mime: &'a str,
    audio_b64: String,
    duration_secs: f32,
    frames: Vec<LipSyncFrame>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum ClientWsMessage {
    State {
        character: Option<String>,
        group: Option<String>,
        expression: Option<String>,
        palette: Option<String>,
        morph: Option<bool>,
    },
    Mouth {
        openness: f32,
        width: f32,
        pucker: f32,
        active: Option<bool>,
    },
}

/// Build the Axum [`Router`] (usable standalone or mounted inside another Axum app).
pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route("/api/health", get(health_handler))
        .route("/api/characters", get(characters_handler))
        .route("/api/plugins", post(register_plugin_handler))
        .route("/api/state", post(update_state_handler))
        .route(
            "/api/audio-config",
            get(get_audio_config_handler).post(update_audio_config_handler),
        )
        .route("/api/speak", post(speak_handler))
        .route("/api/speak-audio", post(speak_audio_handler))
        .route("/api/transcribe", post(transcribe_handler))
        .route("/ws", get(ws_handler))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

/// Start the Axum HTTP + WebSocket studio server on `host:port`.
pub async fn serve(host: &str, port: u16, state: Arc<AppState>) -> Result<()> {
    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    let total = state.registry.read().await.len();
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("VoxGlyph Live Studio listening on http://{addr} ({total} characters loaded)");
    println!("  Web UI:        http://{addr}/");
    println!("  Characters:    GET  http://{addr}/api/characters");
    println!("  Audio Config:  GET/POST http://{addr}/api/audio-config (TTS & STT switcher)");
    println!("  Plugins API:   POST http://{addr}/api/plugins");
    println!("  Speak API:     POST http://{addr}/api/speak  {{\"text\":\"Hello!\"}}");
    println!("  Transcribe:    POST http://{addr}/api/transcribe?ext=wav");
    println!("  WebSocket:     ws://{addr}/ws");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn index_handler() -> Html<&'static str> {
    Html(WEB_UI_HTML)
}

async fn health_handler(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    let av = state.avatar.read().await;
    let total_characters = state.registry.read().await.len();
    let tts_backend = state.tts.read().await.backend.name();
    let stt_backend = state.stt.read().await.backend.name();
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        character: av.character_id.clone(),
        group: av.group.clone(),
        expression: av.expression.name(),
        palette: av.palette.name(),
        morph: av.morph,
        total_characters,
        tts_backend,
        stt_backend,
    })
}

async fn characters_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<CharactersQuery>,
) -> Json<CharactersResponse> {
    let reg = state.registry.read().await;
    Json(CharactersResponse {
        groups: reg.groups(),
        characters: reg.list_metadata(q.group.as_deref()),
    })
}

async fn get_audio_config_handler(State(state): State<Arc<AppState>>) -> Json<AudioConfigView> {
    Json(build_audio_config_view(&state).await)
}

async fn update_audio_config_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AudioConfigUpdateRequest>,
) -> impl IntoResponse {
    {
        let mut tts = state.tts.write().await;
        if let Some(b) = req
            .tts_backend
            .as_deref()
            .and_then(TtsBackendKind::from_name)
        {
            tts.backend = b;
        }
        if let Some(v) = req.tts_voice {
            tts.voice = if v.trim().is_empty() {
                None
            } else {
                Some(v.trim().to_string())
            };
        }
        if let Some(m) = req.tts_model {
            tts.model = if m.trim().is_empty() {
                None
            } else {
                Some(m.trim().to_string())
            };
        }
        if let Some(u) = req.tts_url {
            tts.api_url = if u.trim().is_empty() {
                None
            } else {
                Some(u.trim().to_string())
            };
        }
        if let Some(k) = req.tts_api_key
            && !k.trim().is_empty()
        {
            tts.api_key = Some(k.trim().to_string());
        }
    }
    {
        let mut stt = state.stt.write().await;
        if let Some(b) = req
            .stt_backend
            .as_deref()
            .and_then(SttBackendKind::from_name)
        {
            stt.backend = b;
        }
        if let Some(m) = req.stt_model {
            stt.model = if m.trim().is_empty() {
                None
            } else {
                Some(m.trim().to_string())
            };
        }
        if let Some(l) = req.stt_language {
            stt.language = if l.trim().is_empty() {
                None
            } else {
                Some(l.trim().to_string())
            };
        }
        if let Some(u) = req.stt_url {
            stt.api_url = if u.trim().is_empty() {
                None
            } else {
                Some(u.trim().to_string())
            };
        }
        if let Some(k) = req.stt_api_key
            && !k.trim().is_empty()
        {
            stt.api_key = Some(k.trim().to_string());
        }
    }

    (StatusCode::OK, Json(build_audio_config_view(&state).await))
}

async fn build_audio_config_view(state: &Arc<AppState>) -> AudioConfigView {
    let tts = state.tts.read().await;
    let stt = state.stt.read().await;
    AudioConfigView {
        tts_backend: tts.backend.name(),
        tts_voice: tts.voice.clone(),
        tts_model: tts.model.clone(),
        tts_url: tts.api_url.clone(),
        tts_has_api_key: tts.api_key.is_some(),
        stt_backend: stt.backend.name(),
        stt_model: stt.model.clone(),
        stt_language: stt.language.clone(),
        stt_url: stt.api_url.clone(),
        stt_has_api_key: stt.api_key.is_some(),
    }
}

async fn transcribe_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AudioUploadQuery>,
    body: Bytes,
) -> impl IntoResponse {
    let ext = q.ext.as_deref().unwrap_or("webm");
    let cfg = state.stt.read().await.clone();
    match transcribe_bytes(&body, ext, &cfg).await {
        Ok(text) => (
            StatusCode::OK,
            Json(
                serde_json::json!({ "status": "ok", "text": text, "backend": cfg.backend.name() }),
            ),
        ),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": err.to_string() })),
        ),
    }
}

async fn register_plugin_handler(
    State(state): State<Arc<AppState>>,
    body: String,
) -> impl IntoResponse {
    let loaded = {
        let mut reg = state.registry.write().await;
        reg.load_json_str(&body)
    };
    match loaded {
        Ok(ids) => {
            let _ = state
                .tx
                .send(serde_json::json!({ "type": "plugins_updated", "loaded": ids }).to_string());
            (
                StatusCode::OK,
                Json(serde_json::json!({ "status": "ok", "loaded": ids })),
            )
        }
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": err.to_string() })),
        ),
    }
}

async fn update_state_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<StateUpdateRequest>,
) -> impl IntoResponse {
    let snapshot = apply_state_update(
        &state,
        req.character,
        req.group,
        req.expression,
        req.palette,
        req.morph,
    )
    .await;
    (StatusCode::OK, Json(snapshot))
}

async fn apply_state_update(
    state: &Arc<AppState>,
    character: Option<String>,
    group: Option<String>,
    expression: Option<String>,
    palette: Option<String>,
    morph: Option<bool>,
) -> serde_json::Value {
    let reg = state.registry.read().await;
    let mut av = state.avatar.write().await;

    if let Some(g) = group {
        av.group = g.trim().to_ascii_lowercase();
    }
    if let Some(cid) = character.as_deref()
        && let Some(plugin) = reg.get(cid)
    {
        av.character_id = plugin.id().to_string();
        if palette.is_none() {
            av.use_plugin_colors = true;
            av.palette = plugin.default_palette();
        }
    }
    if let Some(e) = expression.as_deref().and_then(ExpressionKind::from_name) {
        av.expression = e;
    }
    if let Some(p_str) = palette.as_deref() {
        if p_str.eq_ignore_ascii_case("auto") {
            av.use_plugin_colors = true;
            if let Some(plugin) = reg.get(&av.character_id) {
                av.palette = plugin.default_palette();
            }
        } else if let Some(p) = parse_palette(p_str) {
            av.palette = p;
            av.use_plugin_colors = false;
        }
    }
    if let Some(m) = morph {
        av.morph = m;
    }

    let payload = serde_json::json!({
        "type": "state",
        "character": av.character_id,
        "group": av.group,
        "expression": av.expression.name(),
        "palette": if av.use_plugin_colors { "auto" } else { av.palette.name() },
        "morph": av.morph,
    });
    let _ = state.tx.send(payload.to_string());
    payload
}

async fn speak_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SpeakRequest>,
) -> impl IntoResponse {
    let mut tts_cfg = state.tts.read().await.clone();
    if req.voice.is_some() {
        tts_cfg.voice = req.voice;
    }

    let audio_path = match synthesize(&req.text, &tts_cfg).await {
        Ok(p) => p,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": err.to_string() })),
            );
        }
    };

    let bytes = match tokio::fs::read(&audio_path).await {
        Ok(b) => b,
        Err(err) => {
            let _ = tokio::fs::remove_file(&audio_path).await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            );
        }
    };

    let decoded = match decode_audio_file(&audio_path) {
        Ok(d) => d,
        Err(err) => {
            let _ = tokio::fs::remove_file(&audio_path).await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            );
        }
    };
    let mime = match audio_path.extension().and_then(|e| e.to_str()) {
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("flac") => "audio/flac",
        _ => "audio/wav",
    };
    let _ = tokio::fs::remove_file(&audio_path).await;

    let track = LipSyncTrack::analyze(&decoded, 25.0);
    let duration_secs = track.duration_secs;
    let frames_count = track.frames.len();
    let broadcast_msg = SpeakBroadcast {
        kind: "speak",
        text: &req.text,
        mime,
        audio_b64: base64::engine::general_purpose::STANDARD.encode(&bytes),
        duration_secs,
        frames: track.frames.clone(),
    };

    {
        let mut av = state.avatar.write().await;
        av.active_speech = Some(ActiveSpeech {
            track,
            started_at: Instant::now(),
        });
    }

    if let Ok(json) = serde_json::to_string(&broadcast_msg) {
        let _ = state.tx.send(json);
    }

    (
        StatusCode::OK,
        Json(
            serde_json::to_value(SpeakResponse {
                status: "speaking",
                duration_secs,
                frames_count,
            })
            .unwrap(),
        ),
    )
}

async fn speak_audio_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<AudioUploadQuery>,
    body: Bytes,
) -> impl IntoResponse {
    let ext = query.ext.as_deref().unwrap_or("wav");
    let decoded = match decode_audio_bytes(body.to_vec(), Some(ext)) {
        Ok(d) => d,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": err.to_string() })),
            );
        }
    };

    let track = LipSyncTrack::analyze(&decoded, 25.0);
    let duration_secs = track.duration_secs;
    let frames_count = track.frames.len();
    let mime = match ext {
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "audio/wav",
    };

    let broadcast_msg = SpeakBroadcast {
        kind: "speak",
        text: "uploaded audio",
        mime,
        audio_b64: base64::engine::general_purpose::STANDARD.encode(&body),
        duration_secs,
        frames: track.frames.clone(),
    };

    {
        let mut av = state.avatar.write().await;
        av.active_speech = Some(ActiveSpeech {
            track,
            started_at: Instant::now(),
        });
    }

    if let Ok(json) = serde_json::to_string(&broadcast_msg) {
        let _ = state.tx.send(json);
    }

    (
        StatusCode::OK,
        Json(
            serde_json::to_value(SpeakResponse {
                status: "speaking",
                duration_secs,
                frames_count,
            })
            .unwrap(),
        ),
    )
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(socket: WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.tx.subscribe();

    {
        let av = state.avatar.read().await;
        let init = serde_json::json!({
            "type": "state",
            "character": av.character_id,
            "group": av.group,
            "expression": av.expression.name(),
            "palette": if av.use_plugin_colors { "auto" } else { av.palette.name() },
            "morph": av.morph,
        });
        let _ = sender.send(Message::Text(init.to_string().into())).await;
    }

    let state_in = Arc::clone(&state);
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            if let Message::Text(txt) = msg
                && let Ok(parsed) = serde_json::from_str::<ClientWsMessage>(&txt)
            {
                match parsed {
                    ClientWsMessage::State {
                        character,
                        group,
                        expression,
                        palette,
                        morph,
                    } => {
                        let _ = apply_state_update(
                            &state_in, character, group, expression, palette, morph,
                        )
                        .await;
                    }
                    ClientWsMessage::Mouth {
                        openness,
                        width,
                        pucker,
                        active,
                    } => {
                        let mut av = state_in.avatar.write().await;
                        if active.unwrap_or(true) {
                            av.live_mic = Some(MouthPose {
                                openness: openness.clamp(0.0, 1.0),
                                width: width.clamp(0.5, 1.4),
                                pucker: pucker.clamp(0.0, 1.0),
                            });
                        } else {
                            av.live_mic = None;
                        }
                    }
                }
            }
        }
    });

    const W: usize = 220;
    const H: usize = 165;
    let camera = Camera::default();
    let config = RaymarchConfig {
        max_steps: 48,
        ..Default::default()
    };
    let mut fb = FrameBuffer::new(W, H);
    let mut rig = AvatarRig::new();
    let mut active_morph_group = String::new();
    let mut morph_tl = PluginMorphTimeline::new(Vec::new(), None, 2.2, 1.6);
    let mut last_tick = Instant::now();
    let mut interval = tokio::time::interval(Duration::from_millis(33));
    let mut wire = vec![0u8; 4 + W * H * 3];
    wire[0..2].copy_from_slice(&(W as u16).to_le_bytes());
    wire[2..4].copy_from_slice(&(H as u16).to_le_bytes());

    loop {
        tokio::select! {
            broadcast_res = rx.recv() => {
                if let Ok(text) = broadcast_res
                    && sender.send(Message::Text(text.into())).await.is_err()
                {
                    break;
                }
            }
            _ = interval.tick() => {
                let now = Instant::now();
                let dt = (now - last_tick).as_secs_f32().clamp(0.001, 0.1);
                last_tick = now;

                let (char_id, group, expression, palette, use_colors, morph, mouth_override) = {
                    let av = state.avatar.read().await;
                    let mouth = if let Some(speech) = &av.active_speech {
                        let t = speech.started_at.elapsed().as_secs_f32();
                        if t <= speech.track.duration_secs + 0.1 {
                            Some(speech.track.sample(t))
                        } else {
                            av.live_mic
                        }
                    } else {
                        av.live_mic
                    };
                    (
                        av.character_id.clone(),
                        av.group.clone(),
                        av.expression,
                        av.palette,
                        av.use_plugin_colors,
                        av.morph,
                        mouth,
                    )
                };

                rig.set_expression(expression);
                if let Some(m) = mouth_override {
                    rig.set_mouth(m.openness, m.width, m.pucker);
                } else {
                    rig.clear_mouth_override();
                }
                rig.update(dt);

                if morph {
                    if active_morph_group != group || morph_tl.sequence.is_empty() {
                        let reg = state.registry.read().await;
                        let seq = reg.characters_in_group(&group);
                        morph_tl = PluginMorphTimeline::new(seq, Some(&char_id), 2.2, 1.6);
                        active_morph_group = group;
                    }
                    morph_tl.update(dt);
                    if let Some((a, b, alpha)) = morph_tl.current_pair() {
                        let scene = PluginMorphScene::new(a, b, alpha, &rig, use_colors);
                        render_scene_into(&scene, &mut fb, RenderMode::HalfBlock, &camera, palette, &config);
                    }
                } else {
                    let plugin = {
                        let reg = state.registry.read().await;
                        reg.get(&char_id).or_else(|| reg.all().into_iter().next())
                    };
                    if let Some(plugin) = plugin {
                        let scene = PluginHeadScene::new(plugin, &rig, use_colors);
                        render_scene_into(&scene, &mut fb, RenderMode::HalfBlock, &camera, palette, &config);
                    }
                }

                for (i, px) in fb.pixels.iter().enumerate() {
                    let o = 4 + i * 3;
                    wire[o] = px.rgb[0];
                    wire[o + 1] = px.rgb[1];
                    wire[o + 2] = px.rgb[2];
                }

                if sender.send(Message::Binary(wire.clone().into())).await.is_err() {
                    break;
                }
            }
        }
    }

    recv_task.abort();
}

fn parse_palette(s: &str) -> Option<PaletteKind> {
    match s.trim().to_ascii_lowercase().as_str() {
        "studio" => Some(PaletteKind::Studio),
        "robot" => Some(PaletteKind::Robot),
        "sunset" => Some(PaletteKind::Sunset),
        "ghost" => Some(PaletteKind::Ghost),
        "neon" => Some(PaletteKind::Neon),
        "alien" => Some(PaletteKind::Alien),
        "ocean" => Some(PaletteKind::Ocean),
        "mono" => Some(PaletteKind::Mono),
        _ => None,
    }
}
