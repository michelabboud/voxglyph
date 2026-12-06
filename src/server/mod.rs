//! Live HTTP + WebSocket studio server powered by `axum`.
//!
//! Endpoints:
//! - `GET  /`                -> Embedded interactive Web Studio UI
//! - `GET  /api/health`      -> Server health & active avatar metadata
//! - `POST /api/state`       -> Update character, expression, palette, or liquid morphing
//! - `POST /api/speak`       -> Synthesize TTS audio, run FFT lip-sync, and broadcast live
//! - `POST /api/speak-audio` -> Accept raw WAV/MP3/OGG/FLAC bytes, run FFT lip-sync, broadcast
//! - `GET  /ws`              -> Bi-directional WebSocket (JSON control + binary RGB frame stream)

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
use crate::audio::tts::{TtsConfig, synthesize};
use crate::render::{Camera, FrameBuffer, RaymarchConfig, RenderMode, render_scene_into};
use crate::sdf::characters::{AvatarRig, CharacterKind, ExpressionKind};
use crate::sdf::material::PaletteKind;
use crate::sdf::scene::{MorphHeadScene, MorphTimeline, SingleHeadScene};

const WEB_UI_HTML: &str = include_str!("web_ui.html");

/// Active audio lip-sync playback tracked on the server.
#[derive(Debug, Clone)]
pub struct ActiveSpeech {
    pub track: LipSyncTrack,
    pub started_at: Instant,
}

/// Shared mutable avatar state across HTTP routes and WebSocket clients.
#[derive(Debug)]
pub struct AvatarState {
    pub character: CharacterKind,
    pub expression: ExpressionKind,
    pub palette: PaletteKind,
    pub morph: bool,
    pub active_speech: Option<ActiveSpeech>,
    pub live_mic: Option<MouthPose>,
}

/// Server application state shared across Axum handlers.
pub struct AppState {
    pub avatar: RwLock<AvatarState>,
    pub tts: TtsConfig,
    pub tx: broadcast::Sender<String>,
}

impl AppState {
    pub fn new(
        character: CharacterKind,
        expression: ExpressionKind,
        palette: PaletteKind,
        morph: bool,
        tts: TtsConfig,
    ) -> Arc<Self> {
        let (tx, _) = broadcast::channel(64);
        Arc::new(Self {
            avatar: RwLock::new(AvatarState {
                character,
                expression,
                palette,
                morph,
                active_speech: None,
                live_mic: None,
            }),
            tts,
            tx,
        })
    }
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
    character: &'static str,
    expression: &'static str,
    palette: &'static str,
    morph: bool,
}

#[derive(Debug, Deserialize)]
pub struct StateUpdateRequest {
    pub character: Option<String>,
    pub expression: Option<String>,
    pub palette: Option<String>,
    pub morph: Option<bool>,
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

/// Build the Axum [`Router`] (usable both in production and in `tower::ServiceExt` tests).
pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route("/api/health", get(health_handler))
        .route("/api/state", post(update_state_handler))
        .route("/api/speak", post(speak_handler))
        .route("/api/speak-audio", post(speak_audio_handler))
        .route("/ws", get(ws_handler))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

/// Start the Axum HTTP + WebSocket studio server on `host:port`.
pub async fn serve(host: &str, port: u16, state: Arc<AppState>) -> Result<()> {
    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("VoxGlyph Live Studio listening on http://{addr}");
    println!("  Web UI:     http://{addr}/");
    println!("  Health:     http://{addr}/api/health");
    println!("  Speak API:  POST http://{addr}/api/speak  {{\"text\":\"Hello!\"}}");
    println!("  WebSocket:  ws://{addr}/ws");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn index_handler() -> Html<&'static str> {
    Html(WEB_UI_HTML)
}

async fn health_handler(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    let av = state.avatar.read().await;
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        character: av.character.name(),
        expression: av.expression.name(),
        palette: av.palette.name(),
        morph: av.morph,
    })
}

