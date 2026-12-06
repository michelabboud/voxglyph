//! Pure-Rust audio file & buffer decoding (WAV, MP3, OGG, FLAC) via `symphonia`.

use std::fs::File;
use std::io::{Cursor, ErrorKind};
use std::path::Path;

use anyhow::{Context, Result, bail};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Decoded mono floating-point audio buffer (`samples` in `-1.0..=1.0`).
#[derive(Debug, Clone)]
pub struct AudioBuffer {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

impl AudioBuffer {
    pub fn duration_secs(&self) -> f32 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.samples.len() as f32 / self.sample_rate as f32
        }
    }
}

/// Decode an audio file on disk into a mono `f32` [`AudioBuffer`].
pub fn decode_audio_file(path: &Path) -> Result<AudioBuffer> {
    let file = File::open(path)
        .with_context(|| format!("failed to open audio file '{}'", path.display()))?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    decode_media_source(Box::new(file), hint)
}

/// Decode audio bytes in memory (optionally with an extension hint such as `"wav"` or `"mp3"`).
pub fn decode_audio_bytes(bytes: Vec<u8>, ext_hint: Option<&str>) -> Result<AudioBuffer> {
    let mut hint = Hint::new();
    if let Some(ext) = ext_hint {
        hint.with_extension(ext.trim_start_matches('.'));
    }
    decode_media_source(Box::new(Cursor::new(bytes)), hint)
}

fn decode_media_source(source: Box<dyn MediaSource>, hint: Hint) -> Result<AudioBuffer> {
    let mss = MediaSourceStream::new(source, Default::default());
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .context("unsupported or unreadable audio format")?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .context("no supported audio track found")?;

    let track_id = track.id;
    let sample_rate = track
        .codec_params
        .sample_rate
        .context("audio track missing sample rate")?;

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .context("failed to initialize audio decoder")?;

    let mut mono_samples: Vec<f32> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(pkt) => pkt,
            Err(SymphoniaError::IoError(err)) if err.kind() == ErrorKind::UnexpectedEof => break,
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(err) => return Err(err).context("error reading audio packet"),
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::IoError(err)) if err.kind() == ErrorKind::UnexpectedEof => break,
            Err(err) => return Err(err).context("error decoding audio packet"),
        };

        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let capacity = decoded.capacity() as u64;

        let buf = sample_buf.get_or_insert_with(|| SampleBuffer::<f32>::new(capacity, spec));
        if buf.len() < decoded.frames() * channels {
            *buf = SampleBuffer::<f32>::new(capacity, spec);
        }
        buf.copy_interleaved_ref(decoded);

        let interleaved = buf.samples();
        if channels == 1 {
            mono_samples.extend_from_slice(interleaved);
        } else {
            let inv_ch = 1.0 / channels as f32;
            for frame in interleaved.chunks_exact(channels) {
                let sum: f32 = frame.iter().copied().sum();
                mono_samples.push(sum * inv_ch);
            }
        }
    }

    if mono_samples.is_empty() {
        bail!("decoded audio buffer is empty");
    }

    Ok(AudioBuffer {
        samples: mono_samples,
        sample_rate,
    })
}
