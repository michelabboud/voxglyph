//! Pluggable TTS synthesis backends: eSpeak-NG (offline), OpenAI / Kokoro / Chatterbox,
//! ElevenLabs, and Piper neural offline TTS.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
#[cfg(feature = "cli")]
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// Supported Text-to-Speech providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "cli", derive(ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum TtsBackendKind {
    /// Local offline `espeak-ng` / `espeak` (zero API keys required).
    #[default]
    Espeak,
    /// OpenAI `/v1/audio/speech` or any OpenAI-compatible local server (Kokoro, Chatterbox, OpenedAI).
    Openai,
    /// ElevenLabs neural TTS API.
    Elevenlabs,
    /// Local neural `piper` CLI binary.
    Piper,
}

impl TtsBackendKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Espeak => "espeak",
            Self::Openai => "openai",
            Self::Elevenlabs => "elevenlabs",
            Self::Piper => "piper",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "espeak" | "espeak-ng" => Some(Self::Espeak),
            "openai" | "kokoro" | "chatterbox" => Some(Self::Openai),
            "elevenlabs" | "eleven" => Some(Self::Elevenlabs),
            "piper" => Some(Self::Piper),
            _ => None,
        }
    }
}

/// Configuration for synthesizing speech.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsConfig {
    pub backend: TtsBackendKind,
    pub voice: Option<String>,
    pub model: Option<String>,
    pub api_url: Option<String>,
    pub api_key: Option<String>,
}

impl Default for TtsConfig {
    fn default() -> Self {
        Self {
            backend: TtsBackendKind::Espeak,
            voice: None,
            model: None,
            api_url: None,
            api_key: None,
        }
    }
}

/// Synthesize `text` to a temporary audio file and return its path.
pub async fn synthesize(text: &str, cfg: &TtsConfig) -> Result<PathBuf> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        bail!("cannot synthesize empty text");
    }

    match cfg.backend {
        TtsBackendKind::Espeak => synthesize_espeak(trimmed, cfg).await,
        TtsBackendKind::Openai => synthesize_openai(trimmed, cfg).await,
        TtsBackendKind::Elevenlabs => synthesize_elevenlabs(trimmed, cfg).await,
        TtsBackendKind::Piper => synthesize_piper(trimmed, cfg).await,
    }
}

async fn synthesize_espeak(text: &str, cfg: &TtsConfig) -> Result<PathBuf> {
    let out_path = temp_audio_path("wav")?;
    let voice = cfg.voice.as_deref().unwrap_or("en");

    for bin in ["espeak-ng", "espeak"] {
        let status = Command::new(bin)
            .args([
                "-v",
                voice,
                "-w",
                out_path.to_str().unwrap_or("out.wav"),
                text,
            ])
            .status()
            .await;

        if let Ok(st) = status {
            if st.success() {
                return Ok(out_path);
            }
            bail!("{bin} exited with status {st}");
        }
    }

    bail!("neither `espeak-ng` nor `espeak` was found in PATH")
}

async fn synthesize_openai(text: &str, cfg: &TtsConfig) -> Result<PathBuf> {
    let url = cfg
        .api_url
        .clone()
        .or_else(|| {
            std::env::var("OPENAI_BASE_URL")
                .ok()
                .map(|u| format!("{}/audio/speech", u.trim_end_matches('/')))
        })
        .unwrap_or_else(|| "https://api.openai.com/v1/audio/speech".to_string());

    let api_key = cfg
        .api_key
        .clone()
        .or_else(|| std::env::var("OPENAI_API_KEY").ok())
        .unwrap_or_default();

    if url.contains("api.openai.com") && api_key.is_empty() {
        bail!("OPENAI_API_KEY (or --tts-api-key) is required for OpenAI TTS");
    }

    let model = cfg.model.as_deref().unwrap_or("gpt-4o-mini-tts");
    let voice = cfg.voice.as_deref().unwrap_or("alloy");

    let client = reqwest::Client::new();
    let mut req = client.post(&url).json(&serde_json::json!({
        "model": model,
        "voice": voice,
        "input": text,
        "response_format": "wav",
    }));

    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }

    let resp = req
        .send()
        .await
        .with_context(|| format!("failed to reach TTS endpoint '{url}'"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        bail!("OpenAI TTS request failed ({status}): {body}");
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("audio/wav")
        .to_ascii_lowercase();
    let ext = if content_type.contains("mpeg") || content_type.contains("mp3") {
        "mp3"
    } else if content_type.contains("ogg") {
        "ogg"
    } else {
        "wav"
    };

    let bytes = resp.bytes().await.context("failed reading TTS response")?;
    let out_path = temp_audio_path(ext)?;
    tokio::fs::write(&out_path, &bytes)
        .await
        .context("failed writing synthesized audio")?;
    Ok(out_path)
}

async fn synthesize_elevenlabs(text: &str, cfg: &TtsConfig) -> Result<PathBuf> {
    let api_key = cfg
        .api_key
        .clone()
        .or_else(|| std::env::var("ELEVENLABS_API_KEY").ok())
        .context("ELEVENLABS_API_KEY (or --tts-api-key) is required for ElevenLabs TTS")?;

    let voice_id = cfg.voice.as_deref().unwrap_or("21m00Tcm4TlvDq8ikWAM"); // Rachel
    let model = cfg.model.as_deref().unwrap_or("eleven_turbo_v2_5");
    let url = cfg
        .api_url
        .clone()
        .unwrap_or_else(|| format!("https://api.elevenlabs.io/v1/text-to-speech/{voice_id}"));

    let client = reqwest::Client::new();
    let resp = client
        .post(&url)
        .header("xi-api-key", api_key)
        .header("accept", "audio/mpeg")
        .json(&serde_json::json!({
            "text": text,
            "model_id": model,
        }))
        .send()
        .await
        .with_context(|| format!("failed calling ElevenLabs endpoint '{url}'"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        bail!("ElevenLabs TTS request failed ({status}): {body}");
    }

    let bytes = resp
        .bytes()
        .await
        .context("failed reading ElevenLabs audio")?;
    let out_path = temp_audio_path("mp3")?;
    tokio::fs::write(&out_path, &bytes).await?;
    Ok(out_path)
}

async fn synthesize_piper(text: &str, cfg: &TtsConfig) -> Result<PathBuf> {
    let model = cfg
        .model
        .as_deref()
        .or(cfg.voice.as_deref())
        .context("Piper TTS requires --tts-model /path/to/voice.onnx")?;

    let out_path = temp_audio_path("wav")?;
    let mut child = Command::new("piper")
        .args([
            "--model",
            model,
            "--output_file",
            out_path.to_str().unwrap_or("piper.wav"),
        ])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .context("failed to spawn `piper` binary")?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(text.as_bytes()).await?;
        stdin.write_all(b"\n").await?;
    }

    let status = child.wait().await?;
    if !status.success() {
        bail!("piper exited with status {status}");
    }
    Ok(out_path)
}

fn temp_audio_path(ext: &str) -> Result<PathBuf> {
    let suffix = format!(".{ext}");
    let mut builder = tempfile::Builder::new();
    builder.prefix("voxglyph_tts_").suffix(&suffix);
    let file = builder
        .tempfile()
        .context("failed creating temp audio file")?;
    let (_, path) = file.keep().context("failed persisting temp audio file")?;
    Ok(path)
}