async fn update_state_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<StateUpdateRequest>,
) -> impl IntoResponse {
    let snapshot = apply_state_update(
        &state,
        req.character,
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
    expression: Option<String>,
    palette: Option<String>,
    morph: Option<bool>,
) -> serde_json::Value {
    let mut av = state.avatar.write().await;
    if let Some(c) = character.as_deref().and_then(CharacterKind::from_name) {
        av.character = c;
    }
    if let Some(e) = expression.as_deref().and_then(ExpressionKind::from_name) {
        av.expression = e;
    }
    if let Some(p) = palette.as_deref().and_then(parse_palette) {
        av.palette = p;
    }
    if let Some(m) = morph {
        av.morph = m;
    }

    let payload = serde_json::json!({
        "type": "state",
        "character": av.character.name(),
        "expression": av.expression.name(),
        "palette": av.palette.name(),
        "morph": av.morph,
    });
    let _ = state.tx.send(payload.to_string());
    payload
}

async fn speak_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SpeakRequest>,
) -> impl IntoResponse {
    let mut tts_cfg = state.tts.clone();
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

    // Send initial state snapshot to newly connected browser.
    {
        let av = state.avatar.read().await;
        let init = serde_json::json!({
            "type": "state",
            "character": av.character.name(),
            "expression": av.expression.name(),
            "palette": av.palette.name(),
            "morph": av.morph,
        });
        let _ = sender.send(Message::Text(init.to_string().into())).await;
    }

    let state_in = Arc::clone(&state);
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            if let Message::Text(txt) = msg {
                if let Ok(parsed) = serde_json::from_str::<ClientWsMessage>(&txt) {
                    match parsed {
                        ClientWsMessage::State {
                            character,
                            expression,
                            palette,
                            morph,
                        } => {
                            let _ = apply_state_update(
                                &state_in, character, expression, palette, morph,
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
        }
    });

    // Live 30 FPS Rust Rayon render stream (160x120 packed RGB binary frame).
    const W: usize = 160;
    const H: usize = 120;
    let camera = Camera::default();
    let config = RaymarchConfig {
        max_steps: 48,
        ..Default::default()
    };
    let mut fb = FrameBuffer::new(W, H);
    let mut rig = AvatarRig::new();
    let mut morph_tl = MorphTimeline::new(CharacterKind::Human, 2.2, 1.6);
    let mut last_tick = Instant::now();
    let mut interval = tokio::time::interval(Duration::from_millis(33));
    let mut wire = vec![0u8; 4 + W * H * 3];
    wire[0..2].copy_from_slice(&(W as u16).to_le_bytes());
    wire[2..4].copy_from_slice(&(H as u16).to_le_bytes());

    loop {
        tokio::select! {
            broadcast_res = rx.recv() => {
                if let Ok(text) = broadcast_res {
                    if sender.send(Message::Text(text.into())).await.is_err() {
                        break;
                    }
                }
            }
            _ = interval.tick() => {
                let now = Instant::now();
                let dt = (now - last_tick).as_secs_f32().clamp(0.001, 0.1);
                last_tick = now;

                let (character, expression, palette, morph, mouth_override) = {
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
                    (av.character, av.expression, av.palette, av.morph, mouth)
                };

                rig.set_expression(expression);
                if let Some(m) = mouth_override {
                    rig.set_mouth(m.openness, m.width, m.pucker);
                } else {
                    rig.clear_mouth_override();
                }
                rig.update(dt);

                if morph {
                    morph_tl.update(dt);
                    let (a, b, alpha) = morph_tl.current_pair();
                    let scene = MorphHeadScene::new(a, b, alpha, &rig);
                    render_scene_into(&scene, &mut fb, RenderMode::HalfBlock, &camera, palette, &config);
                } else {
                    let scene = SingleHeadScene::new(character, &rig);
                    render_scene_into(&scene, &mut fb, RenderMode::HalfBlock, &camera, palette, &config);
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
