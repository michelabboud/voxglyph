//! 10 sculpted 3D SDF characters, facial expressions, and live secondary motion.

#[cfg(feature = "cli")]
use clap::ValueEnum;
use glam::{Mat3, Vec3};
use serde::{Deserialize, Serialize};

use super::material::{MaterialId, PaletteKind, SdfHit};
use super::{
    ellipsoid_surface_z, hit_smin, hit_ssub, sd_capsule, sd_ellipsoid, sd_round_cone,
    sd_rounded_box, sd_sphere, sd_torus_z, smin, ssub,
};

/// Available 3D sculpted character archetypes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "cli", derive(ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum CharacterKind {
    #[default]
    Human,
    Robot,
    Cat,
    Dog,
    Alien,
    Skull,
    Monster,
    Cyclops,
    Fish,
    Baby,
}

impl CharacterKind {
    pub const ALL: &'static [CharacterKind] = &[
        CharacterKind::Human,
        CharacterKind::Robot,
        CharacterKind::Cat,
        CharacterKind::Dog,
        CharacterKind::Alien,
        CharacterKind::Skull,
        CharacterKind::Monster,
        CharacterKind::Cyclops,
        CharacterKind::Fish,
        CharacterKind::Baby,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Robot => "robot",
            Self::Cat => "cat",
            Self::Dog => "dog",
            Self::Alien => "alien",
            Self::Skull => "skull",
            Self::Monster => "monster",
            Self::Cyclops => "cyclops",
            Self::Fish => "fish",
            Self::Baby => "baby",
        }
    }

    pub fn default_palette(self) -> PaletteKind {
        match self {
            Self::Human | Self::Dog | Self::Baby => PaletteKind::Studio,
            Self::Robot => PaletteKind::Robot,
            Self::Cat => PaletteKind::Sunset,
            Self::Alien => PaletteKind::Alien,
            Self::Skull => PaletteKind::Ghost,
            Self::Monster => PaletteKind::Neon,
            Self::Cyclops => PaletteKind::Studio,
            Self::Fish => PaletteKind::Ocean,
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "human" | "default" => Some(Self::Human),
            "robot" | "bot" => Some(Self::Robot),
            "cat" => Some(Self::Cat),
            "dog" => Some(Self::Dog),
            "alien" => Some(Self::Alien),
            "skull" => Some(Self::Skull),
            "monster" => Some(Self::Monster),
            "cyclops" => Some(Self::Cyclops),
            "fish" => Some(Self::Fish),
            "baby" => Some(Self::Baby),
            _ => None,
        }
    }
}

/// Facial expression presets that deform the 3D SDF directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "cli", derive(ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum ExpressionKind {
    #[default]
    Neutral,
    Happy,
    Angry,
    Surprised,
    Sad,
    Wink,
    Thinking,
    Excited,
}

impl ExpressionKind {
    pub const ALL: &'static [ExpressionKind] = &[
        ExpressionKind::Neutral,
        ExpressionKind::Happy,
        ExpressionKind::Angry,
        ExpressionKind::Surprised,
        ExpressionKind::Sad,
        ExpressionKind::Wink,
        ExpressionKind::Thinking,
        ExpressionKind::Excited,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Happy => "happy",
            Self::Angry => "angry",
            Self::Surprised => "surprised",
            Self::Sad => "sad",
            Self::Wink => "wink",
            Self::Thinking => "thinking",
            Self::Excited => "excited",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "neutral" => Some(Self::Neutral),
            "happy" => Some(Self::Happy),
            "angry" => Some(Self::Angry),
            "surprised" => Some(Self::Surprised),
            "sad" => Some(Self::Sad),
            "wink" => Some(Self::Wink),
            "thinking" => Some(Self::Thinking),
            "excited" => Some(Self::Excited),
            _ => None,
        }
    }

    pub fn params(self) -> ExpressionParams {
        match self {
            Self::Neutral => ExpressionParams::default(),
            Self::Happy => ExpressionParams {
                eyebrow_raise: 0.35,
                smile: 0.90,
                mouth_open: 0.14,
                mouth_width_mod: 0.25,
                squint: 0.15,
                ..Default::default()
            },
            Self::Angry => ExpressionParams {
                eyebrow_raise: -0.90,
                smile: -0.45,
                mouth_open: 0.12,
                squint: 0.35,
                tilt: Vec3::new(-0.10, 0.0, 0.0),
                ..Default::default()
            },
            Self::Surprised => ExpressionParams {
                eyebrow_raise: 0.95,
                mouth_open: 0.65,
                mouth_width_mod: -0.15,
                tilt: Vec3::new(-0.12, 0.0, 0.0),
                ..Default::default()
            },
            Self::Sad => ExpressionParams {
                eyebrow_raise: -0.45,
                smile: -0.65,
                mouth_open: 0.03,
                eye_look: glam::Vec2::new(0.0, -0.35),
                tilt: Vec3::new(0.14, 0.0, 0.0),
                ..Default::default()
            },
            Self::Wink => ExpressionParams {
                eyebrow_raise: 0.20,
                eyebrow_asym: 0.45,
                smile: 0.65,
                eye_asym: 1.0,
                tilt: Vec3::new(0.0, 0.0, 0.10),
                ..Default::default()
            },
            Self::Thinking => ExpressionParams {
                eyebrow_raise: 0.25,
                eyebrow_asym: -0.55,
                mouth_open: 0.03,
                pucker: 0.25,
                eye_look: glam::Vec2::new(-0.45, 0.50),
                tilt: Vec3::new(0.0, -0.16, 0.14),
                ..Default::default()
            },
            Self::Excited => ExpressionParams {
                eyebrow_raise: 0.75,
                smile: 1.0,
                mouth_open: 0.42,
                mouth_width_mod: 0.30,
                tilt: Vec3::new(-0.08, 0.0, 0.0),
                ..Default::default()
            },
        }
    }
}

