//! Pluggable Speech-to-Text (STT) backends: OpenAI Whisper / local Faster-Whisper /
//! Speaches / Groq Whisper API, offline `whisper-cli`, and browser Web Speech API.

use std::path::Path;

use anyhow::{Context, Result, bail};
#[cfg(feature = "cli")]
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use tokio::process::Command;

/// Supported Speech-to-Text providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "cli", derive(ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum SttBackendKind {
    /// Browser-native Web Speech API (zero setup in the Live Web Studio).
    #[default]
    WebSpeech,
    /// OpenAI `/v1/audio/transcriptions` or any OpenAI-compatible local Whisper server
    /// (Faster-Whisper, Speaches, whisper.cpp server, Groq Whisper).
    Openai,
    /// Local offline `whisper-cli` / `whisper` binary.
    WhisperCli,
}

impl SttBackendKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::WebSpeech => "web-speech",
            Self::Openai => "openai",
            Self::WhisperCli => "whisper-cli",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "web-speech" | "webspeech" | "browser" => Some(Self::WebSpeech),
            "openai" | "whisper" | "faster-whisper" | "groq" => Some(Self::Openai),
            "whisper-cli" | "whisper.cpp" | "local" => Some(Self::WhisperCli),
            _ => None,
        }
    }
}

/// Configuration for transcribing speech audio into text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttConfig {
    pub backend: SttBackendKind,
    pub model: Option<String>,
    pub language: Option<String>,
    pub api_url: Option<String>,
    pub api_key: Option<String>,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            backend: SttBackendKind::WebSpeech,
            model: None,
            language: Some("en".to_string()),
            api_url: None,
            api_key: None,
        }
    }
}

/// Transcribe an audio file on disk using the configured [`SttConfig`].
pub async fn transcribe(audio_path: &Path, cfg: &SttConfig) -> Result<String> {
    match cfg.backend {
        SttBackendKind::WebSpeech => {
            bail!(
                "STT backend is set to `web-speech` (browser-side). Switch to `openai` (Whisper / local Faster-Whisper) or `whisper-cli` for server-side file transcription."
            )
        }
        SttBackendKind::Openai => {
            let bytes = tokio::fs::read(audio_path)
                .await
                .with_context(|| format!("failed reading audio file '{}'", audio_path.display()))?;
            let ext = audio_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("wav");
            transcribe_openai_bytes(&bytes, ext, cfg).await
        }
        SttBackendKind::WhisperCli => transcribe_whisper_cli(audio_path, cfg).await,
    }
}

/// Transcribe raw audio bytes in memory (e.g. uploaded from a browser `MediaRecorder`).
pub async fn transcribe_bytes(bytes: &[u8], ext: &str, cfg: &SttConfig) -> Result<String> {
    if bytes.is_empty() {
        bail!("cannot transcribe empty audio payload");
    }

    match cfg.backend {
        SttBackendKind::WebSpeech => {
            bail!(
                "STT backend is set to `web-speech` (runs directly in the browser). Switch to `openai` or `whisper-cli` for server-side transcription."
            )
        }
        SttBackendKind::Openai => transcribe_openai_bytes(bytes, ext, cfg).await,
        SttBackendKind::WhisperCli => {
            let suffix = format!(".{}", ext.trim_start_matches('.'));
            let file = tempfile::Builder::new()
                .prefix("voxglyph_stt_")
                .suffix(&suffix)
                .tempfile()
                .context("failed creating temp STT audio file")?;
            let (_, path) = file
                .keep()
                .context("failed persisting temp STT audio file")?;
            tokio::fs::write(&path, bytes).await?;
            let res = transcribe_whisper_cli(&path, cfg).await;
            let _ = tokio::fs::remove_file(&path).await;
            res
        }
    }
}

async fn transcribe_openai_bytes(bytes: &[u8], ext: &str, cfg: &SttConfig) -> Result<String> {
    let url = cfg
        .api_url
        .clone()
        .or_else(|| {
            std::env::var("OPENAI_BASE_URL")
                .ok()
                .map(|u| format!("{}/audio/transcriptions", u.trim_end_matches('/')))
        })
        .unwrap_or_else(|| "https://api.openai.com/v1/audio/transcriptions".to_string());

    let api_key = cfg
        .api_key
        .clone()
        .or_else(|| std::env::var("OPENAI_API_KEY").ok())
        .unwrap_or_default();

    if url.contains("api.openai.com") && api_key.is_empty() {
        bail!("OPENAI_API_KEY (or --stt-api-key) is required for OpenAI Whisper STT");
    }

    let model = cfg.model.as_deref().unwrap_or("whisper-1").to_string();
    let filename = format!("audio.{}", ext.trim_start_matches('.'));
    let part = reqwest::multipart::Part::bytes(bytes.to_vec()).file_name(filename);
    let mut form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("model", model);

    if let Some(lang) = &cfg.language
        && !lang.trim().is_empty()
    {
        form = form.text("language", lang.trim().to_string());
    }

    let client = reqwest::Client::new();
    let mut req = client.post(&url).multipart(form);
    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }

    let resp = req
        .send()
        .await
        .with_context(|| format!("failed to reach STT endpoint '{url}'"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        bail!("STT transcription request failed ({status}): {body}");
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .context("failed parsing STT JSON response")?;
    let text = json["text"].as_str().unwrap_or("").trim().to_string();
    Ok(text)
}

async fn transcribe_whisper_cli(audio_path: &Path, cfg: &SttConfig) -> Result<String> {
    let model = cfg.model.as_deref().unwrap_or("base.en");
    let path_str = audio_path.to_str().context("invalid audio path")?;

    // Try `whisper-cli` (whisper.cpp) first, then Python `whisper`.
    for bin in ["whisper-cli", "whisper"] {
        let mut cmd = Command::new(bin);
        if bin == "whisper-cli" {
            cmd.args(["-m", model, "-f", path_str, "--no-timestamps"]);
        } else {
            cmd.args([path_str, "--model", model, "--output_format", "txt"]);
        }
        if let Some(lang) = &cfg.language
            && !lang.trim().is_empty()
        {
            cmd.args(["-l", lang.trim()]);
        }

        if let Ok(output) = cmd.output().await {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Ok(text);
            }
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("{bin} failed: {stderr}");
        }
    }

    bail!("neither `whisper-cli` (whisper.cpp) nor `whisper` was found in PATH")
}
