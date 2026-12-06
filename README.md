<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/hero-banner.jpg" alt="VoxGlyph — Real-Time 3D SDF Talking Avatars in Pure Rust" width="100%" />
</p>

<p align="center">
  <a href="https://crates.io/crates/voxglyph"><img src="https://img.shields.io/crates/v/voxglyph.svg" alt="crates.io" /></a>
  <a href="https://docs.rs/voxglyph"><img src="https://docs.rs/voxglyph/badge.svg" alt="docs.rs" /></a>
  <a href="https://github.com/michelabboud/voxglyph/actions/workflows/ci.yml"><img src="https://github.com/michelabboud/voxglyph/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <img src="https://img.shields.io/badge/Rust-1.85%2B%20(2024%20edition)-orange?logo=rust" alt="Rust 1.85+" />
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT License" />
</p>

# VoxGlyph

**VoxGlyph** is a pure-Rust **3D Signed Distance Field (SDF) talking-avatar library and CLI** built for both **embedding into other Rust projects** (TUIs, AI voice agents, games, desktop overlays, web backends) and **running standalone** in your terminal or browser.

It ships with **108 built-in 3D characters** (**24 close-up human heads** — 12 female & 12 male, **24 realistic half-body portraits** — 12 female & 12 male, **50 half-body anime characters** — 25 female & 25 male, plus **10 classic heads**), **character groups**, **Rust & zero-code JSON character plugins**, **3-point studio lighting with AO & Fresnel rim light**, **live expressions**, **liquid 3D SDF morphing**, **universal FFT lip-sync**, and **runtime-switchable TTS & STT** in a single native binary.

---

## Performance

Measured on the release binary (`voxglyph --bench`, 80×30 terminal grid):

| Render Mode | Pixel Grid | Classic Head | Close-Up Human Head | Realistic Half-Body | Anime Half-Body |
| :--- | :--- | ---: | ---: | ---: | ---: |
| **ASCII Truecolor** | `80 × 30` (2,400 rays) | **466.6 FPS** (`2.14 ms`) | **400.9 FPS** (`2.49 ms`) | **335.9 FPS** (`2.98 ms`) | **234.0 FPS** (`4.27 ms`) |
| **Half-Block HD (`▀`)** | `80 × 60` (4,800 rays) | **329.8 FPS** (`3.03 ms`) | **241.8 FPS** (`4.14 ms`) | **217.2 FPS** (`4.61 ms`) | **204.9 FPS** (`4.88 ms`) |
| **Braille Contour (`⣿`)** | `160 × 120` (19,200 rays) | **222.3 FPS** (`4.50 ms`) | **66.9 FPS** (`14.96 ms`) | **118.4 FPS** (`8.44 ms`) | **123.3 FPS** (`8.11 ms`) |

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/render-modes.png" alt="VoxGlyph ASCII vs Half-Block HD vs Braille comparison" width="100%" />
</p>

---

## 108 Sculpted 3D Characters & Groups

### Character Groups

| Group | Count | Highlights |
| :--- | ---: | :--- |
| `heads-female` | 12 | Close-up female human heads (beanies, berets, caps, afro, braids, puff-bun, glasses, headphones, silver) |
| `heads-male` | 12 | Close-up male human heads (full beards, mustache, goatee, high-top fade, bald + headphones, aviators, beanie, cap) |
| `heads` | 24 | Umbrella group combining all 24 close-up human heads |
| `realistic-female` | 12 | Anatomical half-body female portraits (exec, anchor, tech lead, doctor, podcaster, architect, vocalist, mentor) |
| `realistic-male` | 12 | Anatomical half-body male portraits with beards/stubble/glasses (CEO, founder, surgeon, professor, audio eng., pilot) |
| `realistic` | 24 | Umbrella group combining all 24 realistic human avatars (`professional` tag also available) |
| `anime-female` | 25 | Half-body female anime busts (schoolgirls, PG-13 glam idols/hostess/beach, warriors, mages, kemonomimi, sci-fi) |
| `anime-male` | 25 | Half-body male anime busts (shonen hero, samurai, shinobi, paladin, mages, mecha ace, vampire lord, banchou, butler) |
| `anime` | 50 | Umbrella group combining all 50 half-body anime characters |
| `classic` | 10 | `human`, `robot`, `cat`, `dog`, `alien`, `skull`, `monster`, `cyclops`, `fish`, `baby` |
| **Style Groups** | — | `professional`, `warriors`, `mages`, `school`, `glam`, `scifi`, `fantasy` — plus custom groups (`create_group`) & plugins |

