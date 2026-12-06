//! Scene abstraction supporting classic characters, anime characters, plugins, and liquid morphing.

use std::sync::Arc;

use glam::{Mat3, Vec3};

use super::characters::{AvatarRig, BakedHead, CharacterKind};
use super::material::{MaterialId, MaterialProps, SdfHit};
use super::plugin::{CharacterPlugin, CharacterPose};
use super::smootherstep;

/// Thread-safe 3D SDF scene evaluated in parallel across Rayon worker threads.
pub trait Scene: Send + Sync {
    fn eval(&self, p: Vec3) -> SdfHit;

    /// Bounding sphere `(center, radius)` for fast analytical background ray culling.
    fn bounding_sphere(&self) -> (Vec3, f32) {
        (Vec3::ZERO, 2.35)
    }

    /// Optional per-scene material color override (used by anime characters and custom plugins).
    fn material_override(&self, _mat: MaterialId) -> Option<MaterialProps> {
        None
    }

    /// Optional per-scene rim light tint override.
    fn rim_override(&self) -> Option<Vec3> {
        None
    }
}

/// Single sculpted classic character snapshot ready for parallel raymarching.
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

/// Real-time liquid SDF morph snapshot interpolating two classic characters.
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

/// Scene snapshot wrapping ANY [`CharacterPlugin`] (classic, anime, Rust plugin, or JSON plugin).
#[derive(Clone)]
pub struct PluginHeadScene {
    pub plugin: Arc<dyn CharacterPlugin>,
    pub rot_inv: Mat3,
    pub offset: Vec3,
    pub scale: f32,
    pub pose: CharacterPose,
    pub use_plugin_colors: bool,
}

impl PluginHeadScene {
    pub fn new(plugin: Arc<dyn CharacterPlugin>, rig: &AvatarRig, use_plugin_colors: bool) -> Self {
        Self {
            scale: plugin.scale(),
            plugin,
            rot_inv: rig.rotation_matrix().transpose(),
            offset: rig.idle_offset,
            pose: CharacterPose::from_rig(rig),
            use_plugin_colors,
        }
    }
}

impl Scene for PluginHeadScene {
    #[inline(always)]
    fn eval(&self, world_p: Vec3) -> SdfHit {
        if self.plugin.handles_own_rotation() {
            let local_p = (world_p - self.offset) / self.scale;
            let mut hit = self.plugin.eval(local_p, &self.pose);
            hit.dist *= self.scale;
            hit
        } else {
            let local_p = (self.rot_inv * (world_p - self.offset)) / self.scale;
            let mut hit = self.plugin.eval(local_p, &self.pose);
            hit.dist *= self.scale;
            hit
        }
    }

    #[inline]
    fn material_override(&self, mat: MaterialId) -> Option<MaterialProps> {
        if !self.use_plugin_colors {
            return None;
        }
        self.plugin.colors().and_then(|c| c.material_override(mat))
    }

    #[inline]
    fn rim_override(&self) -> Option<Vec3> {
        if !self.use_plugin_colors {
            return None;
        }
        self.plugin.colors().and_then(|c| c.rim_override())
    }
}

/// Real-time liquid 3D SDF morphing between ANY two [`CharacterPlugin`]s (including anime & JSON plugins!).
#[derive(Clone)]
pub struct PluginMorphScene {
    pub plugin_a: Arc<dyn CharacterPlugin>,
    pub plugin_b: Arc<dyn CharacterPlugin>,
    pub alpha: f32,
    pub rot_inv: Mat3,
    pub offset: Vec3,
    pub pose: CharacterPose,
    pub use_plugin_colors: bool,
}

impl PluginMorphScene {
    pub fn new(
        plugin_a: Arc<dyn CharacterPlugin>,
        plugin_b: Arc<dyn CharacterPlugin>,
        alpha: f32,
        rig: &AvatarRig,
        use_plugin_colors: bool,
    ) -> Self {
        Self {
            plugin_a,
            plugin_b,
            alpha: alpha.clamp(0.0, 1.0),
            rot_inv: rig.rotation_matrix().transpose(),
            offset: rig.idle_offset,
            pose: CharacterPose::from_rig(rig),
            use_plugin_colors,
        }
    }

    #[inline(always)]
    fn eval_one(&self, plugin: &dyn CharacterPlugin, world_p: Vec3) -> SdfHit {
        let s = plugin.scale();
        let local_p = if plugin.handles_own_rotation() {
            (world_p - self.offset) / s
        } else {
            (self.rot_inv * (world_p - self.offset)) / s
        };
        let mut hit = plugin.eval(local_p, &self.pose);
        hit.dist *= s;
        hit
    }
}

