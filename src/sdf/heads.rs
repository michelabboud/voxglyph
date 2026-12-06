//! 24 close-up human heads-only avatars (12 female + 12 male) with diverse looks,
//! ages, skin tones, hairstyles, facial hair, eyewear, and headwear.
//!
//! Unlike the half-body portraits, these heads fill the entire viewport for maximum
//! facial detail during chat and TTS lip-sync.

use glam::Vec3;

use super::material::{CharacterColors, MaterialId, PaletteKind, SdfHit};
use super::plugin::{CharacterPlugin, CharacterPose};
use super::{
    ellipsoid_surface_z, hit_smin, hit_ssub, sd_capsule, sd_ellipsoid, sd_round_cone,
    sd_rounded_box, sd_sphere, sd_torus_z, smin, ssub,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadGender {
    Female,
    Male,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadHair {
    WavyBob,
    HighPuffBun,
    LongWaves,
    BangsBob,
    CurlyAfro,
    ShortPixie,
    TwinBraids,
    HighPonytail,
    SleekCenterPart,
    BaldClean,
    TousledCrop,
    HighTopFade,
    SidePartNeat,
    SweptWavy,
    UndercutSharp,
    SilverSwept,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadFacialHair {
    Clean,
    Stubble,
    TrimmedBeard,
    FullBeard,
    Goatee,
    Mustache,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadwearStyle {
    None,
    KnitBeanie,
    BaseballCap,
    FrenchBeret,
    Headband,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadAccessory {
    None,
    RoundGlasses,
    RectGlasses,
    Shades,
    Headphones,
    StudEarrings,
}

/// Declarative close-up 3D human head avatar.
#[derive(Debug, Clone)]
pub struct HumanHeadAvatar {
    pub id: &'static str,
    pub display_name: &'static str,
    pub group: &'static str,
    pub tags: &'static [&'static str],
    pub description: &'static str,
    pub gender: HeadGender,
    pub face_width: f32,
    pub jaw_strength: f32,
    pub hair: HeadHair,
    pub facial_hair: HeadFacialHair,
    pub headwear: HeadwearStyle,
    pub accessory: HeadAccessory,
    pub colors: CharacterColors,
}

impl HumanHeadAvatar {
    #[inline(always)]
    fn eval_head(&self, p: Vec3, pose: &CharacterPose) -> SdfHit {
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let is_male = self.gender == HeadGender::Male;

        // 1. Cranium + anatomical jaw + sculpted chin + subtle neck stub
        let radii = Vec3::new(self.face_width, 1.02, 0.92);
        let cranium = sd_ellipsoid(p, Vec3::new(0.0, 0.14, -0.05), radii);
        let jaw = sd_round_cone(
            p,
            Vec3::new(0.0, -0.80, 0.06),
            Vec3::new(0.0, 0.06, -0.02),
            0.24 + self.jaw_strength * 0.16,
            radii.x * 0.88,
        );
        let chin = sd_ellipsoid(
            p,
            Vec3::new(0.0, -0.82, 0.24),
            Vec3::new(0.20 + self.jaw_strength * 0.10, 0.15, 0.20),
        );
        let cheek = sd_ellipsoid(
            qx,
            Vec3::new(radii.x * 0.56, -0.08, 0.48),
            Vec3::new(0.30, 0.24, 0.28),
        );
        let brow_ridge = sd_capsule(
            p,
            Vec3::new(-0.46, 0.27, 0.72),
            Vec3::new(0.46, 0.27, 0.72),
            if is_male { 0.105 } else { 0.072 },
        );
        // Clean studio bust neck termination (no torso/shoulders)
        let neck = sd_capsule(
            p,
            Vec3::new(0.0, -0.68, -0.10),
            Vec3::new(0.0, -1.16, -0.14),
            if is_male { 0.34 } else { 0.27 },
        );
        let ear = sd_ellipsoid(
            qx,
            Vec3::new(radii.x * 0.96, -0.04, -0.05),
            Vec3::new(0.11, 0.23, 0.12),
        );

        let mut d = smin(cranium, jaw, 0.22);
        d = smin(d, chin, 0.14);
        d = smin(d, cheek, 0.18);
        d = smin(d, brow_ridge, 0.10);
        d = smin(d, neck, 0.14);
        d = smin(d, ear, 0.05);

        let mut hit = SdfHit::new(d, MaterialId::Skin);

        // 2. Orbital sockets + expressive almond eyes + upper eyelids + brows
        let eye_x = 0.30;
        let eye_y = 0.10;
        let eye_w = if is_male { 0.155 } else { 0.172 };
        let eye_h = if is_male { 0.084 } else { 0.100 };
        let ez = ellipsoid_surface_z(eye_x, eye_y, radii) * 0.90;

        for (sign, blink) in [(-1.0_f32, pose.blink_l), (1.0_f32, pose.blink_r)] {
            let ex = sign * eye_x;
            let socket = sd_ellipsoid(
                p,
                Vec3::new(ex, eye_y, ez + 0.04),
                Vec3::new(eye_w * 1.32, eye_h * 1.44, 0.16),
            );
            hit = hit_ssub(hit, socket, MaterialId::Skin, 0.07);

            let open = 1.0 - blink * 0.90;
            if open > 0.12 {
                let sclera = sd_ellipsoid(
                    p,
                    Vec3::new(ex, eye_y, ez + 0.02),
                    Vec3::new(eye_w, eye_h * open, 0.11),
                );
                hit = hit_smin(hit, sclera, MaterialId::Eye, 0.012);

                let iris = sd_sphere(
                    p,
                    Vec3::new(
                        ex + pose.look_x * 0.78,
                        eye_y + pose.look_y * 0.68 * open,
                        ez + 0.098,
                    ),
                    eye_h * 0.88,
                );
                hit = hit_smin(hit, iris, MaterialId::Pupil, 0.01);
            }

            let lid = sd_capsule(
                p,
                Vec3::new(ex - eye_w * 0.92, eye_y + eye_h * 0.80 * open, ez + 0.08),
                Vec3::new(ex + eye_w * 0.92, eye_y + eye_h * 0.74 * open, ez + 0.07),
                if is_male { 0.022 } else { 0.027 },
            );
            hit = hit_smin(hit, lid, MaterialId::Hair, 0.012);

            let by = eye_y + 0.185 + pose.eyebrow_raise * 0.085 + sign * pose.eyebrow_asym * 0.055;
            let bz = ellipsoid_surface_z(eye_x, by.clamp(-0.6, 0.7), radii) * 0.94 + 0.04;
            let brow = sd_capsule(
                p,
                Vec3::new(
                    sign * (eye_x - 0.16),
                    by + pose.eyebrow_raise.min(0.0) * 0.06,
                    bz + 0.02,
                ),
                Vec3::new(
                    sign * (eye_x + 0.19),
                    by + 0.02 + pose.eyebrow_raise.max(0.0) * 0.04,
                    bz - 0.05,
                ),
                if is_male { 0.036 } else { 0.025 },
            );
            hit = hit_smin(hit, brow, MaterialId::Hair, 0.015);
        }

        // 3. Sculpted anatomical nose
        let bridge = sd_round_cone(
            p,
            Vec3::new(0.0, 0.15, 0.78),
            Vec3::new(0.0, -0.17, if is_male { 0.98 } else { 0.95 }),
            0.066,
            if is_male { 0.086 } else { 0.070 },
        );
        let nostrils = sd_ellipsoid(
            qx,
            Vec3::new(0.078, -0.19, 0.86),
            Vec3::new(0.068, 0.054, 0.066),
        );
        hit = hit_smin(hit, bridge, MaterialId::Skin, 0.055);
        hit = hit_smin(hit, nostrils, MaterialId::Skin, 0.035);

        // 4. Sculpted 3D lips + lip-synced mouth cavity
        let mouth_y = -0.46;
        let mw = (0.22 * pose.mouth_width_factor).max(0.10);
        let mh = 0.028 + pose.mouth_open * 0.20;
        let mz = ellipsoid_surface_z(0.0, mouth_y, radii) * 0.92;
        let mut pm = p;
        let nx = (pm.x / mw.max(0.08)).clamp(-1.3, 1.3);
        pm.y -= pose.smile * 0.10 * nx * nx;

        let upper_lip = sd_capsule(
            pm,
            Vec3::new(-mw * 0.85, mouth_y + mh + 0.032, mz - 0.02),
            Vec3::new(mw * 0.85, mouth_y + mh + 0.032, mz - 0.02),
            if is_male { 0.038 } else { 0.050 },
        );
        let lower_lip = sd_capsule(
            pm,
            Vec3::new(-mw * 0.72, mouth_y - mh - 0.038, mz - 0.01),
            Vec3::new(mw * 0.72, mouth_y - mh - 0.038, mz - 0.01),
            if is_male { 0.042 } else { 0.058 },
        );
        hit = hit_smin(hit, upper_lip, MaterialId::Blush, 0.03);
        hit = hit_smin(hit, lower_lip, MaterialId::Blush, 0.03);

        let cavity = sd_ellipsoid(
            pm,
            Vec3::new(0.0, mouth_y, mz + 0.01),
            Vec3::new(mw, mh, 0.18),
        );
        hit = hit_ssub(hit, cavity, MaterialId::Mouth, 0.04);

        // 5. Facial hair, hairstyle, headwear, and eyewear/earrings
        hit = self.add_facial_hair(hit, p, qx, pose);
        hit = self.add_hair(hit, p, qx, pose);
        hit = self.add_headwear(hit, p, qx);
        self.add_accessory(hit, p, qx)
    }

    #[inline(always)]
    fn add_facial_hair(&self, mut hit: SdfHit, p: Vec3, qx: Vec3, pose: &CharacterPose) -> SdfHit {
        match self.facial_hair {
            HeadFacialHair::Clean => hit,
            HeadFacialHair::Stubble => {
                let stub =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.66, 0.16), Vec3::new(0.68, 0.34, 0.68))
                        .max(p.y + 0.38);
                hit_smin(hit, stub, MaterialId::Hair, 0.05)
            }
            HeadFacialHair::TrimmedBeard => {
                let jaw_b = sd_round_cone(
                    p,
                    Vec3::new(0.0, -0.86, 0.10),
                    Vec3::new(0.0, -0.26, -0.02),
                    0.44,
                    0.76,
                )
                .max(p.y + 0.32);
                let stache = sd_capsule(
                    qx,
                    Vec3::new(0.04, -0.34, 0.80),
                    Vec3::new(0.28, -0.40 - pose.mouth_open * 0.04, 0.72),
                    0.058,
                );
                let chin_b =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.84, 0.24), Vec3::new(0.38, 0.24, 0.30));
                hit = hit_smin(hit, jaw_b, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, chin_b, MaterialId::Hair, 0.06);
                hit_smin(hit, stache, MaterialId::Hair, 0.03)
            }
            HeadFacialHair::FullBeard => {
                let beard = sd_round_cone(
                    p,
                    Vec3::new(0.0, -1.08, 0.16),
                    Vec3::new(0.0, -0.22, 0.0),
                    0.48,
                    0.82,
                )
                .max(p.y + 0.26);
                let stache = sd_capsule(
                    qx,
                    Vec3::new(0.04, -0.34, 0.82),
                    Vec3::new(0.34, -0.42 - pose.mouth_open * 0.04, 0.72),
                    0.075,
                );
                hit = hit_smin(hit, beard, MaterialId::Hair, 0.06);
                hit_smin(hit, stache, MaterialId::Hair, 0.03)
            }
            HeadFacialHair::Goatee => {
                let chin_g = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.84 - pose.mouth_open * 0.08, 0.32),
                    Vec3::new(0.26, 0.22, 0.28),
                );
                let stache = sd_capsule(
                    qx,
                    Vec3::new(0.04, -0.35, 0.82),
                    Vec3::new(0.24, -0.40, 0.74),
                    0.052,
                );
                hit = hit_smin(hit, chin_g, MaterialId::Hair, 0.04);
                hit_smin(hit, stache, MaterialId::Hair, 0.025)
            }
            HeadFacialHair::Mustache => {
                // Classic bold sculpted mustache curving gently downward at tips
                let m1 = sd_capsule(
                    qx,
                    Vec3::new(0.03, -0.33, 0.82),
                    Vec3::new(0.26, -0.36, 0.76),
                    0.068,
                );
                let m2 = sd_capsule(
                    qx,
                    Vec3::new(0.26, -0.36, 0.76),
                    Vec3::new(0.38, -0.46, 0.68),
                    0.048,
                );
                hit = hit_smin(hit, m1, MaterialId::Hair, 0.025);
                hit_smin(hit, m2, MaterialId::Hair, 0.025)
            }
        }
    }

    #[inline(always)]
    fn add_hair(&self, mut hit: SdfHit, p: Vec3, qx: Vec3, pose: &CharacterPose) -> SdfHit {
        let sway = (pose.time * 1.8).sin() * 0.025;
        match self.hair {
            HeadHair::BaldClean => hit,

            HeadHair::WavyBob => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.14), Vec3::new(0.95, 0.94, 0.96));
                let waves = sd_round_cone(
                    qx,
                    Vec3::new(0.78, 0.36, 0.0),
                    Vec3::new(0.90 + sway, -0.82, 0.08),
                    0.28,
                    0.22,
                );
                let part = sd_capsule(
                    p,
                    Vec3::new(-0.34, 0.84, 0.44),
                    Vec3::new(0.68, 0.46, 0.50),
                    0.22,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, waves, MaterialId::Hair, 0.10);
                hit_smin(hit, part, MaterialId::Hair, 0.06)
            }

            HeadHair::HighPuffBun => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.12), Vec3::new(0.88, 0.88, 0.92));
                let puff = sd_sphere(p, Vec3::new(0.0, 1.24, -0.22), 0.50);
                let tie = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.22, p.y - 0.92),
                    Vec3::ZERO,
                    0.34,
                    0.06,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, puff, MaterialId::Hair, 0.08);
                hit_smin(hit, tie, MaterialId::Accessory, 0.02)
            }

            HeadHair::LongWaves => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.14), Vec3::new(0.94, 0.92, 0.96));
                let drape = sd_round_cone(
                    qx,
                    Vec3::new(0.78, 0.40, 0.0),
                    Vec3::new(0.96 + sway, -1.24, 0.12),
                    0.28,
                    0.20,
                );
                let back =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.45, -0.54), Vec3::new(0.94, 1.12, 0.46));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, drape, MaterialId::Hair, 0.10);
                hit_smin(hit, back, MaterialId::Hair, 0.12)
            }

            HeadHair::BangsBob => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.12), Vec3::new(0.95, 0.94, 0.96));
                let bob = sd_capsule(
                    qx,
                    Vec3::new(0.80, 0.36, 0.06),
                    Vec3::new(0.76, -0.66, 0.18),
                    0.22,
                );
                let bangs = sd_rounded_box(
                    p,
                    Vec3::new(0.0, 0.62, 0.56),
                    Vec3::new(0.70, 0.20, 0.34),
                    0.14,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, bob, MaterialId::Hair, 0.09);
                hit_smin(hit, bangs, MaterialId::Hair, 0.05)
            }

            HeadHair::CurlyAfro => {
                let halo =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.30, -0.18), Vec3::new(1.30, 1.26, 1.14));
                let side_puff = sd_sphere(qx, Vec3::new(0.98, 0.36, -0.12), 0.54);
                let top_puff = sd_sphere(qx, Vec3::new(0.46, 1.00, -0.10), 0.50);
                let lower_puff = sd_sphere(qx, Vec3::new(0.96, -0.26, -0.14), 0.46);
                let crown = smin(
                    smin(halo, side_puff, 0.22),
                    smin(top_puff, lower_puff, 0.22),
                    0.22,
                );
                let face_open =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.06, 0.48), Vec3::new(0.84, 0.96, 0.72));
                let afro = ssub(face_open, crown, 0.10);
                hit_smin(hit, afro, MaterialId::Hair, 0.05)
            }

            HeadHair::ShortPixie => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.32, -0.10), Vec3::new(0.90, 0.88, 0.94));
                let sweep = sd_round_cone(
                    p,
                    Vec3::new(-0.48, 0.86, 0.26),
                    Vec3::new(0.76, 0.50, 0.48),
                    0.26,
                    0.12,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit_smin(hit, sweep, MaterialId::Hair, 0.06)
            }

            HeadHair::TwinBraids => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.14), Vec3::new(0.92, 0.92, 0.94));
                let b1 = sd_sphere(qx, Vec3::new(0.82, -0.22, 0.16), 0.20);
                let b2 = sd_sphere(qx, Vec3::new(0.84, -0.52, 0.20), 0.18);
                let b3 = sd_sphere(qx, Vec3::new(0.84, -0.80, 0.22), 0.16);
                let b4 = sd_sphere(qx, Vec3::new(0.82, -1.04, 0.22), 0.14);
                let braid = smin(smin(b1, b2, 0.06), smin(b3, b4, 0.06), 0.06);
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit_smin(hit, braid, MaterialId::Hair, 0.06)
            }

            HeadHair::HighPonytail => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.30, -0.12), Vec3::new(0.90, 0.88, 0.94));
                let tail = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.92, -0.72),
                    Vec3::new(0.46 + sway * 1.4, -0.88, -0.60),
                    0.34,
                    0.16,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit_smin(hit, tail, MaterialId::Hair, 0.08)
            }

            HeadHair::SleekCenterPart => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.14), Vec3::new(0.94, 0.92, 0.96));
                let side = sd_capsule(
                    qx,
                    Vec3::new(0.76, 0.48, 0.10),
                    Vec3::new(0.84, -1.16, 0.14),
                    0.22,
                );
                let back =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.45, -0.54), Vec3::new(0.92, 1.08, 0.46));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, side, MaterialId::Hair, 0.09);
                hit_smin(hit, back, MaterialId::Hair, 0.11)
            }

            HeadHair::TousledCrop => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.36, -0.10), Vec3::new(0.94, 0.88, 0.96));
                let quiff =
                    sd_ellipsoid(p, Vec3::new(0.06, 0.96, 0.24), Vec3::new(0.74, 0.30, 0.56));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit_smin(hit, quiff, MaterialId::Hair, 0.08)
            }

            HeadHair::HighTopFade => {
                let top = sd_rounded_box(
                    p,
                    Vec3::new(0.0, 0.92, -0.02),
                    Vec3::new(0.76, 0.44, 0.78),
                    0.18,
                );
                let back =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.36, -0.22), Vec3::new(0.86, 0.74, 0.82));
                hit = hit_smin(hit, back, MaterialId::Hair, 0.06);
                hit_smin(hit, top, MaterialId::Hair, 0.06)
            }

            HeadHair::SidePartNeat => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.12), Vec3::new(0.92, 0.86, 0.96));
                let wave = sd_round_cone(
                    p,
                    Vec3::new(-0.56, 0.88, 0.16),
                    Vec3::new(0.68, 0.82, 0.26),
                    0.28,
                    0.20,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit_smin(hit, wave, MaterialId::Hair, 0.07)
            }

            HeadHair::SweptWavy => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.12), Vec3::new(0.98, 0.92, 0.98));
                let side = sd_capsule(
                    qx,
                    Vec3::new(0.84, 0.44, -0.02),
                    Vec3::new(0.88, -0.28, 0.04),
                    0.23,
                );
                let top = sd_ellipsoid(p, Vec3::new(0.0, 0.98, 0.08), Vec3::new(0.78, 0.30, 0.68));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, side, MaterialId::Hair, 0.09);
                hit_smin(hit, top, MaterialId::Hair, 0.08)
            }

            HeadHair::UndercutSharp => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.36, -0.14), Vec3::new(0.88, 0.82, 0.92));
                let sweep = sd_round_cone(
                    p,
                    Vec3::new(-0.52, 0.94, 0.26),
                    Vec3::new(0.74, 0.84, -0.20),
                    0.34,
                    0.20,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.06);
                hit_smin(hit, sweep, MaterialId::Hair, 0.07)
            }

            HeadHair::SilverSwept => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.16), Vec3::new(0.94, 0.88, 0.98));
                let sweep = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.84, 0.26),
                    Vec3::new(0.0, 1.06, -0.54),
                    0.48,
                    0.30,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit_smin(hit, sweep, MaterialId::Hair, 0.08)
            }
        }
    }

    #[inline(always)]
    fn add_headwear(&self, mut hit: SdfHit, p: Vec3, _qx: Vec3) -> SdfHit {
        match self.headwear {
            HeadwearStyle::None => hit,
            HeadwearStyle::KnitBeanie => {
                let dome =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.64, -0.10), Vec3::new(0.98, 0.72, 0.98))
                        .max(-(p.y - 0.36));
                let cuff = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.08, p.y - 0.50),
                    Vec3::ZERO,
                    0.92,
                    0.16,
                );
                hit = hit_smin(hit, dome, MaterialId::Outfit, 0.06);
                hit_smin(hit, cuff, MaterialId::OutfitTrim, 0.05)
            }
            HeadwearStyle::BaseballCap => {
                let dome =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.62, -0.08), Vec3::new(0.98, 0.64, 0.98))
                        .max(-(p.y - 0.40));
                let brim = sd_ellipsoid(p, Vec3::new(0.0, 0.44, 0.86), Vec3::new(0.84, 0.08, 0.62));
                let button = sd_sphere(p, Vec3::new(0.0, 1.24, -0.08), 0.08);
                hit = hit_smin(hit, dome, MaterialId::Outfit, 0.04);
                hit = hit_smin(hit, brim, MaterialId::OutfitTrim, 0.03);
                hit_smin(hit, button, MaterialId::Accent, 0.02)
            }
            HeadwearStyle::FrenchBeret => {
                // Tilted artistic French beret + tiny stem on top
                let beret = sd_ellipsoid(
                    p - Vec3::new(0.20, 0.96, -0.04),
                    Vec3::ZERO,
                    Vec3::new(1.16, 0.32, 1.06),
                );
                let stem = sd_capsule(
                    p,
                    Vec3::new(0.24, 1.24, -0.04),
                    Vec3::new(0.28, 1.38, -0.04),
                    0.045,
                );
                hit = hit_smin(hit, beret, MaterialId::Outfit, 0.06);
                hit_smin(hit, stem, MaterialId::Outfit, 0.03)
            }
            HeadwearStyle::Headband => {
                let band =
                    sd_torus_z(p, Vec3::new(0.0, 0.18, 0.14), 0.96, 0.095).max(-(p.y - 0.24));
                hit_smin(hit, band, MaterialId::Outfit, 0.03)
            }
        }
    }

    #[inline(always)]
    fn add_accessory(&self, mut hit: SdfHit, p: Vec3, qx: Vec3) -> SdfHit {
        match self.accessory {
            HeadAccessory::None => hit,
            HeadAccessory::RoundGlasses => {
                let rim = sd_torus_z(qx, Vec3::new(0.31, 0.10, 0.88), 0.21, 0.025);
                let bridge = sd_capsule(
                    p,
                    Vec3::new(-0.10, 0.12, 0.88),
                    Vec3::new(0.10, 0.12, 0.88),
                    0.020,
                );
                hit = hit_smin(hit, rim, MaterialId::Accessory, 0.01);
                hit_smin(hit, bridge, MaterialId::Accessory, 0.01)
            }
            HeadAccessory::RectGlasses => {
                let outer = sd_rounded_box(
                    qx,
                    Vec3::new(0.32, 0.10, 0.88),
                    Vec3::new(0.22, 0.14, 0.03),
                    0.03,
                );
                let inner = sd_rounded_box(
                    qx,
                    Vec3::new(0.32, 0.10, 0.88),
                    Vec3::new(0.18, 0.10, 0.08),
                    0.02,
                );
                let frame = ssub(inner, outer, 0.005);
                let bridge = sd_capsule(
                    p,
                    Vec3::new(-0.10, 0.12, 0.88),
                    Vec3::new(0.10, 0.12, 0.88),
                    0.022,
                );
                hit = hit_smin(hit, frame, MaterialId::Accessory, 0.01);
                hit_smin(hit, bridge, MaterialId::Accessory, 0.01)
            }
            HeadAccessory::Shades => {
                // Sleek tinted aviator sunglasses
                let lens = sd_rounded_box(
                    qx,
                    Vec3::new(0.34, 0.09, 0.88),
                    Vec3::new(0.24, 0.15, 0.045),
                    0.06,
                );
                let bridge = sd_capsule(
                    p,
                    Vec3::new(-0.12, 0.16, 0.88),
                    Vec3::new(0.12, 0.16, 0.88),
                    0.024,
                );
                hit = hit_smin(hit, lens, MaterialId::Visor, 0.015);
                hit_smin(hit, bridge, MaterialId::Accessory, 0.01)
            }
            HeadAccessory::Headphones => {
                let band =
                    sd_torus_z(p, Vec3::new(0.0, 0.20, -0.02), 1.06, 0.075).max(-(p.y - 0.16));
                let cup = sd_ellipsoid(
                    qx,
                    Vec3::new(0.98, 0.00, -0.02),
                    Vec3::new(0.18, 0.30, 0.28),
                );
                let accent = sd_ellipsoid(
                    qx,
                    Vec3::new(1.10, 0.00, -0.02),
                    Vec3::new(0.08, 0.18, 0.18),
                );
                hit = hit_smin(hit, band, MaterialId::Accessory, 0.02);
                hit = hit_smin(hit, cup, MaterialId::Accessory, 0.03);
                hit_smin(hit, accent, MaterialId::Accent, 0.015)
            }
            HeadAccessory::StudEarrings => {
                let stud = sd_sphere(qx, Vec3::new(0.84, -0.24, 0.0), 0.07);
                hit_smin(hit, stud, MaterialId::Accessory, 0.01)
            }
        }
    }
}

