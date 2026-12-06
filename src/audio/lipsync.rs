//! Universal FFT spectral lip-sync analyzer (`rustfft`).
//!
//! Converts any decoded audio waveform (from any TTS engine, microphone, or audio file)
//! into time-aligned mouth poses `(openness, width, pucker)` using RMS loudness,
//! FFT spectral centroid, and zero-crossing rate.

use std::f32::consts::TAU;

use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use serde::{Deserialize, Serialize};

use super::decoder::AudioBuffer;

/// Instantaneous 3D mouth shape parameters driven by audio energy and spectrum.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct MouthPose {
    /// Vertical jaw opening in `0.0..=1.0`.
    pub openness: f32,
    /// Horizontal lip spread in `0.5..=1.4`.
    pub width: f32,
    /// Lip rounding / protrusion (`O`/`U` vowels) in `0.0..=1.0`.
    pub pucker: f32,
}

/// Time-stamped lip-sync keyframe (JSON/WebSocket serializable).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct LipSyncFrame {
    pub t: f32,
    pub openness: f32,
    pub width: f32,
    pub pucker: f32,
}

/// Precomputed lip-sync animation track derived from an [`AudioBuffer`].
#[derive(Debug, Clone)]
pub struct LipSyncTrack {
    pub hop_secs: f32,
    pub duration_secs: f32,
    pub frames: Vec<LipSyncFrame>,
}

impl LipSyncTrack {
    /// Analyze an [`AudioBuffer`] at `hop_ms` resolution (default 25 ms = 40 Hz visemes).
    pub fn analyze(audio: &AudioBuffer, hop_ms: f32) -> Self {
        let sr = audio.sample_rate.max(8000) as f32;
        let hop_secs = (hop_ms.clamp(10.0, 100.0)) / 1000.0;
        let hop_samples = ((sr * hop_secs).round() as usize).max(1);
        let win_samples = (hop_samples * 2).next_power_of_two().clamp(256, 4096);
        let duration_secs = audio.duration_secs();

        if audio.samples.is_empty() {
            return Self {
                hop_secs,
                duration_secs: 0.0,
                frames: Vec::new(),
            };
        }

        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(win_samples);
        let hann: Vec<f32> = (0..win_samples)
            .map(|i| 0.5 * (1.0 - (TAU * i as f32 / (win_samples - 1) as f32).cos()))
            .collect();

        let num_frames = audio.samples.len().div_ceil(hop_samples);
        let mut raw_rms = Vec::with_capacity(num_frames);
        let mut raw_centroid = Vec::with_capacity(num_frames);
        let mut raw_zcr = Vec::with_capacity(num_frames);

        let mut fft_buf = vec![Complex::new(0.0_f32, 0.0_f32); win_samples];
        let half_bins = win_samples / 2;
        let bin_hz = sr / win_samples as f32;

        for frame_idx in 0..num_frames {
            let start = frame_idx * hop_samples;
            let mut sum_sq = 0.0_f32;
            let mut crossings = 0u32;
            let mut prev = 0.0_f32;

            for i in 0..win_samples {
                let s = audio.samples.get(start + i).copied().unwrap_or(0.0);
                sum_sq += s * s;
                if i > 0 && ((s >= 0.0) != (prev >= 0.0)) {
                    crossings += 1;
                }
                prev = s;
                fft_buf[i] = Complex::new(s * hann[i], 0.0);
            }

            let rms = (sum_sq / win_samples as f32).sqrt();
            let zcr = crossings as f32 / win_samples as f32;

            fft.process(&mut fft_buf);
            let mut weighted_freq = 0.0_f32;
            let mut mag_sum = 0.0_f32;
            for (k, c) in fft_buf.iter().enumerate().take(half_bins).skip(1) {
                let mag = c.norm();
                weighted_freq += (k as f32 * bin_hz) * mag;
                mag_sum += mag;
            }
            let centroid = if mag_sum > 1e-6 {
                weighted_freq / mag_sum
            } else {
                0.0
            };

            raw_rms.push(rms);
            raw_centroid.push(centroid);
            raw_zcr.push(zcr);
        }

        // 95th-percentile RMS normalization so quiet and loud recordings both animate expressively.
        let mut sorted_rms = raw_rms.clone();
        sorted_rms.sort_by(|a, b| a.total_cmp(b));
        let p95_idx = ((sorted_rms.len() as f32 * 0.95) as usize).min(sorted_rms.len() - 1);
        let ref_rms = sorted_rms[p95_idx].max(0.015);
        let noise_gate = (ref_rms * 0.06).max(0.004);

        let mut frames = Vec::with_capacity(num_frames);
        let mut sm_open = 0.0_f32;
        let mut sm_width = 1.0_f32;
        let mut sm_pucker = 0.0_f32;

        for i in 0..num_frames {
            let rms = raw_rms[i];
            let centroid = raw_centroid[i];
            let zcr = raw_zcr[i];

            let (target_open, target_width, target_pucker) = if rms <= noise_gate {
                (0.0, 1.0, 0.0)
            } else {
                let energy = ((rms - noise_gate) / (ref_rms - noise_gate).max(1e-4))
                    .clamp(0.0, 1.25)
                    .powf(0.72)
                    .clamp(0.0, 1.0);

                // Spectral bands roughly distinguish rounded vowels (O/U), open vowels (A/E),
                // and bright sibilants / fricatives (S/T/F/EE).
                let low_vowel = (1.0 - ((centroid - 350.0) / 900.0).clamp(0.0, 1.0)) * energy;
                let sibilant = (((centroid - 1900.0) / 2200.0).clamp(0.0, 1.0)
                    + ((zcr - 0.14) * 3.0).clamp(0.0, 1.0) * 0.5)
                    .clamp(0.0, 1.0);

                let open = (energy * (1.0 - 0.52 * sibilant)).clamp(0.0, 1.0);
                let width = (1.0 + 0.34 * sibilant * energy - 0.36 * low_vowel).clamp(0.55, 1.38);
                let pucker = (low_vowel * (1.0 - sibilant) * 0.92).clamp(0.0, 1.0);
                (open, width, pucker)
            };

            // Asymmetric smoothing: snap open quickly on syllables, relax smoothly on closure.
            let alpha_open = if target_open > sm_open { 0.68 } else { 0.34 };
            sm_open += (target_open - sm_open) * alpha_open;
            sm_width += (target_width - sm_width) * 0.42;
            sm_pucker += (target_pucker - sm_pucker) * 0.45;

            frames.push(LipSyncFrame {
                t: i as f32 * hop_secs,
                openness: sm_open,
                width: sm_width,
                pucker: sm_pucker,
            });
        }

        Self {
            hop_secs,
            duration_secs,
            frames,
        }
    }

    /// Sample smoothly interpolated [`MouthPose`] at playback time `t` seconds.
    pub fn sample(&self, t: f32) -> MouthPose {
        if self.frames.is_empty() || t < 0.0 || t > self.duration_secs + self.hop_secs {
            return MouthPose {
                openness: 0.0,
                width: 1.0,
                pucker: 0.0,
            };
        }

        let pos = (t / self.hop_secs).max(0.0);
        let idx = (pos.floor() as usize).min(self.frames.len() - 1);
        let next_idx = (idx + 1).min(self.frames.len() - 1);
        let frac = (pos - idx as f32).clamp(0.0, 1.0);

        let a = self.frames[idx];
        let b = self.frames[next_idx];

        MouthPose {
            openness: a.openness + (b.openness - a.openness) * frac,
            width: a.width + (b.width - a.width) * frac,
            pucker: a.pucker + (b.pucker - a.pucker) * frac,
        }
    }
}
