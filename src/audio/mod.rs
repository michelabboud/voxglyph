//! Pure-Rust audio decoding, FFT lip-sync analysis, playback, and pluggable TTS.

pub mod decoder;
pub mod lipsync;
pub mod player;

#[cfg(feature = "tts")]
pub mod tts;

pub use decoder::{AudioBuffer, decode_audio_bytes, decode_audio_file};
pub use lipsync::{LipSyncFrame, LipSyncTrack, MouthPose};
pub use player::AudioPlayer;

#[cfg(feature = "tts")]
pub use tts::{TtsBackendKind, TtsConfig, synthesize};
