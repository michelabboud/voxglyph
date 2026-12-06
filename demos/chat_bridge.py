#!/usr/bin/env python3
"""Zero-dependency Python bridge: connect ANY Chatbot / LLM (Ollama, OpenAI, Anthropic,
LangChain, CrewAI) to VoxGlyph's Live Web Studio (`voxglyph --serve`).

Quick start:
  Terminal 1:
    voxglyph --serve --character aria_head --port 8765
    # Open http://127.0.0.1:8765/ in your browser

  Terminal 2 (zero-config local demo):
    python3 demos/chat_bridge.py

  Terminal 2 (connected to local Ollama):
    CHAT_API_URL=http://localhost:11434/v1/chat/completions CHAT_MODEL=llama3.2 \
      python3 demos/chat_bridge.py

  Terminal 2 (connected to OpenAI):
    OPENAI_API_KEY=sk-... CHAT_MODEL=gpt-4o-mini python3 demos/chat_bridge.py
"""

import json
import os
import sys
import urllib.error
import urllib.request

VOXGLYPH_URL = os.environ.get("VOXGLYPH_URL", "http://127.0.0.1:8765").rstrip("/")
CHAT_API_URL = os.environ.get("CHAT_API_URL", "")
CHAT_MODEL = os.environ.get("CHAT_MODEL", "gpt-4o-mini")
OPENAI_API_KEY = os.environ.get("OPENAI_API_KEY", "")


def post_json(url: str, payload: dict, headers: dict | None = None) -> dict:
    data = json.dumps(payload).encode("utf-8")
    req_headers = {"Content-Type": "application/json", **(headers or {})}
    req = urllib.request.Request(url, data=data, headers=req_headers, method="POST")
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode("utf-8"))


def set_avatar_state(character: str | None = None, expression: str | None = None) -> None:
    body = {}
    if character:
        body["character"] = character
    if expression:
        body["expression"] = expression
    post_json(f"{VOXGLYPH_URL}/api/state", body)


def speak_avatar(text: str) -> dict:
    return post_json(f"{VOXGLYPH_URL}/api/speak", {"text": text})


def ask_llm(user_message: str) -> str:
    endpoint = CHAT_API_URL or ("https://api.openai.com/v1/chat/completions" if OPENAI_API_KEY else "")
    if not endpoint:
        return f"I heard you say: {user_message}. Set CHAT_API_URL for Ollama or OPENAI_API_KEY for OpenAI!"

    headers = {"Authorization": f"Bearer {OPENAI_API_KEY}"} if OPENAI_API_KEY else {}
    res = post_json(
        endpoint,
        {
            "model": CHAT_MODEL,
            "messages": [
                {
                    "role": "system",
                    "content": "You are a friendly 3D talking avatar. Keep responses to 1-2 concise spoken sentences.",
                },
                {"role": "user", "content": user_message},
            ],
        },
        headers=headers,
    )
    return res["choices"][0]["message"]["content"].strip()


def pick_expression(reply: str) -> str:
    low = reply.lower()
    if "!" in reply or any(w in low for w in ("great", "happy", "awesome", "welcome")):
        return "happy"
    if "?" in reply:
        return "thinking"
    if any(w in low for w in ("sorry", "sad", "unfortunately")):
        return "sad"
    return "neutral"


def main() -> None:
    print(f"Connected to VoxGlyph Studio at {VOXGLYPH_URL}")
    print("Commands: /char <id> (e.g. /char dante_head), /tts <backend>, quit\n")

    while True:
        try:
            prompt = input("You > ").strip()
        except (EOFError, KeyboardInterrupt):
            print()
            break
        if not prompt or prompt in {"quit", "exit"}:
            break

        if prompt.startswith("/char "):
            cid = prompt.split(maxsplit=1)[1].strip()
            set_avatar_state(character=cid)
            print(f"[Switched avatar to '{cid}']")
            continue

        if prompt.startswith("/tts "):
            backend = prompt.split(maxsplit=1)[1].strip()
            res = post_json(f"{VOXGLYPH_URL}/api/audio-config", {"tts_backend": backend})
            print(f"[TTS switched to '{res.get('tts_backend')}']")
            continue

        # 1. Show "thinking" face while the LLM generates its reply
        set_avatar_state(expression="thinking")
        try:
            reply = ask_llm(prompt)
            print(f"Avatar > {reply}")

            # 2. Switch to matching emotion and speak with live lip-sync!
            set_avatar_state(expression=pick_expression(reply))
            meta = speak_avatar(reply)
            print(f"  [Speaking {meta.get('duration_secs', 0):.1f}s | {meta.get('frames_count', 0)} viseme frames]")
        except urllib.error.URLError as err:
            print(f"Connection error (is `voxglyph --serve` running?): {err}", file=sys.stderr)


if __name__ == "__main__":
    main()
