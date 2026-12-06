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

It renders 10 sculpted procedural 3D heads with 3-point studio lighting, ambient occlusion, Fresnel rim lighting, live facial expressions, liquid 3D SDF morphing, universal FFT audio lip-sync, and pluggable TTS — shipping as a single **7.4 MB** native binary with zero C-library audio dependencies.

---

## Performance

Measured on the release binary (`voxglyph --bench`, 80×30 terminal grid):

| Render Mode | Pixel Grid | Rays / Frame | Frame Time | Throughput |
| :--- | :--- | ---: | ---: | ---: |
| **ASCII Truecolor** | `80 × 30` | 2,400 | `2.14 ms` | **466.6 FPS** |
| **Half-Block HD (`▀`)** | `80 × 60` | 4,800 | `3.03 ms` | **329.8 FPS** |
| **Braille Contour (`⣿`)** | `160 × 120` | 19,200 | `4.50 ms` | **222.3 FPS** |

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/render-modes.png" alt="VoxGlyph ASCII vs Half-Block HD vs Braille comparison" width="100%" />
</p>

---

## 10 Sculpted 3D Characters & 8 Live Expressions

All 10 archetypes (`human`, `robot`, `cat`, `dog`, `alien`, `skull`, `monster`, `cyclops`, `fish`, `baby`) are evaluated mathematically in 3D with live secondary motion (bobbing antenna, twitching ears, swimming fins, blinking, eye saccades) and 8 expressions (`neutral`, `happy`, `angry`, `surprised`, `sad`, `wink`, `thinking`, `excited`).

<p align="center">
  <img src="https://raw.githubusercontent.com/michelabboud/voxglyph/main/docs/images/characters-gallery.png" alt="VoxGlyph 10 Sculpted 3D Characters Gallery" width="100%" />
</p>

---

## Using VoxGlyph as a Rust Library

VoxGlyph is designed from day one to be imported by multiple Rust projects with **opt-in Cargo features**, so you never pay for dependencies you don't need.

### Feature Flags

| Feature | Default | Enables | Dependencies Added |
| :--- | :---: | :--- | :--- |
| *(core — no features)* | always | 3D SDF engine, 10 characters, morphing, Rayon raymarcher, ASCII/Half-Block/Braille/RGB24/RGBA32 encoders, `VoxGlyphEngine` | `glam`, `rayon`, `serde`, `anyhow` |
| `audio` | yes | Pure-Rust WAV/MP3/OGG/FLAC decoding (`symphonia`), FFT lip-sync (`rustfft`), `AudioPlayer` | `symphonia`, `rustfft` |
| `tts` | yes | Async pluggable TTS (`espeak-ng`, OpenAI/Kokoro/Chatterbox, ElevenLabs, Piper) | `audio`, `reqwest`, `tokio`, `tempfile`, `serde_json` |
| `terminal` | yes | Diff-buffered `crossterm` alternate-screen terminal display & keyboard controller | `crossterm` |
| `server` | yes | Embeddable `axum` HTTP + WebSocket Live Studio router (`voxglyph::server::build_router`) | `tts`, `axum`, `tower-http`, `futures-util`, `base64` |
| `cli` | yes | Standalone `voxglyph` CLI binary | `server`, `terminal`, `clap` |

### Add to `Cargo.toml`

```toml
# 1. Core 3D SDF + Rayon renderer only (ideal for Ratatui, egui, Bevy, wgpu, games, TUIs):
voxglyph = { version = "0.1", default-features = false }

# 2. Renderer + universal WAV/MP3/OGG/FLAC FFT lip-sync (no HTTP/CLI overhead):
voxglyph = { version = "0.1", default-features = false, features = ["audio"] }

# 3. Renderer + lip-sync + pluggable TTS (ideal for Rust AI voice agents):
voxglyph = { version = "0.1", default-features = false, features = ["tts"] }

# 4. Embed the Live Studio Axum router inside your own web backend:
voxglyph = { version = "0.1", default-features = false, features = ["server"] }
```

