//! **VoxGlyph** — Reusable pure-Rust 3D SDF talking-avatar library & CLI.
//!
//! # Quick Library Usage
//!
//! Add `voxglyph` to your `Cargo.toml`:
//!
//! ```toml
//! # Core 3D SDF + Rayon renderer only (zero async/HTTP/CLI overhead):
//! voxglyph = { version = "0.4", default-features = false }
//!
//! # Or opt into audio lip-sync, TTS/STT, terminal UI, or embeddable Axum server:
//! voxglyph = { version = "0.4", default-features = false, features = ["audio", "tts"] }
//! ```
//!
//! Render a talking 3D avatar in 5 lines of Rust:
//!
//! ```rust
//! use voxglyph::prelude::*;
//!
//! let mut engine = VoxGlyphEngine::builder()
//!     .character(CharacterKind::Robot)
//!     .expression(ExpressionKind::Happy)
//!     .mode(RenderMode::HalfBlock)
//!     .build();
//!
//! engine.set_mouth(0.65, 1.0, 0.2);
//! engine.step(0.016);
//! let ansi_frame: String = engine.render_ansi(60, 24);
//! let rgba_pixels: Vec<u8> = engine.render_rgba(128, 128, true);
//! assert!(!ansi_frame.is_empty());
//! assert_eq!(rgba_pixels.len(), 128 * 128 * 4);
//! ```
//!
//! # Cargo Features
//! - `default`: enables `audio`, `tts`, `terminal`, `server`, and `cli`.
//! - `audio`: pure-Rust WAV/MP3/OGG/FLAC decoding (`symphonia`), FFT lip-sync (`rustfft`), and audio playback.
//! - `tts`: async TTS synthesis (`espeak-ng`, OpenAI/Kokoro/Chatterbox, ElevenLabs, Piper).
//! - `terminal`: diff-buffered `crossterm` terminal display & keyboard input.
//! - `server`: embeddable `axum` HTTP + WebSocket Live Studio router (`server::build_router`).
//! - `cli`: builds the standalone `voxglyph` CLI binary.

pub mod engine;
pub mod render;
pub mod sdf;

#[cfg(feature = "audio")]
pub mod audio;

#[cfg(feature = "server")]
pub mod server;

pub use engine::{VoxGlyphBuilder, VoxGlyphEngine};

/// Convenient re-exports for downstream projects embedding VoxGlyph.
pub mod prelude {
    pub use crate::engine::{VoxGlyphBuilder, VoxGlyphEngine};
    pub use crate::render::canvas::{encode_frame, encode_lines, encode_plain_ascii};
    pub use crate::render::{
        Camera, FrameBuffer, Pixel, RaymarchConfig, RenderMode, render_scene, render_scene_into,
    };
    pub use crate::sdf::anime::{
        AccessoryStyle, AnimeCharacter, BodyType, HairStyle, OutfitStyle, builtin_anime_characters,
        builtin_female_anime, builtin_male_anime,
    };
    pub use crate::sdf::characters::{AvatarRig, CharacterKind, ExpressionKind, ExpressionParams};
    pub use crate::sdf::heads::{
        HeadAccessory, HeadFacialHair, HeadGender, HeadHair, HeadwearStyle, HumanHeadAvatar,
        builtin_female_heads, builtin_human_heads, builtin_male_heads,
    };
    pub use crate::sdf::material::{
        CharacterColors, MaterialId, MaterialProps, PaletteKind, SdfHit,
    };
    pub use crate::sdf::plugin::{
        CharacterMetadata, CharacterPlugin, CharacterPose, CharacterRegistry, CharacterSpec,
        JsonCharacterPlugin, SdfBoolOp, SdfPartSpec, SdfShapeSpec,
    };
    pub use crate::sdf::realistic::{
        BeardStyle, HumanBuild, RealAccessory, RealHair, RealOutfit, RealisticCharacter,
        builtin_realistic_characters, builtin_realistic_female, builtin_realistic_male,
    };
    pub use crate::sdf::scene::{
        MorphHeadScene, MorphTimeline, PluginHeadScene, PluginMorphScene, PluginMorphTimeline,
        Scene, SingleHeadScene,
    };

    #[cfg(feature = "audio")]
    pub use crate::audio::decoder::{AudioBuffer, decode_audio_bytes, decode_audio_file};
    #[cfg(feature = "audio")]
    pub use crate::audio::lipsync::{LipSyncFrame, LipSyncTrack, MouthPose};
    #[cfg(feature = "audio")]
    pub use crate::audio::player::AudioPlayer;

    #[cfg(feature = "tts")]
    pub use crate::audio::stt::{SttBackendKind, SttConfig, transcribe, transcribe_bytes};
    #[cfg(feature = "tts")]
    pub use crate::audio::tts::{TtsBackendKind, TtsConfig, synthesize};

    #[cfg(feature = "terminal")]
    pub use crate::render::terminal::{InputAction, TerminalDisplay};

    #[cfg(feature = "server")]
    pub use crate::server::{AppState, build_router, serve};
}