/// Interpolatable facial expression targets.
#[derive(Debug, Clone, Copy)]
pub struct ExpressionParams {
    pub eyebrow_raise: f32,
    pub eyebrow_asym: f32,
    pub smile: f32,
    pub mouth_open: f32,
    pub mouth_width_mod: f32,
    pub pucker: f32,
    pub eye_asym: f32,
    pub squint: f32,
    pub eye_look: glam::Vec2,
    pub tilt: Vec3,
}

impl Default for ExpressionParams {
    fn default() -> Self {
        Self {
            eyebrow_raise: 0.0,
            eyebrow_asym: 0.0,
            smile: 0.0,
            mouth_open: 0.05,
            mouth_width_mod: 0.0,
            pucker: 0.0,
            eye_asym: 0.0,
            squint: 0.0,
            eye_look: glam::Vec2::ZERO,
            tilt: Vec3::ZERO,
        }
    }
}

impl ExpressionParams {
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self {
            eyebrow_raise: l(self.eyebrow_raise, other.eyebrow_raise),
            eyebrow_asym: l(self.eyebrow_asym, other.eyebrow_asym),
            smile: l(self.smile, other.smile),
            mouth_open: l(self.mouth_open, other.mouth_open),
            mouth_width_mod: l(self.mouth_width_mod, other.mouth_width_mod),
            pucker: l(self.pucker, other.pucker),
            eye_asym: l(self.eye_asym, other.eye_asym),
            squint: l(self.squint, other.squint),
            eye_look: self.eye_look.lerp(other.eye_look, t),
            tilt: self.tilt.lerp(other.tilt, t),
        }
    }
}

/// Live animated rig state shared across any character or morph.
#[derive(Debug, Clone)]
pub struct AvatarRig {
    pub time: f32,
    pub idle_enabled: bool,
    pub expr_current: ExpressionParams,
    pub expr_target: ExpressionParams,
    pub expr_kind: ExpressionKind,
    pub mouth_override: Option<(f32, f32, f32)>, // (openness, width, pucker)
    pub manual_tilt: Option<Vec3>,
    pub blink: f32,
    pub idle_sway: Vec3,
    pub idle_offset: Vec3,
    pub idle_look: glam::Vec2,
}

impl Default for AvatarRig {
    fn default() -> Self {
        Self {
            time: 0.0,
            idle_enabled: true,
            expr_current: ExpressionParams::default(),
            expr_target: ExpressionParams::default(),
            expr_kind: ExpressionKind::Neutral,
            mouth_override: None,
            manual_tilt: None,
            blink: 0.0,
            idle_sway: Vec3::ZERO,
            idle_offset: Vec3::ZERO,
            idle_look: glam::Vec2::ZERO,
        }
    }
}

impl AvatarRig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn nudge_tilt(&mut self, dyaw: f32, dpitch: f32) {
        let mut t = self.manual_tilt.unwrap_or(Vec3::ZERO);
        t.y = (t.y + dyaw).clamp(-0.9, 0.9);
        t.x = (t.x + dpitch).clamp(-0.6, 0.6);
        self.manual_tilt = Some(t);
    }

    pub fn reset_tilt(&mut self) {
        self.manual_tilt = None;
    }

    pub fn set_expression(&mut self, kind: ExpressionKind) {
        self.expr_kind = kind;
        self.expr_target = kind.params();
    }

    pub fn set_expression_instant(&mut self, kind: ExpressionKind) {
        self.expr_kind = kind;
        self.expr_target = kind.params();
        self.expr_current = self.expr_target;
    }

    pub fn set_mouth(&mut self, openness: f32, width: f32, pucker: f32) {
        self.mouth_override = Some((
            openness.clamp(0.0, 1.0),
            width.clamp(0.1, 1.0),
            pucker.clamp(0.0, 1.0),
        ));
    }

    pub fn clear_mouth_override(&mut self) {
        self.mouth_override = None;
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;

        // Smooth exponential expression blending
        let alpha = 1.0 - (-dt * 7.5).exp();
        self.expr_current = self.expr_current.lerp(self.expr_target, alpha);

        if self.idle_enabled {
            let t = self.time;
            self.idle_offset = Vec3::new(
                (t * 0.55).sin() * 0.015,
                (t * 1.25).sin() * 0.032 + (t * 2.5).sin() * 0.008,
                (t * 0.40).sin() * 0.012,
            );
            self.idle_sway = Vec3::new(
                (t * 0.65).sin() * 0.075 + (t * 1.45).sin() * 0.02,
                (t * 0.52).sin() * 0.25 + (t * 1.15).sin() * 0.06,
                (t * 0.43 + 0.7).sin() * 0.065,
            );
            self.idle_look = glam::Vec2::new(
                ((t * 0.78).sin() * 2.3).tanh() * 0.55,
                ((t * 0.49 + 1.3).sin() * 1.8).tanh() * 0.35,
            );

            // Periodic blink every ~3.2s
            let interval = 3.2 + (t * 0.31).sin() * 0.5;
            let cycle = t % interval;
            let dur = 0.16;
            if cycle > interval - dur {
                let p = (cycle - (interval - dur)) / dur;
                self.blink = if p < 0.4 {
                    super::smootherstep(p / 0.4)
                } else {
                    1.0 - super::smootherstep((p - 0.4) / 0.6)
                };
            } else {
                self.blink = 0.0;
            }
        } else {
            self.idle_offset = Vec3::ZERO;
            self.idle_sway = Vec3::ZERO;
            self.idle_look = glam::Vec2::ZERO;
            self.blink = 0.0;
        }
    }

    pub fn rotation_matrix(&self) -> Mat3 {
        let tilt = self
            .manual_tilt
            .unwrap_or(self.expr_current.tilt + self.idle_sway);
        Mat3::from_rotation_z(tilt.z)
            * Mat3::from_rotation_y(tilt.y)
            * Mat3::from_rotation_x(tilt.x)
    }
}