impl CharacterPlugin for HumanHeadAvatar {
    fn id(&self) -> &str {
        self.id
    }

    fn display_name(&self) -> &str {
        self.display_name
    }

    fn group(&self) -> &str {
        self.group
    }

    fn tags(&self) -> &[&str] {
        self.tags
    }

    fn description(&self) -> &str {
        self.description
    }

    fn default_palette(&self) -> PaletteKind {
        PaletteKind::Studio
    }

    fn scale(&self) -> f32 {
        0.92
    }

    fn colors(&self) -> Option<&CharacterColors> {
        Some(&self.colors)
    }

    fn eval(&self, local_p: Vec3, pose: &CharacterPose) -> SdfHit {
        self.eval_head(local_p, pose)
    }
}

// Diverse natural human skin tones & lip shades
const SKIN_PORCELAIN: [f32; 3] = [0.95, 0.84, 0.78];
const SKIN_FAIR: [f32; 3] = [0.92, 0.76, 0.65];
const SKIN_OLIVE: [f32; 3] = [0.82, 0.65, 0.50];
const SKIN_TAN: [f32; 3] = [0.76, 0.56, 0.42];
const SKIN_CARAMEL: [f32; 3] = [0.64, 0.44, 0.30];
const SKIN_BROWN: [f32; 3] = [0.46, 0.30, 0.20];
const SKIN_DEEP: [f32; 3] = [0.32, 0.20, 0.14];