### 12 Close-Up Female Human Heads (`--group heads-female`)

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/heads-female-gallery.png" alt="12 Close-Up Female Human Heads" width="100%" />
</p>

### 12 Close-Up Male Human Heads (`--group heads-male`)

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/heads-male-gallery.png" alt="12 Close-Up Male Human Heads" width="100%" />
</p>

### 12 Realistic Half-Body Female Avatars (`--group realistic-female`)

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/realistic-female-gallery.png" alt="12 Realistic Half-Body Female Avatars" width="100%" />
</p>

### 12 Realistic Half-Body Male Avatars (`--group realistic-male`)

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/realistic-male-gallery.png" alt="12 Realistic Half-Body Male Avatars" width="100%" />
</p>

### 25 Half-Body Female Anime Characters (`--group anime-female`)

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/anime-female-gallery.png" alt="25 Half-Body Female Anime Characters" width="100%" />
</p>

### 25 Half-Body Male Anime Characters (`--group anime-male`)

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/anime-male-gallery.png" alt="25 Half-Body Male Anime Characters" width="100%" />
</p>

### 10 Classic 3D Heads (`--group classic`)

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/characters-gallery.png" alt="10 Classic 3D SDF Characters" width="100%" />
</p>

---

## How Characters Are Built & Plugin System

Every character in VoxGlyph is a **pure mathematical 3D Signed Distance Field (SDF)** function `eval(p: Vec3, pose: &CharacterPose) -> SdfHit` — no meshes, textures, or GPU drivers required:
1. Combine smooth 3D geometric primitives (`sd_sphere`, `sd_ellipsoid`, `sd_rounded_box`, `sd_capsule`, `sd_round_cone`, `sd_torus_z`) via smooth union (`hit_smin`) and smooth subtraction (`hit_ssub`).
2. Tag each surface with a semantic `MaterialId` (`Skin`, `Hair`, `Eye`, `Pupil`, `Mouth`, `Teeth`, `Blush`, `Outfit`, `OutfitTrim`, `Accessory`, `Accent`, `Visor`) plus optional custom RGB `CharacterColors`.
3. Half-body anime characters split **head rotation** (100% of rig yaw/pitch/roll) from **torso/shoulder follow** (25% gentle breathing sway) so heads pivot naturally above the chest and shoulders.

### Option A: Zero-Code JSON Character Plugins (No Recompiling!)

Drop a `.json` file anywhere (see [examples/plugins/cyber_fox.json](examples/plugins/cyber_fox.json)) and load it via CLI, Library, or live Web UI upload (`POST /api/plugins`):

```bash
voxglyph --plugin examples/plugins/cyber_fox.json --character cyber_fox --interactive
voxglyph --plugin-dir ./my-characters --serve
```

### Option B: Compiled Rust `CharacterPlugin` Trait

Implement `voxglyph::sdf::plugin::CharacterPlugin` in any Rust crate and register it at runtime — plugins automatically get all 8 expressions, FFT lip-sync, liquid morphing, all 3 terminal renderers, RGBA export, and Web UI streaming:

```rust
use std::sync::Arc;
use glam::Vec3;
use voxglyph::prelude::*;
use voxglyph::sdf::sd_sphere;

struct MyOrbHero;

impl CharacterPlugin for MyOrbHero {
    fn id(&self) -> &str { "my_orb" }
    fn display_name(&self) -> &str { "My Orb Hero" }
    fn group(&self) -> &str { "my-plugins" }
    fn eval(&self, p: Vec3, _pose: &CharacterPose) -> SdfHit {
        SdfHit::new(sd_sphere(p, Vec3::ZERO, 0.95), MaterialId::Accent)
    }
}

let mut engine = VoxGlyphEngine::default();
engine.register_plugin(Arc::new(MyOrbHero));
engine.create_group("favorites", &["sakura_school", "shonen", "my_orb"]);
engine.set_character_id("my_orb");
```

---

## Using VoxGlyph as a Rust Library

### Feature Flags

| Feature | Default | Enables |
| :--- | :---: | :--- |
| *(core — no features)* | always | 60 built-in characters, groups, Rust & JSON plugins, Rayon raymarcher, ASCII/Half-Block/Braille/RGB24/RGBA32 encoders, `VoxGlyphEngine` |
| `audio` | yes | Pure-Rust WAV/MP3/OGG/FLAC decoding (`symphonia`), FFT lip-sync (`rustfft`), `AudioPlayer` |
| `tts` | yes | Async pluggable TTS (`espeak-ng`, OpenAI/Kokoro/Chatterbox, ElevenLabs, Piper) & STT (`web-speech`, OpenAI/Local Whisper, `whisper-cli`) |
| `terminal` | yes | Diff-buffered `crossterm` display & interactive keyboard controller |
| `server` | yes | Embeddable `axum` HTTP + WebSocket Live Studio router (`voxglyph::server::build_router`) |
| `cli` | yes | Standalone `voxglyph` CLI binary |

```toml
# Minimal core renderer + 108 characters + groups + JSON/Rust plugins:
voxglyph = { version = "0.4", default-features = false }

# Add WAV/MP3/OGG/FLAC FFT lip-sync:
voxglyph = { version = "0.4", default-features = false, features = ["audio"] }

# Add TTS + STT + embeddable Axum Live Studio:
voxglyph = "0.4"
```

### Connecting VoxGlyph to a Chat / LLM or TTS (Runnable Demos)

VoxGlyph ships with 4 complete demos showing how to connect any chatbot, LLM (Ollama, OpenAI, LM Studio, vLLM, Anthropic), or TTS engine:

#### 1. Rust Library -> Direct TTS + Live Lip-Sync ([examples/tts_lipsync_demo.rs](examples/tts_lipsync_demo.rs))
```bash
# Offline zero-API-key speech with eSpeak-NG:
cargo run --example tts_lipsync_demo -- "Hello! I am Aria speaking with real-time lip-sync."

# Or plug into local Kokoro / Chatterbox / OpenAI TTS:
TTS_BACKEND=openai TTS_URL=http://localhost:8880/v1/audio/speech TTS_MODEL=kokoro TTS_VOICE=af_bella \
  VOXGLYPH_CHARACTER=aria_head cargo run --example tts_lipsync_demo -- "Neural voice lip-sync!"
```

#### 2. Rust Interactive Chat / LLM + TTS Avatar ([examples/chat_tts_demo.rs](examples/chat_tts_demo.rs))
```bash
# Instant local demo (built-in responder + offline eSpeak-NG):
cargo run --example chat_tts_demo

# Connect to local Ollama (e.g. llama3.2):
CHAT_API_URL=http://localhost:11434/v1/chat/completions CHAT_MODEL=llama3.2 \
  VOXGLYPH_CHARACTER=lucas_head cargo run --example chat_tts_demo

# Connect to OpenAI Chat + OpenAI TTS:
OPENAI_API_KEY=sk-... CHAT_MODEL=gpt-4o-mini TTS_BACKEND=openai TTS_VOICE=nova \
  VOXGLYPH_CHARACTER=aria_head cargo run --example chat_tts_demo
```

