#!/usr/bin/env bash
# Quick shell recipes showing how to connect VoxGlyph to Chatbots, LLMs, and TTS engines.
set -euo pipefail

# ==============================================================================
# 1. Pipe ANY CLI chatbot / LLM directly into VoxGlyph terminal lip-sync
# ==============================================================================
# Example with echo:
#   echo "Hello! Ready to help with your Rust code." | voxglyph --character aria_head --stdin
#
# Example with local Ollama:
#   ollama run llama3.2 "Greet me in one short sentence" | voxglyph --character lucas_head --stdin
#
# Example with local Kokoro neural TTS:
#   echo "Crystal clear neural speech!" | voxglyph --character dante_head --stdin \
#     --tts-backend openai --tts-url http://localhost:8880/v1/audio/speech \
#     --tts-model kokoro --tts-voice am_adam

# ==============================================================================
# 2. Drive the Live Web Studio (`voxglyph --serve`) from ANY app via HTTP/curl
# ==============================================================================
VOXGLYPH_URL="${VOXGLYPH_URL:-http://127.0.0.1:8765}"

echo "1) Checking VoxGlyph Studio health at ${VOXGLYPH_URL}..."
curl -fsS "${VOXGLYPH_URL}/api/health" | sed 's/^/   /'
echo ""

echo "2) Switching to human head avatar 'aria_head' with 'happy' expression..."
curl -fsS -X POST "${VOXGLYPH_URL}/api/state" \
  -H "Content-Type: application/json" \
  -d '{"character":"aria_head","expression":"happy","morph":false}' | sed 's/^/   /'
echo ""

echo "3) Speaking with real-time FFT lip-sync..."
curl -fsS -X POST "${VOXGLYPH_URL}/api/speak" \
  -H "Content-Type: application/json" \
  -d '{"text":"Hello! I am connected to your chat backend through the VoxGlyph HTTP API."}' | sed 's/^/   /'
echo ""
