//! Scene abstraction supporting single characters and real-time liquid SDF morphing.

use glam::Vec3;

use super::characters::{AvatarRig, BakedHead, CharacterKind};
use super::material::SdfHit;
use super::smootherstep;

/// Thread-safe 3D SDF scene evaluated in parallel across Rayon worker threads.
pub trait Scene: Send + Sync {
    fn eval(&self, p: Vec3) -> SdfHit;

    /// Bounding sphere `(center, radius)` for fast analytical background ray culling.
    fn bounding_sphere(&self) -> (Vec3, f32) {
        (Vec3::ZERO, 2.25)
    }
}

/// Single sculpted character snapshot ready for parallel raymarching.
#[derive(Debug, Clone, Copy)]
pub struct SingleHeadScene {
    pub head: BakedHead,
}

impl SingleHeadScene {
    pub fn new(kind: CharacterKind, rig: &AvatarRig) -> Self {
        Self {
            head: BakedHead::from_rig(kind, rig),
        }
    }
}

impl Scene for SingleHeadScene {
    #[inline(always)]
    fn eval(&self, p: Vec3) -> SdfHit {
        self.head.eval(p)
    }
}

/// Real-time liquid SDF morph snapshot interpolating two characters.
#[derive(Debug, Clone, Copy)]
pub struct MorphHeadScene {
    pub head_a: BakedHead,
    pub head_b: BakedHead,
    pub alpha: f32,
}

impl MorphHeadScene {
    pub fn new(a: CharacterKind, b: CharacterKind, alpha: f32, rig: &AvatarRig) -> Self {
        Self {
            head_a: BakedHead::from_rig(a, rig),
            head_b: BakedHead::from_rig(b, rig),
            alpha: alpha.clamp(0.0, 1.0),
        }
    }
}

impl Scene for MorphHeadScene {
    #[inline(always)]
    fn eval(&self, p: Vec3) -> SdfHit {
        if self.alpha <= 0.001 {
            return self.head_a.eval(p);
        }
        if self.alpha >= 0.999 {
            return self.head_b.eval(p);
        }
        let ha = self.head_a.eval(p);
        let hb = self.head_b.eval(p);
        let dist = ha.dist * (1.0 - self.alpha) + hb.dist * self.alpha;
        let mat = if self.alpha < 0.5 { ha.mat } else { hb.mat };
        SdfHit::new(dist, mat)
    }
}

/// Timeline controller for continuous liquid morphing across a character sequence.
#[derive(Debug, Clone)]
pub struct MorphTimeline {
    pub sequence: Vec<CharacterKind>,
    pub hold_secs: f32,
    pub morph_secs: f32,
    pub index: usize,
    pub phase_time: f32,
    pub alpha: f32,
}

impl MorphTimeline {
    pub fn new(start: CharacterKind, hold_secs: f32, morph_secs: f32) -> Self {
        let mut seq = vec![start];
        for &c in CharacterKind::ALL {
            if c != start {
                seq.push(c);
            }
        }
        Self {
            sequence: seq,
            hold_secs: hold_secs.max(0.2),
            morph_secs: morph_secs.max(0.2),
            index: 0,
            phase_time: 0.0,
            alpha: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.phase_time += dt;
        let cycle = self.hold_secs + self.morph_secs;
        if self.phase_time >= cycle {
            self.phase_time -= cycle;
            self.index = (self.index + 1) % self.sequence.len();
        }
        self.alpha = if self.phase_time <= self.hold_secs {
            0.0
        } else {
            smootherstep((self.phase_time - self.hold_secs) / self.morph_secs)
        };
    }

    pub fn current_pair(&self) -> (CharacterKind, CharacterKind, f32) {
        let a = self.sequence[self.index];
        let b = self.sequence[(self.index + 1) % self.sequence.len()];
        (a, b, self.alpha)
    }

    pub fn status_label(&self) -> String {
        let (a, b, alpha) = self.current_pair();
        if alpha <= 0.01 {
            format!("character: {}", a.name())
        } else {
            format!(
                "morph: {} -> {} ({}%)",
                a.name(),
                b.name(),
                (alpha * 100.0) as u32
            )
        }
    }
}