#### 3. Python Chatbot / AI Agent -> Live Web Studio ([demos/chat_bridge.py](demos/chat_bridge.py))
Zero external Python dependencies — drives `voxglyph --serve` over HTTP (`thinking` expression while LLM generates -> matching emotion + `POST /api/speak` with live browser audio & lip-sync):
```bash
# Terminal 1: start the Live Web Studio and open http://127.0.0.1:8765/
voxglyph --serve --character aria_head --port 8765

# Terminal 2: connect Ollama, OpenAI, or run the built-in local chat demo
CHAT_API_URL=http://localhost:11434/v1/chat/completions CHAT_MODEL=llama3.2 python3 demos/chat_bridge.py
```

#### 4. Shell / `curl` / Pipe Any CLI Agent ([demos/curl_tts_chat.sh](demos/curl_tts_chat.sh))
```bash
# Pipe any CLI LLM directly into terminal lip-sync:
ollama run llama3.2 "Greet me in one short sentence" | voxglyph --character dante_head --stdin

# Or control the running Web Studio via curl:
./demos/curl_tts_chat.sh
```

### Other Library Examples

```bash
cargo run --example basic_embed --no-default-features
cargo run --example custom_scene --no-default-features
cargo run --example plugin_character --no-default-features
cargo run --example lipsync_embed --no-default-features --features audio
```

---

## Standalone CLI, TTS/STT & Live Web Studio

```bash
cargo install voxglyph
```

```bash
# Browse all 60 characters grouped by category
voxglyph --list-characters
voxglyph --list-characters --group anime-female

# Interactive terminal studio ([Tab] char, [g] group, [1-8] expr, [m] ASCII/HD/Braille, [l] morph, [q] quit)
voxglyph --interactive --group anime-female --character sakura_school
voxglyph --interactive --group warriors --morph

# Speak with pluggable TTS (espeak, openai/kokoro/chatterbox, elevenlabs, piper)
voxglyph --character kitsune_bride --speak "Hello from VoxGlyph!"
voxglyph --character shonen --tts-backend openai --tts-url http://localhost:8880/v1/audio/speech \
  --tts-model kokoro --tts-voice af_bella --speak "Running locally at 200 FPS!"

# Transcribe audio via pluggable STT (openai/faster-whisper or whisper-cli)
voxglyph --stt-backend openai --stt-url http://localhost:8000/v1/audio/transcriptions --transcribe speech.wav

# Launch Live Web Studio (character/group picker, live TTS & STT provider switcher, dictate, mic, JSON plugin upload)
voxglyph --serve --character sakura_school --port 8765
```

### Live Studio HTTP & WebSocket API

| Endpoint | Method | Description |
| :--- | :--- | :--- |
| `/` | `GET` | Embedded Live Studio Web UI (3D HD / ASCII, groups, TTS & STT switcher, Dictate, Mic, JSON Plugin uploader) |
| `/api/health` | `GET` | Version, active avatar/group, total character count, active TTS & STT backends |
| `/api/characters` | `GET` | List all characters & groups (`?group=anime-female`, `?group=warriors`, etc.) |
| `/api/plugins` | `POST` | Dynamically register external JSON character plugin(s) at runtime |
| `/api/state` | `POST` | Live-switch `character`, `group`, `expression`, `palette`, or `morph` |
| `/api/audio-config` | `GET/POST` | Inspect or live-switch TTS & STT backends, voices, models, language, and endpoint URLs |
| `/api/speak` | `POST` | Synthesize text via active TTS, compute FFT lip-sync, and broadcast |
| `/api/speak-audio` | `POST` | Upload WAV/MP3/OGG/FLAC bytes for instant FFT lip-sync |
| `/api/transcribe` | `POST` | Transcribe uploaded audio via active STT backend |
| `/ws` | `GET` | Bi-directional WebSocket (JSON control/mic + binary RGB frame stream) |

## License

MIT License — see [LICENSE](LICENSE).