### Embed a Talking Avatar in 5 Lines of Rust

```rust
use voxglyph::prelude::*;

let mut engine = VoxGlyphEngine::builder()
    .character(CharacterKind::Robot)
    .palette(PaletteKind::Robot)
    .expression(ExpressionKind::Happy)
    .mode(RenderMode::HalfBlock)
    .build();

engine.set_mouth(0.65, 1.0, 0.2); // or attach_lipsync(track)
engine.step(0.016);

// Render to terminal ANSI (ASCII / Half-Block HD / Braille):
let ansi_frame: String = engine.render_ansi(80, 30);

// Or export raw RGBA32 with transparent background for egui / Bevy / wgpu / OBS overlays:
let rgba_pixels: Vec<u8> = engine.render_rgba(256, 256, true);
```

### Render Your Own Custom 3D SDF Geometry

Implement `voxglyph::sdf::scene::Scene` to reuse the Rayon raymarcher, studio lighting, and all 3 terminal encoders on any custom 3D SDF:

```rust
use glam::Vec3;
use voxglyph::prelude::*;
use voxglyph::sdf::{hit_smin, sd_sphere, sd_torus_z};

struct FloatingOrb;

impl Scene for FloatingOrb {
    fn eval(&self, p: Vec3) -> SdfHit {
        let core = SdfHit::new(sd_sphere(p, Vec3::ZERO, 0.72), MaterialId::Skin);
        let ring = sd_torus_z(p, Vec3::ZERO, 1.05, 0.14);
        hit_smin(core, ring, MaterialId::Accent, 0.16)
    }
}
```

### Mount the Live Web Studio Inside an Existing Axum App

```rust
use voxglyph::prelude::*;

let avatar_state = AppState::new(
    CharacterKind::Robot,
    ExpressionKind::Neutral,
    PaletteKind::Robot,
    false,
    TtsConfig::default(),
);
let app = axum::Router::new().nest("/avatar", build_router(avatar_state));
```

### Runnable Library Examples

```bash
cargo run --example basic_embed --no-default-features
cargo run --example custom_scene --no-default-features
cargo run --example lipsync_embed --no-default-features --features audio
```

---

## Using the Standalone CLI

### Install

```bash
cargo install voxglyph
```

Or build locally:

```bash
git clone https://github.com/michelabboud/voxglyph.git
cd voxglyph
cargo build --release
./target/release/voxglyph --help
```

### Terminal Studio & Liquid Morphing

```bash
# Interactive studio (Tab: character, 1-8: expression, m: ASCII/HD/Braille, c: palette, l: morph, Arrows: tilt, q: quit)
voxglyph --interactive --character robot --mode half-block

# Continuous liquid 3D SDF morphing across all 10 characters
voxglyph --morph --mode half-block

# Switch between ASCII, Half-Block HD, and Braille
voxglyph --character fish --palette ocean --mode half-block
voxglyph --character skull --palette ghost --mode braille
voxglyph --character monster --palette neon --mode ascii --cel-bands 4

# Single static frame (great for scripts, MOTD, banners)
voxglyph --static --character alien --expression happy --width 72 --height 28

# Benchmark your CPU
voxglyph --bench
```

### Real-Time TTS & Audio Lip-Sync

VoxGlyph decodes WAV, MP3, OGG, and FLAC in pure Rust (`symphonia`) and computes FFT spectral centroid + RMS loudness + zero-crossing rate (`rustfft`) to drive 3D jaw openness, lip width, and vowel pucker (`O`/`U` vs `A`/`E` vs `S`/`T`):

