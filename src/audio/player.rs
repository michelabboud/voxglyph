//! Cross-platform non-blocking audio playback with monotonic clock tracking.
//!
//! Uses system audio utilities (`ffplay`, `pw-play`, `paplay`, `afplay`, `aplay`)
//! so `voxglyph` builds cleanly with zero C audio-driver dev headers, plus a silent
//! clock fallback when running headless or in CI.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

/// Non-blocking audio player synchronized to a monotonic wall clock.
pub struct AudioPlayer {
    child: Option<Child>,
    started_at: Instant,
    duration_secs: f32,
}

impl AudioPlayer {
    /// Start playing `path` in the background (or run in silent clock mode if `silent` is true
    /// or no audio player binary is available on the host).
    pub fn start(path: &Path, duration_secs: f32, silent: bool) -> Self {
        let child = if silent {
            None
        } else {
            spawn_system_player(path)
        };
        Self {
            child,
            started_at: Instant::now(),
            duration_secs: duration_secs.max(0.05),
        }
    }

    /// Elapsed playback position in seconds.
    pub fn position_secs(&self) -> f32 {
        self.started_at.elapsed().as_secs_f32()
    }

    /// Returns `true` while audio playback (or silent duration) is still active.
    pub fn is_playing(&mut self) -> bool {
        let elapsed = self.position_secs();
        if let Some(child) = self.child.as_mut() {
            if let Ok(Some(_)) = child.try_wait() {
                self.child = None;
                return elapsed < self.duration_secs;
            }
            return elapsed < self.duration_secs + 0.35;
        }
        elapsed < self.duration_secs
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_system_player(path: &Path) -> Option<Child> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Candidate commands in preference order.
    let mut candidates: Vec<(&str, Vec<String>)> = Vec::new();
    let p = path.to_string_lossy().into_owned();

    #[cfg(target_os = "macos")]
    candidates.push(("afplay", vec![p.clone()]));

    // ffplay supports WAV, MP3, OGG, FLAC universally.
    candidates.push((
        "ffplay",
        vec![
            "-nodisp".into(),
            "-autoexit".into(),
            "-loglevel".into(),
            "quiet".into(),
            p.clone(),
        ],
    ));

    if ext == "wav" || ext == "ogg" || ext == "flac" {
        candidates.push(("pw-play", vec![p.clone()]));
        candidates.push(("paplay", vec![p.clone()]));
    }
    if ext == "wav" {
        candidates.push(("aplay", vec!["-q".into(), p.clone()]));
    }

    for (bin, args) in candidates {
        if let Ok(child) = Command::new(bin)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            return Some(child);
        }
    }

    None
}