/// Pre-baked per-frame evaluation parameters for a single character (Copy, stack-only, zero allocs).
#[derive(Debug, Clone, Copy)]
pub struct BakedHead {
    pub kind: CharacterKind,
    pub rot_inv: Mat3,
    pub offset: Vec3,
    pub scale: f32,
    pub time: f32,
    pub blink_l: f32,
    pub blink_r: f32,
    pub look_x: f32,
    pub look_y: f32,
    pub eyebrow_raise: f32,
    pub eyebrow_asym: f32,
    pub smile: f32,
    pub mouth_open: f32,
    pub mouth_width_factor: f32,
    pub pucker: f32,
}

impl BakedHead {
    pub fn from_rig(kind: CharacterKind, rig: &AvatarRig) -> Self {
        let e = rig.expr_current;
        let (mouth_open, mouth_w, pucker) = match rig.mouth_override {
            Some((o, w, p)) => (o, w, p),
            None => (e.mouth_open, 0.5 + e.mouth_width_mod * 0.35, e.pucker),
        };
        let blink_l =
            (rig.blink + (-e.eye_asym).max(0.0) + e.squint.max(0.0) * 0.45).clamp(0.0, 1.0);
        let blink_r = (rig.blink + e.eye_asym.max(0.0) + e.squint.max(0.0) * 0.45).clamp(0.0, 1.0);

        let look = if e.eye_look.length_squared() > 0.001 {
            e.eye_look
        } else {
            rig.idle_look
        };

        let scale = match kind {
            CharacterKind::Alien => 0.78,
            CharacterKind::Monster => 0.92,
            _ => 1.0,
        };

        Self {
            kind,
            rot_inv: rig.rotation_matrix().transpose(),
            offset: rig.idle_offset,
            scale,
            time: if rig.idle_enabled { rig.time } else { 0.0 },
            blink_l,
            blink_r,
            look_x: look.x.clamp(-1.0, 1.0) * 0.055,
            look_y: look.y.clamp(-1.0, 1.0) * 0.045,
            eyebrow_raise: e.eyebrow_raise,
            eyebrow_asym: e.eyebrow_asym,
            smile: e.smile,
            mouth_open,
            mouth_width_factor: (0.76 + mouth_w * 0.48) * (1.0 - pucker * 0.35),
            pucker,
        }
    }

    #[inline(always)]
    pub fn eval(&self, world_p: Vec3) -> SdfHit {
        let p = (self.rot_inv * (world_p - self.offset)) / self.scale;
        let mut hit = self.eval_local(p);
        hit.dist *= self.scale;
        hit
    }