```bash
# Offline zero-API-key TTS via espeak-ng
voxglyph --character robot --speak "Hello! I am VoxGlyph running at 300 frames per second in Rust."

# OpenAI TTS
OPENAI_API_KEY=sk-... voxglyph --character human --tts-backend openai --tts-voice alloy \
  --speak "Welcome to VoxGlyph."

# Local OpenAI-compatible TTS (Kokoro, Chatterbox, OpenedAI-Speech)
voxglyph --character cat --tts-backend openai \
  --tts-url http://localhost:8880/v1/audio/speech --tts-model kokoro --tts-voice af_bella \
  --speak "Running 100 percent locally!"

# ElevenLabs or local Piper neural TTS
ELEVENLABS_API_KEY=... voxglyph --tts-backend elevenlabs --speak "Studio voice lip-sync."
voxglyph --tts-backend piper --tts-model ~/voices/en_US-lessac-medium.onnx --speak "Offline neural speech."

# Lip-sync directly to any existing WAV/MP3/OGG/FLAC audio file
voxglyph --character alien --speak-audio voiceover.mp3

# Pipe any LLM / chatbot stdout directly into VoxGlyph
echo "Greetings from your Rust AI assistant!" | voxglyph --character robot --stdin
```

### Live Browser Studio & HTTP/WebSocket API

```bash
voxglyph --serve --character robot --port 8765
# Open http://127.0.0.1:8765/
```

The built-in zero-dependency Web Studio streams live Rust-raymarched frames over WebSocket with 3D HD & ASCII views, TTS input, audio file upload, and live browser microphone lip-sync:

| Endpoint | Method | Description |
| :--- | :--- | :--- |
| `/` | `GET` | Embedded interactive Live Studio Web UI |
| `/api/health` | `GET` | Server version and active avatar state |
| `/api/state` | `POST` | Switch `character`, `expression`, `palette`, or `morph` live |
| `/api/speak` | `POST` | Synthesize `{"text":"..."}` via TTS, compute FFT lip-sync, and broadcast |
| `/api/speak-audio?ext=wav` | `POST` | Upload raw WAV/MP3/OGG/FLAC bytes for instant lip-sync broadcast |
| `/ws` | `GET` | Bi-directional WebSocket (JSON state/mic control + binary RGB frame stream) |

---

## Architecture

```text
voxglyph/
├── src/
│   ├── lib.rs            # Crate root & `prelude` re-exports
│   ├── engine.rs         # High-level `VoxGlyphEngine` + `VoxGlyphBuilder` facade
│   ├── main.rs           # `clap` CLI entrypoint (`cli` feature)
│   ├── sdf/
│   │   ├── mod.rs        # Branchless SIMD-friendly SDF primitives & smooth booleans
│   │   ├── material.rs   # Semantic materials & 8 studio truecolor palettes
│   │   ├── characters.rs # 10 sculpted 3D characters, 8 expressions, `AvatarRig`
│   │   └── scene.rs      # Extensible `Scene` trait, `SingleHeadScene`, `MorphHeadScene`
│   ├── render/
│   │   ├── mod.rs        # Parallel Rayon raymarcher, 4-tap normals, 3-tap AO, rim lighting
│   │   ├── canvas.rs     # ANSI encoders: ASCII, Half-Block HD (`▀`), Braille (`⣿`)
│   │   └── terminal.rs   # Diff-buffered `crossterm` display (`terminal` feature)
│   ├── audio/            # (`audio` / `tts` features)
│   │   ├── decoder.rs    # Pure-Rust WAV/MP3/OGG/FLAC decoder (`symphonia`)
│   │   ├── lipsync.rs    # FFT spectral centroid + RMS + ZCR lip-sync (`rustfft`)
│   │   ├── player.rs     # Non-blocking cross-platform playback + silent clock
│   │   └── tts.rs        # eSpeak-NG, OpenAI/Kokoro/Chatterbox, ElevenLabs, Piper
│   └── server/           # (`server` feature)
│       ├── mod.rs        # Embeddable `axum` HTTP + WebSocket studio router
│       └── web_ui.html   # Zero-dependency embedded browser studio UI
├── examples/             # Runnable library embedding examples
└── tests/integration.rs  # End-to-end tests across all feature combinations
```

---

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo clippy --lib --examples --tests --no-default-features -- -D warnings
cargo test --no-default-features
cargo test --no-default-features --features audio
cargo test --all-features
```

## License

MIT License — see [LICENSE](LICENSE).