const LIP_ROSE: [f32; 3] = [0.78, 0.38, 0.42];
const LIP_CRIMSON: [f32; 3] = [0.76, 0.18, 0.24];
const LIP_BERRY: [f32; 3] = [0.64, 0.24, 0.32];
const LIP_NATURAL_F: [f32; 3] = [0.78, 0.48, 0.46];
const LIP_NATURAL_M: [f32; 3] = [0.68, 0.46, 0.42];
const LIP_DEEP: [f32; 3] = [0.46, 0.26, 0.24];

/// Build all 24 close-up human heads-only avatars (12 female + 12 male).
pub fn builtin_human_heads() -> Vec<HumanHeadAvatar> {
    let mut out = Vec::with_capacity(24);
    out.extend(builtin_female_heads());
    out.extend(builtin_male_heads());
    out
}

/// 12 Female Human Heads (`heads-female`).
pub fn builtin_female_heads() -> Vec<HumanHeadAvatar> {
    vec![
        HumanHeadAvatar {
            id: "aria_head",
            display_name: "Aria",
            group: "heads-female",
            tags: &["heads"],
            description: "Warm olive skin, dark wavy bob, hazel eyes, gold stud earrings",
            gender: HeadGender::Female,
            face_width: 0.80,
            jaw_strength: 0.15,
            hair: HeadHair::WavyBob,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::StudEarrings,
            colors: CharacterColors {
                skin: Some(SKIN_OLIVE),
                hair: Some([0.22, 0.14, 0.10]),
                pupil: Some([0.36, 0.28, 0.14]),
                blush: Some(LIP_ROSE),
                accessory: Some([0.96, 0.80, 0.28]),
                rim: Some([0.62, 0.80, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "maya_head",
            display_name: "Maya",
            group: "heads-female",
            tags: &["heads"],
            description: "Deep-brown skin, high puff-bun updo with gold band and earrings",
            gender: HeadGender::Female,
            face_width: 0.81,
            jaw_strength: 0.18,
            hair: HeadHair::HighPuffBun,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::StudEarrings,
            colors: CharacterColors {
                skin: Some(SKIN_DEEP),
                hair: Some([0.10, 0.08, 0.08]),
                pupil: Some([0.18, 0.12, 0.08]),
                blush: Some(LIP_BERRY),
                accessory: Some([0.96, 0.78, 0.26]),
                rim: Some([0.96, 0.72, 0.44]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "chloe_head",
            display_name: "Chloe",
            group: "heads-female",
            tags: &["heads"],
            description: "Copper-red waves under a cozy knit charcoal beanie, emerald eyes",
            gender: HeadGender::Female,
            face_width: 0.79,
            jaw_strength: 0.12,
            hair: HeadHair::LongWaves,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::KnitBeanie,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_PORCELAIN),
                hair: Some([0.74, 0.28, 0.14]),
                pupil: Some([0.18, 0.56, 0.34]),
                blush: Some(LIP_NATURAL_F),
                outfit: Some([0.22, 0.24, 0.30]),
                outfit_trim: Some([0.32, 0.34, 0.42]),
                rim: Some([0.52, 0.88, 0.76]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "hana_head",
            display_name: "Hana",
            group: "heads-female",
            tags: &["heads"],
            description: "Straight jet-black bob with full bangs and chic round gold glasses",
            gender: HeadGender::Female,
            face_width: 0.80,
            jaw_strength: 0.10,
            hair: HeadHair::BangsBob,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::RoundGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.10, 0.11, 0.15]),
                pupil: Some([0.14, 0.12, 0.12]),
                blush: Some(LIP_ROSE),
                accessory: Some([0.92, 0.76, 0.30]),
                rim: Some([0.74, 0.84, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "layla_head",
            display_name: "Layla",
            group: "heads-female",
            tags: &["heads"],
            description: "Mediterranean tan skin, flowing espresso waves, teal headband",
            gender: HeadGender::Female,
            face_width: 0.81,
            jaw_strength: 0.16,
            hair: HeadHair::LongWaves,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::Headband,
            accessory: HeadAccessory::StudEarrings,
            colors: CharacterColors {
                skin: Some(SKIN_TAN),
                hair: Some([0.14, 0.09, 0.08]),
                pupil: Some([0.24, 0.16, 0.10]),
                blush: Some(LIP_ROSE),
                outfit: Some([0.14, 0.64, 0.68]),
                accessory: Some([0.94, 0.78, 0.30]),
                rim: Some([0.36, 0.90, 0.96]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "sienna_head",
            display_name: "Sienna",
            group: "heads-female",
            tags: &["heads"],
            description: "Caramel skin, voluminous natural curly afro crown, tortoiseshell glasses",
            gender: HeadGender::Female,
            face_width: 0.82,
            jaw_strength: 0.18,
            hair: HeadHair::CurlyAfro,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::RectGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_CARAMEL),
                hair: Some([0.14, 0.10, 0.08]),
                pupil: Some([0.20, 0.14, 0.10]),
                blush: Some(LIP_BERRY),
                accessory: Some([0.66, 0.42, 0.20]),
                rim: Some([0.98, 0.74, 0.44]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "clara_head",
            display_name: "Clara",
            group: "heads-female",
            tags: &["heads"],
            description: "Platinum-blonde short pixie cut, icy blue eyes, studio headphones",
            gender: HeadGender::Female,
            face_width: 0.78,
            jaw_strength: 0.12,
            hair: HeadHair::ShortPixie,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::Headphones,
            colors: CharacterColors {
                skin: Some(SKIN_PORCELAIN),
                hair: Some([0.92, 0.88, 0.76]),
                pupil: Some([0.24, 0.62, 0.90]),
                blush: Some(LIP_NATURAL_F),
                accessory: Some([0.18, 0.20, 0.28]),
                accent: Some([0.96, 0.34, 0.62]),
                rim: Some([0.66, 0.86, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "isabella_head",
            display_name: "Isabella",
            group: "heads-female",
            tags: &["heads"],
            description: "Sun-kissed bronze skin, twin side braids, crimson lips, burgundy beret",
            gender: HeadGender::Female,
            face_width: 0.80,
            jaw_strength: 0.14,
            hair: HeadHair::TwinBraids,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::FrenchBeret,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_TAN),
                hair: Some([0.18, 0.11, 0.08]),
                pupil: Some([0.22, 0.14, 0.10]),
                blush: Some(LIP_CRIMSON),
                outfit: Some([0.64, 0.12, 0.22]),
                rim: Some([1.0, 0.56, 0.62]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "tessa_head",
            display_name: "Tessa",
            group: "heads-female",
            tags: &["heads"],
            description: "Sporty high ponytail with navy baseball cap and bright sky-blue eyes",
            gender: HeadGender::Female,
            face_width: 0.79,
            jaw_strength: 0.15,
            hair: HeadHair::HighPonytail,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::BaseballCap,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.74, 0.56, 0.28]),
                pupil: Some([0.20, 0.58, 0.88]),
                blush: Some(LIP_NATURAL_F),
                outfit: Some([0.16, 0.28, 0.54]),
                outfit_trim: Some([0.20, 0.34, 0.62]),
                accent: Some([0.96, 0.82, 0.26]),
                rim: Some([0.52, 0.80, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "zara_head",
            display_name: "Zara",
            group: "heads-female",
            tags: &["heads"],
            description: "Rich brown skin, sleek twin braids, pearl studs, radiant smile",
            gender: HeadGender::Female,
            face_width: 0.81,
            jaw_strength: 0.16,
            hair: HeadHair::TwinBraids,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::Headband,
            accessory: HeadAccessory::StudEarrings,
            colors: CharacterColors {
                skin: Some(SKIN_BROWN),
                hair: Some([0.10, 0.08, 0.08]),
                pupil: Some([0.16, 0.11, 0.08]),
                blush: Some(LIP_CRIMSON),
                outfit: Some([0.88, 0.64, 0.18]),
                accessory: Some([0.96, 0.95, 0.92]),
                rim: Some([1.0, 0.78, 0.44]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "ingrid_head",
            display_name: "Ingrid",
            group: "heads-female",
            tags: &["heads"],
            description: "Nordic porcelain skin, straight honey-blonde hair, slim square glasses",
            gender: HeadGender::Female,
            face_width: 0.79,
            jaw_strength: 0.14,
            hair: HeadHair::SleekCenterPart,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::RectGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_PORCELAIN),
                hair: Some([0.88, 0.78, 0.54]),
                pupil: Some([0.26, 0.54, 0.76]),
                blush: Some(LIP_NATURAL_F),
                accessory: Some([0.24, 0.28, 0.36]),
                rim: Some([0.74, 0.88, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "margot_head",
            display_name: "Margot",
            group: "heads-female",
            tags: &["heads"],
            description: "Distinguished mature woman with silver wavy bob and pearl studs",
            gender: HeadGender::Female,
            face_width: 0.81,
            jaw_strength: 0.16,
            hair: HeadHair::WavyBob,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::StudEarrings,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.84, 0.86, 0.90]),
                pupil: Some([0.24, 0.46, 0.64]),
                blush: Some(LIP_ROSE),
                accessory: Some([0.96, 0.96, 0.94]),
                rim: Some([0.76, 0.86, 1.0]),
                ..Default::default()
            },
        },
    ]
}

/// 12 Male Human Heads (`heads-male`).
pub fn builtin_male_heads() -> Vec<HumanHeadAvatar> {
    vec![
        HumanHeadAvatar {
            id: "lucas_head",
            display_name: "Lucas",
            group: "heads-male",
            tags: &["heads"],
            description: "Fair warm skin, tousled chestnut crop, clean-shaven, friendly blue eyes",
            gender: HeadGender::Male,
            face_width: 0.83,
            jaw_strength: 0.55,
            hair: HeadHair::TousledCrop,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.36, 0.22, 0.14]),
                pupil: Some([0.22, 0.52, 0.82]),
                blush: Some(LIP_NATURAL_M),
                rim: Some([0.62, 0.82, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "dante_head",
            display_name: "Dante",
            group: "heads-male",
            tags: &["heads"],
            description: "Olive skin, thick swept dark waves, sculpted full beard and mustache",
            gender: HeadGender::Male,
            face_width: 0.85,
            jaw_strength: 0.72,
            hair: HeadHair::SweptWavy,
            facial_hair: HeadFacialHair::FullBeard,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_OLIVE),
                hair: Some([0.12, 0.10, 0.10]),
                pupil: Some([0.20, 0.14, 0.10]),
                blush: Some(LIP_NATURAL_M),
                rim: Some([0.92, 0.74, 0.52]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "malik_head",
            display_name: "Malik",
            group: "heads-male",
            tags: &["heads"],
            description: "Deep-brown skin, crisp high-top fade, trimmed beard, rectangular glasses",
            gender: HeadGender::Male,
            face_width: 0.85,
            jaw_strength: 0.70,
            hair: HeadHair::HighTopFade,
            facial_hair: HeadFacialHair::TrimmedBeard,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::RectGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_DEEP),
                hair: Some([0.10, 0.09, 0.09]),
                pupil: Some([0.14, 0.10, 0.08]),
                blush: Some(LIP_DEEP),
                accessory: Some([0.84, 0.68, 0.28]),
                rim: Some([0.62, 0.82, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "hiro_head",
            display_name: "Hiro",
            group: "heads-male",
            tags: &["heads"],
            description: "Side-parted jet-black hair, round titanium frames, clean-shaven",
            gender: HeadGender::Male,
            face_width: 0.82,
            jaw_strength: 0.45,
            hair: HeadHair::SidePartNeat,
            facial_hair: HeadFacialHair::Clean,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::RoundGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.10, 0.11, 0.15]),
                pupil: Some([0.14, 0.12, 0.12]),
                blush: Some(LIP_NATURAL_M),
                accessory: Some([0.74, 0.78, 0.86]),
                rim: Some([0.58, 0.80, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "oscar_head",
            display_name: "Oscar",
            group: "heads-male",
            tags: &["heads"],
            description: "Warm tan skin, sandy-blonde undercut, aviator shades, light stubble",
            gender: HeadGender::Male,
            face_width: 0.84,
            jaw_strength: 0.65,
            hair: HeadHair::UndercutSharp,
            facial_hair: HeadFacialHair::Stubble,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::Shades,
            colors: CharacterColors {
                skin: Some(SKIN_TAN),
                hair: Some([0.76, 0.62, 0.36]),
                blush: Some(LIP_NATURAL_M),
                accessory: Some([0.92, 0.78, 0.34]),
                rim: Some([1.0, 0.78, 0.42]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "tariq_head",
            display_name: "Tariq",
            group: "heads-male",
            tags: &["heads"],
            description: "Warm olive-bronze skin, wavy dark hair, manicured full beard",
            gender: HeadGender::Male,
            face_width: 0.85,
            jaw_strength: 0.68,
            hair: HeadHair::SidePartNeat,
            facial_hair: HeadFacialHair::TrimmedBeard,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_TAN),
                hair: Some([0.14, 0.11, 0.10]),
                pupil: Some([0.22, 0.14, 0.09]),
                blush: Some(LIP_NATURAL_M),
                rim: Some([0.88, 0.74, 0.56]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "finn_head",
            display_name: "Finn",
            group: "heads-male",
            tags: &["heads"],
            description: "Auburn hair under a folded knit navy beanie with neat goatee",
            gender: HeadGender::Male,
            face_width: 0.83,
            jaw_strength: 0.52,
            hair: HeadHair::TousledCrop,
            facial_hair: HeadFacialHair::Goatee,
            headwear: HeadwearStyle::KnitBeanie,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.64, 0.28, 0.14]),
                pupil: Some([0.22, 0.50, 0.36]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.16, 0.26, 0.46]),
                outfit_trim: Some([0.24, 0.36, 0.58]),
                rim: Some([0.56, 0.80, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "devon_head",
            display_name: "Devon",
            group: "heads-male",
            tags: &["heads"],
            description: "Rich brown skin, clean bald shaved head, bold goatee, studio headphones",
            gender: HeadGender::Male,
            face_width: 0.85,
            jaw_strength: 0.72,
            hair: HeadHair::BaldClean,
            facial_hair: HeadFacialHair::Goatee,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::Headphones,
            colors: CharacterColors {
                skin: Some(SKIN_BROWN),
                hair: Some([0.10, 0.08, 0.08]),
                pupil: Some([0.16, 0.11, 0.08]),
                blush: Some(LIP_DEEP),
                accessory: Some([0.18, 0.20, 0.26]),
                accent: Some([0.18, 0.90, 0.98]),
                rim: Some([0.38, 0.88, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "arthur_head",
            display_name: "Arthur",
            group: "heads-male",
            tags: &["heads"],
            description: "Distinguished elder with swept silver hair, full silver beard, round glasses",
            gender: HeadGender::Male,
            face_width: 0.85,
            jaw_strength: 0.64,
            hair: HeadHair::SilverSwept,
            facial_hair: HeadFacialHair::FullBeard,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::RoundGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.84, 0.86, 0.90]),
                pupil: Some([0.24, 0.44, 0.62]),
                blush: Some(LIP_NATURAL_M),
                accessory: Some([0.74, 0.72, 0.66]),
                rim: Some([0.76, 0.86, 1.0]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "rafael_head",
            display_name: "Rafael",
            group: "heads-male",
            tags: &["heads"],
            description: "Sun-tanned sporty look with crimson baseball cap and sharp goatee",
            gender: HeadGender::Male,
            face_width: 0.84,
            jaw_strength: 0.62,
            hair: HeadHair::SidePartNeat,
            facial_hair: HeadFacialHair::Goatee,
            headwear: HeadwearStyle::BaseballCap,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_TAN),
                hair: Some([0.16, 0.12, 0.10]),
                pupil: Some([0.24, 0.16, 0.10]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.74, 0.16, 0.20]),
                outfit_trim: Some([0.18, 0.18, 0.24]),
                accent: Some([0.96, 0.96, 0.98]),
                rim: Some([1.0, 0.56, 0.48]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "viktor_head",
            display_name: "Viktor",
            group: "heads-male",
            tags: &["heads"],
            description: "Sharp slicked undercut, classic sculpted mustache, stoic gaze",
            gender: HeadGender::Male,
            face_width: 0.84,
            jaw_strength: 0.75,
            hair: HeadHair::UndercutSharp,
            facial_hair: HeadFacialHair::Mustache,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_PORCELAIN),
                hair: Some([0.28, 0.20, 0.14]),
                pupil: Some([0.24, 0.42, 0.54]),
                blush: Some(LIP_NATURAL_M),
                rim: Some([0.66, 0.82, 0.98]),
                ..Default::default()
            },
        },
        HumanHeadAvatar {
            id: "samir_head",
            display_name: "Samir",
            group: "heads-male",
            tags: &["heads"],
            description: "Caramel skin, thick medium wavy dark hair, trimmed beard, warm eyes",
            gender: HeadGender::Male,
            face_width: 0.84,
            jaw_strength: 0.60,
            hair: HeadHair::SweptWavy,
            facial_hair: HeadFacialHair::TrimmedBeard,
            headwear: HeadwearStyle::None,
            accessory: HeadAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_CARAMEL),
                hair: Some([0.12, 0.09, 0.08]),
                pupil: Some([0.22, 0.14, 0.09]),
                blush: Some(LIP_DEEP),
                rim: Some([0.96, 0.76, 0.52]),
                ..Default::default()
            },
        },
    ]
}