    #[inline(always)]
    pub fn eval_local(&self, p: Vec3) -> SdfHit {
        match self.kind {
            CharacterKind::Human => self.eval_human(p),
            CharacterKind::Robot => self.eval_robot(p),
            CharacterKind::Cat => self.eval_cat(p),
            CharacterKind::Dog => self.eval_dog(p),
            CharacterKind::Alien => self.eval_alien(p),
            CharacterKind::Skull => self.eval_skull(p),
            CharacterKind::Monster => self.eval_monster(p),
            CharacterKind::Cyclops => self.eval_cyclops(p),
            CharacterKind::Fish => self.eval_fish(p),
            CharacterKind::Baby => self.eval_baby(p),
        }
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn add_standard_eyes(
        &self,
        mut hit: SdfHit,
        p: Vec3,
        radii: Vec3,
        sep: f32,
        eye_y: f32,
        sock_r: f32,
        eb_r: f32,
        pupil_r: f32,
        cat_slit: bool,
    ) -> SdfHit {
        let eff_sep = sep.min(radii.x * 0.52);
        for (sign, blink) in [(-1.0_f32, self.blink_l), (1.0_f32, self.blink_r)] {
            let ex = sign * eff_sep;
            let ez = ellipsoid_surface_z(ex, eye_y, radii) - 0.03;
            let sock = sd_ellipsoid(
                p,
                Vec3::new(ex, eye_y, ez + 0.03),
                Vec3::new(
                    sock_r * if cat_slit { 1.12 } else { 1.0 },
                    sock_r * if cat_slit { 0.88 } else { 1.0 },
                    sock_r * 1.1,
                ),
            );
            hit = hit_ssub(hit, sock, MaterialId::Skin, 0.09);

            let open_scale = 1.0 - blink * 0.85;
            if open_scale > 0.12 {
                let r = eb_r * open_scale;
                let eb_pos = Vec3::new(ex + self.look_x, eye_y + self.look_y, ez + 0.02);
                let eb = sd_sphere(p, eb_pos, r);

                let p_pos = Vec3::new(
                    eb_pos.x + self.look_x * 0.6,
                    eb_pos.y + self.look_y * 0.6,
                    eb_pos.z + r * 0.90,
                );
                let p_rad = if cat_slit {
                    Vec3::new(pupil_r * 0.42, pupil_r * 1.35, 0.055)
                } else {
                    Vec3::new(pupil_r * 0.85, pupil_r * 0.85, 0.055)
                };
                let p_dimple = sd_ellipsoid(p, p_pos, p_rad);
                let eb_carved = ssub(p_dimple, eb, 0.014);
                let mat = if p_dimple < 0.02 {
                    MaterialId::Pupil
                } else {
                    MaterialId::Eye
                };
                hit = hit_smin(hit, eb_carved, mat, 0.04);
            }
        }
        hit
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn add_brows(
        &self,
        mut hit: SdfHit,
        p: Vec3,
        radii: Vec3,
        sep: f32,
        eye_y: f32,
        sock_r: f32,
        thick: f32,
        extra_angry: f32,
    ) -> SdfHit {
        let eff_sep = sep.min(radii.x * 0.52);
        let base_y = eye_y + sock_r + 0.08 + self.eyebrow_raise * 0.09;
        for sign in [-1.0_f32, 1.0_f32] {
            let asym = sign * self.eyebrow_asym * 0.07;
            let inner_drop = (-self.eyebrow_raise).max(0.0) * 0.08 + extra_angry;
            let oy = base_y + asym;
            let iy = base_y + asym - inner_drop;
            let ix = sign * (eff_sep - 0.16).max(0.08);
            let ox = sign * (eff_sep + 0.18);
            let iz = ellipsoid_surface_z(ix, iy, radii) + 0.02;
            let oz = ellipsoid_surface_z(ox, oy, radii) - 0.02;
            let brow = sd_capsule(p, Vec3::new(ix, iy, iz), Vec3::new(ox, oy, oz), thick);
            hit = hit_smin(hit, brow, MaterialId::Accent, 0.04);
        }
        hit
    }

    #[inline(always)]
    fn warp_mouth(&self, p: Vec3, width: f32) -> Vec3 {
        let ratio = (p.x / width.max(0.14)).powi(2).clamp(0.0, 1.4);
        Vec3::new(p.x, p.y - self.smile * 0.16 * ratio, p.z)
    }

    fn eval_human(&self, p: Vec3) -> SdfHit {
        let radii = Vec3::new(1.0, 1.28, 0.98);
        let head = sd_ellipsoid(p, Vec3::ZERO, radii);
        let ears = sd_ellipsoid(
            Vec3::new(p.x.abs(), p.y, p.z),
            Vec3::new(0.96, 0.02, -0.06),
            Vec3::new(0.12, 0.24, 0.16),
        );
        let mut hit = SdfHit::new(smin(head, ears, 0.07), MaterialId::Skin);
        hit = self.add_standard_eyes(hit, p, radii, 0.35, 0.24, 0.18, 0.13, 0.06, false);
        hit = self.add_brows(hit, p, radii, 0.35, 0.24, 0.18, 0.042, 0.0);

        // Sculpted nose bridge
        let nose = sd_round_cone(
            p,
            Vec3::new(0.0, 0.11, ellipsoid_surface_z(0.0, 0.11, radii) - 0.02),
            Vec3::new(0.0, -0.07, ellipsoid_surface_z(0.0, -0.07, radii) + 0.11),
            0.055,
            0.095,
        );
        hit = hit_smin(hit, nose, MaterialId::Skin, 0.07);

        // Curved mouth
        let mw = (0.30 * self.mouth_width_factor).max(0.10);
        let mh = 0.065 + self.mouth_open * 0.24;
        let pm = self.warp_mouth(p, mw);
        let mz = ellipsoid_surface_z(0.0, -0.38, radii) + 0.02;
        let mouth = sd_ellipsoid(pm, Vec3::new(0.0, -0.38, mz), Vec3::new(mw, mh, 0.24));
        hit_ssub(hit, mouth, MaterialId::Mouth, 0.10)
    }

    fn eval_robot(&self, p: Vec3) -> SdfHit {
        let body = sd_rounded_box(p, Vec3::ZERO, Vec3::new(0.92, 0.92, 0.88), 0.16);
        let mut hit = SdfHit::new(body, MaterialId::Skin);

        // Ear bolts
        let ear = sd_capsule(
            Vec3::new(p.x.abs(), p.y, p.z),
            Vec3::new(0.86, 0.05, 0.0),
            Vec3::new(1.08, 0.05, 0.0),
            0.16,
        );
        hit = hit_smin(hit, ear, MaterialId::Accent, 0.04);

        // Bobbing top antenna
        let sway = (self.time * 3.2).sin() * 0.10;
        let stalk = sd_capsule(
            p,
            Vec3::new(0.0, 0.90, 0.0),
            Vec3::new(sway, 1.32, 0.0),
            0.045,
        );
        let bulb = sd_sphere(p, Vec3::new(sway * 1.15, 1.38, 0.0), 0.11);
        hit = hit_smin(hit, smin(stalk, bulb, 0.03), MaterialId::Accent, 0.04);

        // Recessed visor
        let fz = 0.86;
        let visor = sd_rounded_box(
            p,
            Vec3::new(0.0, 0.20, fz),
            Vec3::new(0.72, 0.20, 0.16),
            0.04,
        );
        hit = hit_ssub(hit, visor, MaterialId::Visor, 0.02);

        // Glowing twin optic lenses
        for (sign, blink) in [(-1.0_f32, self.blink_l), (1.0_f32, self.blink_r)] {
            let open = 1.0 - blink * 0.85;
            if open > 0.12 {
                let cx = sign * 0.36 + self.look_x;
                let cy = 0.20 + self.look_y;
                let lens = sd_rounded_box(
                    p,
                    Vec3::new(cx, cy, fz - 0.04),
                    Vec3::new(0.14, 0.11 * open, 0.10),
                    0.03,
                );
                let pup = sd_sphere(
                    p,
                    Vec3::new(cx + self.look_x * 0.4, cy + self.look_y * 0.4, fz + 0.07),
                    0.055,
                );
                let mat = if pup < 0.02 {
                    MaterialId::Pupil
                } else {
                    MaterialId::Eye
                };
                hit = hit_smin(hit, ssub(pup, lens, 0.01), mat, 0.015);
            }
        }

        // Speaker-grille mouth
        let mw = (0.38 * self.mouth_width_factor).max(0.14);
        let mh = 0.06 + self.mouth_open * 0.20;
        let pm = self.warp_mouth(p, mw);
        let mouth = sd_rounded_box(
            pm,
            Vec3::new(0.0, -0.38, fz + 0.02),
            Vec3::new(mw, mh, 0.16),
            0.02,
        );
        hit_ssub(hit, mouth, MaterialId::Mouth, 0.015)
    }

    fn eval_cat(&self, p: Vec3) -> SdfHit {
        let radii = Vec3::new(1.04, 0.96, 0.95);
        let head = sd_ellipsoid(p, Vec3::new(0.0, -0.05, 0.0), radii);
        let mut hit = SdfHit::new(head, MaterialId::Skin);

        // Pointed triangular ears with cute periodic right-ear twitch!
        let twitch =
            ((self.time * 2.1).sin() - 0.88).max(0.0) / 0.12 * (self.time * 28.0).sin() * 0.12;
        let ear_l = sd_round_cone(
            p,
            Vec3::new(-0.56, 0.66, -0.02),
            Vec3::new(-0.84, 1.46, 0.02),
            0.34,
            0.05,
        );
        let ear_r = sd_round_cone(
            p,
            Vec3::new(0.56, 0.66, -0.02),
            Vec3::new(0.84 + twitch, 1.46 - twitch.abs() * 0.5, 0.02),
            0.34,
            0.05,
        );
        let ein_l = sd_round_cone(
            p,
            Vec3::new(-0.56, 0.76, 0.20),
            Vec3::new(-0.78, 1.30, 0.16),
            0.16,
            0.03,
        );
        let ein_r = sd_round_cone(
            p,
            Vec3::new(0.56, 0.76, 0.20),
            Vec3::new(0.78 + twitch * 0.8, 1.30 - twitch.abs() * 0.4, 0.16),
            0.16,
            0.03,
        );
        let ears = ssub(ein_l.min(ein_r), ear_l.min(ear_r), 0.04);
        hit = hit_smin(hit, ears, MaterialId::Accent, 0.14);

        // Wiggling whiskers (mirrored via p.x.abs())
        let wig = (self.time * 4.0).sin() * 0.035;
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let w1 = sd_capsule(
            qx,
            Vec3::new(0.52, 0.00, 0.68),
            Vec3::new(1.26, 0.08 + wig, 0.58),
            0.028,
        );
        let w2 = sd_capsule(
            qx,
            Vec3::new(0.52, -0.12, 0.72),
            Vec3::new(1.26, -0.12 + wig, 0.62),
            0.028,
        );
        let w3 = sd_capsule(
            qx,
            Vec3::new(0.52, -0.24, 0.68),
            Vec3::new(1.26, -0.32 + wig, 0.58),
            0.028,
        );
        hit = hit_smin(hit, w1.min(w2).min(w3), MaterialId::Teeth, 0.02);

        hit = self.add_standard_eyes(hit, p, radii, 0.36, 0.18, 0.22, 0.16, 0.065, true);
        hit = self.add_brows(hit, p, radii, 0.36, 0.18, 0.22, 0.035, 0.0);

        // Triangular button cat nose
        let nz = ellipsoid_surface_z(0.0, -0.04, radii) + 0.04;
        let nose = sd_round_cone(
            p,
            Vec3::new(0.0, -0.09, nz),
            Vec3::new(0.0, 0.01, nz - 0.02),
            0.04,
            0.09,
        );
        hit = hit_smin(hit, nose, MaterialId::Mouth, 0.03);

        // Cat mouth
        let mw = (0.24 * self.mouth_width_factor).max(0.09);
        let mh = 0.05 + self.mouth_open * 0.22;
        let pm = self.warp_mouth(p, mw);
        let mz = ellipsoid_surface_z(0.0, -0.28, radii) + 0.02;
        let mouth = sd_ellipsoid(pm, Vec3::new(0.0, -0.28, mz), Vec3::new(mw, mh, 0.22));
        hit_ssub(hit, mouth, MaterialId::Mouth, 0.09)
    }

    fn eval_dog(&self, p: Vec3) -> SdfHit {
        let radii = Vec3::new(0.98, 1.06, 0.96);
        let cranium = sd_ellipsoid(p, Vec3::new(0.0, 0.05, -0.05), radii);
        let muzzle = sd_ellipsoid(p, Vec3::new(0.0, -0.22, 0.78), Vec3::new(0.44, 0.30, 0.46));
        let mut hit = SdfHit::new(smin(cranium, muzzle, 0.18), MaterialId::Skin);

        // Bouncy floppy ears
        let flop = (self.time * 2.4).sin() * 0.10;
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let ear = sd_round_cone(
            qx,
            Vec3::new(0.78, 0.42, 0.05),
            Vec3::new(1.08 + flop, -0.62 + flop.abs() * 0.4, 0.12),
            0.28,
            0.18,
        );
        hit = hit_smin(hit, ear, MaterialId::Accent, 0.12);

        hit = self.add_standard_eyes(hit, p, radii, 0.36, 0.26, 0.21, 0.15, 0.065, false);
        hit = self.add_brows(hit, p, radii, 0.36, 0.26, 0.21, 0.040, 0.0);

        // Glossy dark dog nose on snout tip
        let nose = sd_ellipsoid(p, Vec3::new(0.0, -0.10, 1.24), Vec3::new(0.17, 0.12, 0.12));
        hit = hit_smin(hit, nose, MaterialId::Pupil, 0.04);

        let mw = (0.26 * self.mouth_width_factor).max(0.10);
        let mh = 0.075 + self.mouth_open * 0.22;
        let pm = self.warp_mouth(p, mw);
        let mouth = sd_ellipsoid(pm, Vec3::new(0.0, -0.40, 1.15), Vec3::new(mw, mh, 0.24));
        hit_ssub(hit, mouth, MaterialId::Mouth, 0.10)
    }

    fn eval_alien(&self, p: Vec3) -> SdfHit {
        let cranium = sd_ellipsoid(p, Vec3::new(0.0, 0.35, 0.0), Vec3::new(1.08, 1.12, 0.90));
        let jaw = sd_round_cone(
            p,
            Vec3::new(0.0, -1.12, 0.05),
            Vec3::new(0.0, 0.25, 0.0),
            0.24,
            0.84,
        );
        let mut hit = SdfHit::new(smin(cranium, jaw, 0.32), MaterialId::Skin);

        // Huge tilted almond eyes
        let (ct, st) = (0.36_f32.cos(), 0.36_f32.sin());
        let eye_z = 0.82;
        for (sign, blink) in [(-1.0_f32, self.blink_l), (1.0_f32, self.blink_r)] {
            let ex = sign * 0.42;
            let ey = 0.24;
            let q = p - Vec3::new(ex, ey, eye_z);
            let qr = Vec3::new(ct * q.x - sign * st * q.y, sign * st * q.x + ct * q.y, q.z);
            let sock = sd_ellipsoid(qr, Vec3::ZERO, Vec3::new(0.34, 0.20, 0.22));
            hit = hit_ssub(hit, sock, MaterialId::Skin, 0.08);

            let open = 1.0 - blink * 0.85;
            if open > 0.12 {
                let eye = sd_ellipsoid(
                    qr,
                    Vec3::new(self.look_x * 0.5, self.look_y * 0.5, 0.01),
                    Vec3::new(0.28, 0.16 * open, 0.16),
                );
                let pup = sd_sphere(
                    p,
                    Vec3::new(ex + self.look_x, ey + self.look_y, eye_z + 0.16),
                    0.09,
                );
                let mat = if pup < 0.025 {
                    MaterialId::Pupil
                } else {
                    MaterialId::Eye
                };
                hit = hit_smin(hit, ssub(pup, eye, 0.02), mat, 0.03);
            }
        }

        // Tiny carved nostrils
        let nostrils = sd_sphere(
            Vec3::new(p.x.abs(), p.y, p.z),
            Vec3::new(0.055, -0.26, 0.72),
            0.035,
        );
        hit = hit_ssub(hit, nostrils, MaterialId::Accent, 0.02);

        // Small slit mouth
        let mw = (0.18 * self.mouth_width_factor).max(0.08);
        let mh = 0.035 + self.mouth_open * 0.18;
        let pm = self.warp_mouth(p, mw);
        let mouth = sd_ellipsoid(pm, Vec3::new(0.0, -0.68, 0.62), Vec3::new(mw, mh, 0.22));
        hit_ssub(hit, mouth, MaterialId::Mouth, 0.08)
    }

    fn eval_skull(&self, p: Vec3) -> SdfHit {
        let cranium = sd_ellipsoid(p, Vec3::new(0.0, 0.22, -0.04), Vec3::new(0.98, 0.92, 0.94));
        let jaw = sd_rounded_box(
            p,
            Vec3::new(0.0, -0.58, 0.12),
            Vec3::new(0.52, 0.46, 0.62),
            0.18,
        );
        let mut hit = SdfHit::new(smin(cranium, jaw, 0.16), MaterialId::Skin);

        // Hollowed cheekbones
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let cheeks = sd_sphere(qx, Vec3::new(0.78, -0.34, 0.42), 0.34);
        hit = hit_ssub(hit, cheeks, MaterialId::Accent, 0.10);

        // Deep empty eye sockets
        let sockets = sd_ellipsoid(qx, Vec3::new(0.35, 0.24, 0.84), Vec3::new(0.29, 0.26, 0.36));
        hit = hit_ssub(hit, sockets, MaterialId::Mouth, 0.06);

        // Inverted-triangle carved nasal cavity
        let nasal = sd_round_cone(
            qx,
            Vec3::new(0.06, -0.10, 0.92),
            Vec3::new(0.0, 0.12, 0.92),
            0.085,
            0.03,
        );
        hit = hit_ssub(hit, nasal, MaterialId::Mouth, 0.03);

        // Grinning jaw + sculpted bone teeth
        let mw = (0.36 * self.mouth_width_factor).max(0.14);
        let mh = 0.11 + self.mouth_open * 0.20;
        let pm = self.warp_mouth(p, mw);
        let mouth = sd_rounded_box(
            pm,
            Vec3::new(0.0, -0.44, 0.78),
            Vec3::new(mw, mh, 0.24),
            0.04,
        );
        hit = hit_ssub(hit, mouth, MaterialId::Mouth, 0.04);

        let tx = ((pm.x / 0.12).round() * 0.12).clamp(-0.24, 0.24);
        let tooth = sd_rounded_box(
            pm,
            Vec3::new(tx, -0.44, 0.72),
            Vec3::new(0.042, 0.13, 0.06),
            0.01,
        );
        hit_smin(hit, tooth, MaterialId::Teeth, 0.01)
    }

    fn eval_monster(&self, p: Vec3) -> SdfHit {
        let radii = Vec3::new(1.24, 1.02, 1.04);
        let head = sd_ellipsoid(p, Vec3::new(0.0, -0.05, 0.0), radii);
        let mut hit = SdfHit::new(head, MaterialId::Skin);

        // Curved two-segment horns
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let h1 = sd_round_cone(
            qx,
            Vec3::new(0.62, 0.70, 0.05),
            Vec3::new(1.04, 1.25, 0.12),
            0.24,
            0.12,
        );
        let h2 = sd_round_cone(
            qx,
            Vec3::new(1.04, 1.25, 0.12),
            Vec3::new(0.88, 1.62, 0.22),
            0.12,
            0.03,
        );
        hit = hit_smin(hit, smin(h1, h2, 0.06), MaterialId::Accent, 0.10);

        hit = self.add_standard_eyes(hit, p, radii, 0.52, 0.18, 0.22, 0.16, 0.055, false);
        hit = self.add_brows(hit, p, radii, 0.52, 0.18, 0.22, 0.065, 0.075);

        let nose = sd_ellipsoid(p, Vec3::new(0.0, -0.04, 1.04), Vec3::new(0.16, 0.14, 0.12));
        hit = hit_smin(hit, nose, MaterialId::Skin, 0.06);

        // Wide roaring maw + sharp fangs
        let mw = (0.44 * self.mouth_width_factor).max(0.18);
        let mh = 0.15 + self.mouth_open * 0.24;
        let pm = self.warp_mouth(p, mw);
        let mz = ellipsoid_surface_z(0.0, -0.36, radii) + 0.02;
        let mouth = sd_ellipsoid(pm, Vec3::new(0.0, -0.36, mz), Vec3::new(mw, mh, 0.26));
        hit = hit_ssub(hit, mouth, MaterialId::Mouth, 0.08);

        let fang = sd_round_cone(
            qx,
            Vec3::new(0.22, -0.36 + mh * 0.85, mz - 0.04),
            Vec3::new(0.19, -0.35, mz + 0.02),
            0.055,
            0.012,
        );
        hit_smin(hit, fang, MaterialId::Teeth, 0.015)
    }

    fn eval_cyclops(&self, p: Vec3) -> SdfHit {
        let radii = Vec3::new(1.08, 1.22, 1.0);
        let head = sd_ellipsoid(p, Vec3::ZERO, radii);
        let mut hit = SdfHit::new(head, MaterialId::Skin);

        // One giant centered eye
        let ez = ellipsoid_surface_z(0.0, 0.28, radii) - 0.03;
        let sock = sd_sphere(p, Vec3::new(0.0, 0.28, ez), 0.40);
        hit = hit_ssub(hit, sock, MaterialId::Skin, 0.10);

        let open = 1.0 - self.blink_l.max(self.blink_r) * 0.85;
        if open > 0.12 {
            let r = 0.34 * open;
            let eb_pos = Vec3::new(self.look_x * 1.4, 0.28 + self.look_y * 1.4, ez + 0.04);
            let eb = sd_sphere(p, eb_pos, r);
            let p_pos = Vec3::new(
                eb_pos.x + self.look_x * 0.8,
                eb_pos.y + self.look_y * 0.8,
                eb_pos.z + r * 0.92,
            );
            let pup = sd_sphere(p, p_pos, 0.105);
            let mat = if pup < 0.025 {
                MaterialId::Pupil
            } else {
                MaterialId::Eye
            };
            hit = hit_smin(hit, ssub(pup, eb, 0.02), mat, 0.04);
        }

        // Bold arched monobrow
        let by = 0.76 + self.eyebrow_raise * 0.09;
        let bz = ellipsoid_surface_z(0.0, by, radii) + 0.02;
        let brow = sd_capsule(
            p,
            Vec3::new(-0.38, by - 0.04, bz - 0.04),
            Vec3::new(0.38, by - 0.04, bz - 0.04),
            0.052,
        );
        hit = hit_smin(hit, brow, MaterialId::Accent, 0.04);

        // Nose + mouth
        let nose = sd_round_cone(
            p,
            Vec3::new(0.0, -0.06, 0.98),
            Vec3::new(0.0, -0.18, 1.08),
            0.05,
            0.09,
        );
        hit = hit_smin(hit, nose, MaterialId::Skin, 0.06);

        let mw = (0.28 * self.mouth_width_factor).max(0.10);
        let mh = 0.075 + self.mouth_open * 0.24;
        let pm = self.warp_mouth(p, mw);
        let mz = ellipsoid_surface_z(0.0, -0.44, radii) + 0.02;
        let mouth = sd_ellipsoid(pm, Vec3::new(0.0, -0.44, mz), Vec3::new(mw, mh, 0.24));
        hit_ssub(hit, mouth, MaterialId::Mouth, 0.10)
    }

    fn eval_fish(&self, p: Vec3) -> SdfHit {
        let radii = Vec3::new(0.86, 1.0, 1.22);
        let head = sd_ellipsoid(p, Vec3::ZERO, radii);
        let mut hit = SdfHit::new(head, MaterialId::Skin);

        // Swimming dorsal & pectoral fins!
        let swim = (self.time * 4.5).sin() * 0.14;
        let ft1 = sd_round_cone(
            p,
            Vec3::new(0.0, 0.85, 0.15),
            Vec3::new(swim * 0.7, 1.48, -0.32),
            0.16,
            0.05,
        );
        let ft2 = sd_round_cone(
            p,
            Vec3::new(0.0, 0.75, -0.15),
            Vec3::new(-swim * 0.5, 1.30, -0.58),
            0.14,
            0.04,
        );
        let fl = sd_round_cone(
            p,
            Vec3::new(-0.74, -0.15, -0.05),
            Vec3::new(-1.36, -0.45 + swim, -0.25 + swim * 0.6),
            0.20,
            0.05,
        );
        let fr = sd_round_cone(
            p,
            Vec3::new(0.74, -0.15, -0.05),
            Vec3::new(1.36, -0.45 - swim, -0.25 - swim * 0.6),
            0.20,
            0.05,
        );
        hit = hit_smin(
            hit,
            smin(ft1, ft2, 0.08).min(fl).min(fr),
            MaterialId::Accent,
            0.10,
        );

        // Side-mounted bulging eyes
        for (sign, blink) in [(-1.0_f32, self.blink_l), (1.0_f32, self.blink_r)] {
            let ex = sign * 0.70;
            let ey = 0.26;
            let ez = 0.62;
            hit = hit_smin(
                hit,
                sd_sphere(p, Vec3::new(ex, ey, ez), 0.21),
                MaterialId::Skin,
                0.08,
            );
            let open = 1.0 - blink * 0.85;
            if open > 0.12 {
                let ebp = Vec3::new(ex + sign * 0.08, ey + self.look_y, ez + 0.08);
                let eb = sd_sphere(p, ebp, 0.16 * open);
                let pup = sd_sphere(p, ebp + Vec3::new(sign * 0.06, 0.0, 0.13), 0.065);
                let mat = if pup < 0.02 {
                    MaterialId::Pupil
                } else {
                    MaterialId::Eye
                };
                hit = hit_smin(hit, ssub(pup, eb, 0.015), mat, 0.03);
            }
        }

        // Puckered 3D torus lips!
        let lr = 0.14 + self.mouth_open * 0.11;
        let pm = self.warp_mouth(p, 0.30);
        let lips = sd_torus_z(pm, Vec3::new(0.0, -0.20, 1.22), lr, 0.075);
        let hole = sd_ellipsoid(
            pm,
            Vec3::new(0.0, -0.20, 1.20),
            Vec3::new(lr * 0.85, lr * 0.75, 0.26),
        );
        hit = hit_smin(hit, lips, MaterialId::Mouth, 0.06);
        hit_ssub(hit, hole, MaterialId::Pupil, 0.04)
    }

    fn eval_baby(&self, p: Vec3) -> SdfHit {
        let radii = Vec3::new(1.18, 1.18, 1.18);
        let head = sd_ellipsoid(p, Vec3::ZERO, radii);
        let cheeks = sd_sphere(
            Vec3::new(p.x.abs(), p.y, p.z),
            Vec3::new(0.54, -0.22, 0.76),
            0.40,
        );
        let mut hit = SdfHit::new(smin(head, cheeks, 0.25), MaterialId::Skin);

        // Bouncy top hair curl
        let bob = (self.time * 3.0).sin() * 0.07;
        let c1 = sd_round_cone(
            p,
            Vec3::new(0.0, 1.10, 0.12),
            Vec3::new(0.24 + bob, 1.44 + bob.abs() * 0.3, 0.16),
            0.13,
            0.06,
        );
        let c2 = sd_round_cone(
            p,
            Vec3::new(0.24 + bob, 1.44 + bob.abs() * 0.3, 0.16),
            Vec3::new(0.04 + bob * 1.2, 1.54, 0.20),
            0.06,
            0.04,
        );
        hit = hit_smin(hit, smin(c1, c2, 0.04), MaterialId::Accent, 0.06);

        hit = self.add_standard_eyes(hit, p, radii, 0.30, 0.30, 0.30, 0.24, 0.09, false);
        hit = self.add_brows(hit, p, radii, 0.30, 0.30, 0.30, 0.032, 0.0);

        let nose = sd_sphere(p, Vec3::new(0.0, -0.02, 1.18), 0.085);
        hit = hit_smin(hit, nose, MaterialId::Skin, 0.07);

        let mw = (0.18 * self.mouth_width_factor).max(0.08);
        let mh = 0.055 + self.mouth_open * 0.20;
        let pm = self.warp_mouth(p, mw);
        let mz = ellipsoid_surface_z(0.0, -0.28, radii) + 0.02;
        let mouth = sd_ellipsoid(pm, Vec3::new(0.0, -0.28, mz), Vec3::new(mw, mh, 0.22));
        hit_ssub(hit, mouth, MaterialId::Mouth, 0.09)
    }
}
