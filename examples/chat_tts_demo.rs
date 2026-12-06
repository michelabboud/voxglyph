//! Complete Rust Chat / LLM + TTS Talking Avatar Demo.
//!
//! Works out of the box with a built-in local responder + offline `espeak-ng`, OR connects
//! to ANY OpenAI-compatible Chat LLM (OpenAI, Ollama, LM Studio, vLLM, Groq):
//!
//!   # 1. Zero-config local demo (no API key needed):
//!   cargo run --example chat_tts_demo
//!
//!   # 2. Connect to local Ollama (e.g. llama3.2):
//!   CHAT_API_URL=http://localhost:11434/v1/chat/completions CHAT_MODEL=llama3.2 \
//!     VOXGLYPH_CHARACTER=lucas_head cargo run --example chat_tts_demo
//!
//!   # 3. Connect to OpenAI Chat + OpenAI TTS:
//!   OPENAI_API_KEY=sk-... CHAT_MODEL=gpt-4o-mini TTS_BACKEND=openai TTS_VOICE=nova \
//!     VOXGLYPH_CHARACTER=aria_head cargo run --example chat_tts_demo

use std::io::{self, IsTerminal, Write};
use std::time::{Duration, Instant};

use anyhow::Result;
use voxglyph::prelude::*;

async fn ask_chat_llm(prompt: &str) -> String {
    let url = std::env::var("CHAT_API_URL").ok();
    let api_key = std::env::var("OPENAI_API_KEY").ok().unwrap_or_default();

    // If neither CHAT_API_URL nor OPENAI_API_KEY is configured, use an instant local responder.
    let endpoint = match url {
        Some(u) if !u.trim().is_empty() => u,
        _ if !api_key.is_empty() => "https://api.openai.com/v1/chat/completions".to_string(),
        _ => {
            return format!(
                "You said: {prompt}. Connect me to Ollama or OpenAI by setting CHAT_API_URL or OPENAI_API_KEY!"
            );
        }
    };

    let model = std::env::var("CHAT_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string());
    let client = reqwest::Client::new();
    let mut req = client.post(&endpoint).json(&serde_json::json!({
        "model": model,
        "messages": [
            { "role": "system", "content": "You are a concise, expressive 3D avatar assistant. Reply in 1-2 short spoken sentences." },
            { "role": "user", "content": prompt }
        ]
    }));
    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }

    match req.send().await {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(json) = resp.json::<serde_json::Value>().await
                && let Some(content) = json["choices"][0]["message"]["content"].as_str()
            {
                return content.trim().to_string();
            }
            "I received an unexpected response from the chat server.".to_string()
        }
        Ok(resp) => format!("Chat API returned status {}.", resp.status()),
        Err(err) => format!("Could not reach chat endpoint: {err}"),
    }
}

fn infer_expression(reply: &str) -> ExpressionKind {
    let lower = reply.to_ascii_lowercase();
    if lower.contains('!') || lower.contains("great") || lower.contains("awesome") {
        ExpressionKind::Happy
    } else if lower.contains('?') {
        ExpressionKind::Thinking
    } else if lower.contains("sorry") || lower.contains("unfortunately") {
        ExpressionKind::Sad
    } else {
        ExpressionKind::Neutral
    }
}

#[tokio::main]
async fn main() -> Result<()> {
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
        api_key: std::env::var("TTS_API_KEY")
            .ok()
            .or_else(|| std::env::var("OPENAI_API_KEY").ok()),
    };

    let mut engine = VoxGlyphEngine::builder()
        .character_id(&character_id)
        .mode(RenderMode::HalfBlock)
        .build();

    println!(
        "VoxGlyph Chat + TTS Demo (character: {character_id}, TTS: {})",
        tts_cfg.backend.name()
    );
    println!("Type a message and press Enter (type `quit` to exit).\n");

    let mut input = String::new();
    loop {
        print!("You > ");
        io::stdout().flush()?;
        input.clear();
        if io::stdin().read_line(&mut input)? == 0 {
            break;
        }
        let prompt = input.trim();
        if prompt.is_empty() {
            continue;
        }
        if matches!(prompt, "quit" | "exit" | "/quit") {
            break;
        }

        let reply = ask_chat_llm(prompt).await;
        println!("Avatar > {reply}");

        let expr = infer_expression(&reply);
        engine.set_expression(expr);

        let audio_path = synthesize(&reply, &tts_cfg).await?;
        let decoded = decode_audio_file(&audio_path)?;
        let track = LipSyncTrack::analyze(&decoded, 25.0);
        let duration = track.duration_secs;
        engine.attach_lipsync(track);

        let mut display = if io::stdout().is_terminal() {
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
                    " {character_id} ({}) | speaking: {} ",
                    expr.name(),
                    reply
                        .chars()
                        .take(cols.saturating_sub(32))
                        .collect::<String>()
                );
                disp.draw(&lines, Some(&status))?;
                if let Ok(Some(InputAction::Quit)) = TerminalDisplay::poll_action(Duration::ZERO) {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(16));
        }

        player.stop();
        drop(display);
        let _ = std::fs::remove_file(&audio_path);
    }

    Ok(())
}