impl Scene for PluginMorphScene {
    #[inline(always)]
    fn eval(&self, world_p: Vec3) -> SdfHit {
        if self.alpha <= 0.001 {
            return self.eval_one(self.plugin_a.as_ref(), world_p);
        }
        if self.alpha >= 0.999 {
            return self.eval_one(self.plugin_b.as_ref(), world_p);
        }
        let ha = self.eval_one(self.plugin_a.as_ref(), world_p);
        let hb = self.eval_one(self.plugin_b.as_ref(), world_p);
        let dist = ha.dist * (1.0 - self.alpha) + hb.dist * self.alpha;
        let mat = if self.alpha < 0.5 { ha.mat } else { hb.mat };
        SdfHit::new(dist, mat)
    }

    #[inline]
    fn material_override(&self, mat: MaterialId) -> Option<MaterialProps> {
        if !self.use_plugin_colors {
            return None;
        }
        let a = self
            .plugin_a
            .colors()
            .and_then(|c| c.material_override(mat));
        let b = self
            .plugin_b
            .colors()
            .and_then(|c| c.material_override(mat));
        match (a, b) {
            (Some(pa), Some(pb)) => Some(MaterialProps {
                base: pa.base.lerp(pb.base, self.alpha),
                spec: pa.spec + (pb.spec - pa.spec) * self.alpha,
                shininess: pa.shininess + (pb.shininess - pa.shininess) * self.alpha,
                emissive: pa.emissive + (pb.emissive - pa.emissive) * self.alpha,
            }),
            (Some(pa), None) if self.alpha < 0.5 => Some(pa),
            (None, Some(pb)) if self.alpha >= 0.5 => Some(pb),
            _ => None,
        }
    }

    #[inline]
    fn rim_override(&self) -> Option<Vec3> {
        if !self.use_plugin_colors {
            return None;
        }
        let a = self.plugin_a.colors().and_then(|c| c.rim_override());
        let b = self.plugin_b.colors().and_then(|c| c.rim_override());
        match (a, b) {
            (Some(ra), Some(rb)) => Some(ra.lerp(rb, self.alpha)),
            (Some(ra), None) if self.alpha < 0.5 => Some(ra),
            (None, Some(rb)) if self.alpha >= 0.5 => Some(rb),
            _ => None,
        }
    }
}

/// Timeline controller for continuous liquid morphing across classic [`CharacterKind`]s.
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

/// Pair of plugins and smooth morph factor `(from, to, alpha)`.
pub type PluginMorphPair = (Arc<dyn CharacterPlugin>, Arc<dyn CharacterPlugin>, f32);

/// Timeline controller for liquid morphing across ANY sequence of [`CharacterPlugin`]s
/// (e.g. an entire group like `"anime"` or a custom group!).
#[derive(Clone)]
pub struct PluginMorphTimeline {
    pub sequence: Vec<Arc<dyn CharacterPlugin>>,
    pub hold_secs: f32,
    pub morph_secs: f32,
    pub index: usize,
    pub phase_time: f32,
    pub alpha: f32,
}

impl std::fmt::Debug for PluginMorphTimeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginMorphTimeline")
            .field("len", &self.sequence.len())
            .field("index", &self.index)
            .field("alpha", &self.alpha)
            .finish()
    }
}

impl PluginMorphTimeline {
    pub fn new(
        mut sequence: Vec<Arc<dyn CharacterPlugin>>,
        start_id: Option<&str>,
        hold_secs: f32,
        morph_secs: f32,
    ) -> Self {
        if let Some(sid) = start_id
            && let Some(pos) = sequence
                .iter()
                .position(|c| c.id().eq_ignore_ascii_case(sid))
        {
            sequence.rotate_left(pos);
        }
        Self {
            sequence,
            hold_secs: hold_secs.max(0.2),
            morph_secs: morph_secs.max(0.2),
            index: 0,
            phase_time: 0.0,
            alpha: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        if self.sequence.len() <= 1 {
            self.alpha = 0.0;
            return;
        }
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

    pub fn current_pair(&self) -> Option<PluginMorphPair> {
        if self.sequence.is_empty() {
            return None;
        }
        let a = Arc::clone(&self.sequence[self.index]);
        let b = Arc::clone(&self.sequence[(self.index + 1) % self.sequence.len()]);
        Some((a, b, self.alpha))
    }

    pub fn status_label(&self) -> String {
        let Some((a, b, alpha)) = self.current_pair() else {
            return "morph: empty".to_string();
        };
        if alpha <= 0.01 {
            format!("{} [{}]", a.id(), a.group())
        } else {
            format!(
                "morph: {} -> {} ({}%)",
                a.id(),
                b.id(),
                (alpha * 100.0) as u32
            )
        }
    }
}
