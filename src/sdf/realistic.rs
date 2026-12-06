//! 24 realistic half-body 3D human portraits (12 female + 12 male) with true anatomical
//! proportions: sculpted brow ridge, orbital sockets, nasal bridge & nostrils, 3D sculpted lips,
//! cheekbones, collarbones, realistic hairstyles, facial hair, and contemporary outfits.

use glam::Vec3;

use super::material::{CharacterColors, MaterialId, PaletteKind, SdfHit};
use super::plugin::{CharacterPlugin, CharacterPose};
use super::{
    ellipsoid_surface_z, hit_smin, hit_ssub, sd_capsule, sd_ellipsoid, sd_round_cone,
    sd_rounded_box, sd_sphere, sd_torus_z, smin,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HumanBuild {
    Female,
    Male,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealHair {
    ShoulderWaves,
    LongLayered,
    PartedBob,
    CurlyAfro,
    HighBun,
    ShortPixie,
    ShortFade,
    TexturedCrop,
    SidePartClassic,
    SweptExecutive,
    WavyMedium,
    ShoulderFlow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeardStyle {
    Clean,
    Stubble,
    TrimmedBeard,
    FullBeard,
    Goatee,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealOutfit {
    BlazerTie,
    BlazerBlouse,
    Turtleneck,
    SilkVNeck,
    LeatherJacket,
    DoctorCoat,
    StudioHoodie,
    EveningOffShoulder,
    CardiganScarf,
    ZipAthletic,
    BomberShearling,
    DenimJacket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealAccessory {
    None,
    RoundGlasses,
    RectGlasses,
    StudioHeadphones,
    PearlNecklace,
    GoldEarrings,
    GoldChoker,
}

/// Declarative definition for a realistic half-body 3D human avatar.
#[derive(Debug, Clone)]
pub struct RealisticCharacter {
    pub id: &'static str,
    pub display_name: &'static str,
    pub group: &'static str,
    pub tags: &'static [&'static str],
    pub description: &'static str,
    pub build: HumanBuild,
    pub hair: RealHair,
    pub beard: BeardStyle,
    pub outfit: RealOutfit,
    pub accessory: RealAccessory,
    pub colors: CharacterColors,
}

impl RealisticCharacter {
    /// Anatomical half-body torso: neck, collarbones, sculpted shoulders, upper arms, chest & outfit.
    #[inline(always)]
    fn eval_body(&self, p: Vec3, pose: &CharacterPose) -> SdfHit {
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let breath = (pose.time * 2.1).sin() * 0.012;

        let (neck_r, shoulder_x, chest_w, chest_d, arm_r) = match self.build {
            HumanBuild::Female => (0.165, 0.72, 0.56, 0.32, 0.185),
            HumanBuild::Male => (0.225, 0.96, 0.76, 0.38, 0.245),
        };

        let neck = sd_capsule(
            p,
            Vec3::new(0.0, 0.12, -0.04),
            Vec3::new(0.0, -0.36, -0.02),
            neck_r,
        );
        let trap = sd_capsule(
            qx,
            Vec3::new(0.10, -0.24, -0.04),
            Vec3::new(shoulder_x, -0.52, -0.04),
            if self.build == HumanBuild::Female {
                0.15
            } else {
                0.20
            },
        );
        let torso = sd_ellipsoid(
            p,
            Vec3::new(0.0, -0.96, -0.02 + breath),
            Vec3::new(chest_w, 0.68, chest_d),
        );
        let arm = sd_capsule(
            qx,
            Vec3::new(shoulder_x, -0.52, -0.04),
            Vec3::new(shoulder_x + 0.12, -1.54, -0.02),
            arm_r,
        );

        let mut body_d = smin(neck, trap, 0.13);
        body_d = smin(body_d, torso, 0.18);
        body_d = smin(body_d, arm, 0.13);

        // Subtle anatomical clavicle (collarbone) definition
        let clavicle = sd_capsule(
            qx,
            Vec3::new(0.08, -0.38, 0.16),
            Vec3::new(shoulder_x * 0.72, -0.42, 0.06),
            0.045,
        );
        body_d = smin(body_d, clavicle, 0.06);

        // Natural anatomical chest contours
        if self.build == HumanBuild::Female {
            let chest = sd_ellipsoid(
                qx,
                Vec3::new(0.23, -0.80, 0.20 + breath),
                Vec3::new(0.25, 0.23, 0.22),
            );
            body_d = smin(body_d, chest, 0.15);
        } else {
            let pecs = sd_rounded_box(
                p,
                Vec3::new(0.0, -0.74, 0.14 + breath),
                Vec3::new(0.58, 0.22, 0.21),
                0.12,
            );
            body_d = smin(body_d, pecs, 0.15);
        }

        // Cover full shoulder slope cleanly (only neck column & front V-neck show skin)
        let shoulder_covered = p.y < -0.34 || qx.x > neck_r + 0.05;
        let on_outfit = match self.outfit {
            RealOutfit::EveningOffShoulder => p.y < -0.62,
            RealOutfit::SilkVNeck | RealOutfit::BlazerBlouse => {
                shoulder_covered && !(p.y > -0.76 && qx.x < (p.y + 0.76) * 0.56 && p.z > 0.04)
            }
            RealOutfit::BlazerTie | RealOutfit::DoctorCoat | RealOutfit::CardiganScarf => {
                shoulder_covered && !(p.y > -0.64 && qx.x < (p.y + 0.64) * 0.54 && p.z > 0.05)
            }
            RealOutfit::LeatherJacket | RealOutfit::DenimJacket | RealOutfit::BomberShearling => {
                shoulder_covered && !(p.y > -0.58 && qx.x < (p.y + 0.58) * 0.52 && p.z > 0.05)
            }
            RealOutfit::Turtleneck | RealOutfit::StudioHoodie | RealOutfit::ZipAthletic => {
                p.y < -0.24 || qx.x > neck_r + 0.04
            }
        };

        let mut hit = SdfHit::new(
            body_d,
            if on_outfit {
                MaterialId::Outfit
            } else {
                MaterialId::Skin
            },
        );

        hit = self.add_outfit_details(hit, p, qx, shoulder_x, breath);
        hit
    }

    #[inline(always)]
    fn add_outfit_details(
        &self,
        mut hit: SdfHit,
        p: Vec3,
        qx: Vec3,
        shoulder_x: f32,
        breath: f32,
    ) -> SdfHit {
        match self.outfit {
            RealOutfit::BlazerTie => {
                let shirt = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.56, 0.22 + breath),
                    Vec3::new(0.24, 0.24, 0.14),
                );
                let collar = sd_capsule(
                    qx,
                    Vec3::new(0.08, -0.44, 0.24),
                    Vec3::new(0.22, -0.30, 0.14),
                    0.05,
                );
                let lapel = sd_capsule(
                    qx,
                    Vec3::new(0.16, -0.92, 0.32 + breath),
                    Vec3::new(0.34, -0.34, 0.16),
                    0.075,
                );
                let tie = sd_round_cone(
                    p,
                    Vec3::new(0.0, -0.42, 0.30 + breath),
                    Vec3::new(0.0, -1.04, 0.36 + breath),
                    0.045,
                    0.082,
                );
                hit = hit_smin(hit, shirt, MaterialId::OutfitTrim, 0.03);
                hit = hit_smin(hit, collar, MaterialId::OutfitTrim, 0.02);
                hit = hit_smin(hit, lapel, MaterialId::Outfit, 0.03);
                hit_smin(hit, tie, MaterialId::Accent, 0.02)
            }

            RealOutfit::BlazerBlouse => {
                let blouse = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.82, 0.22 + breath),
                    Vec3::new(0.28, 0.34, 0.18),
                );
                let lapel = sd_capsule(
                    qx,
                    Vec3::new(0.18, -0.94, 0.32 + breath),
                    Vec3::new(0.34, -0.36, 0.14),
                    0.075,
                );
                hit = hit_smin(hit, blouse, MaterialId::OutfitTrim, 0.03);
                hit_smin(hit, lapel, MaterialId::Outfit, 0.03)
            }

            RealOutfit::Turtleneck => {
                let neck_rib = sd_capsule(
                    p,
                    Vec3::new(0.0, -0.14, -0.02),
                    Vec3::new(0.0, -0.38, -0.02),
                    if self.build == HumanBuild::Female {
                        0.21
                    } else {
                        0.265
                    },
                );
                let fold = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.02, p.y + 0.18),
                    Vec3::ZERO,
                    if self.build == HumanBuild::Female {
                        0.19
                    } else {
                        0.24
                    },
                    0.048,
                );
                hit = hit_smin(hit, neck_rib, MaterialId::Outfit, 0.04);
                hit_smin(hit, fold, MaterialId::Outfit, 0.03)
            }

            RealOutfit::SilkVNeck => {
                let trim = sd_capsule(
                    qx,
                    Vec3::new(0.0, -0.78, 0.34 + breath),
                    Vec3::new(0.26, -0.36, 0.16),
                    0.042,
                );
                hit_smin(hit, trim, MaterialId::OutfitTrim, 0.025)
            }

            RealOutfit::LeatherJacket | RealOutfit::DenimJacket => {
                let tee = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.76, 0.22 + breath),
                    Vec3::new(0.32, 0.36, 0.18),
                );
                let collar = sd_capsule(
                    qx,
                    Vec3::new(0.22, -0.74, 0.34 + breath),
                    Vec3::new(0.36, -0.32, 0.16),
                    0.09,
                );
                let zip = sd_capsule(
                    qx,
                    Vec3::new(0.24, -0.44, 0.34 + breath),
                    Vec3::new(0.20, -1.32, 0.34 + breath),
                    0.026,
                );
                hit = hit_smin(hit, tee, MaterialId::OutfitTrim, 0.03);
                hit = hit_smin(hit, collar, MaterialId::Outfit, 0.03);
                hit_smin(hit, zip, MaterialId::Accessory, 0.015)
            }

            RealOutfit::DoctorCoat => {
                let scrub = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.78, 0.22 + breath),
                    Vec3::new(0.30, 0.38, 0.18),
                );
                let lapel = sd_capsule(
                    qx,
                    Vec3::new(0.20, -0.96, 0.34 + breath),
                    Vec3::new(0.34, -0.34, 0.16),
                    0.08,
                );
                // Stethoscope tubing draped around neck!
                let steth = sd_capsule(
                    qx,
                    Vec3::new(0.22, -0.32, 0.18),
                    Vec3::new(0.28, -0.92, 0.36 + breath),
                    0.032,
                );
                let disc = sd_sphere(p, Vec3::new(0.28, -0.96, 0.38 + breath), 0.065);
                hit = hit_smin(hit, scrub, MaterialId::Accent, 0.03);
                hit = hit_smin(hit, lapel, MaterialId::Outfit, 0.03);
                hit = hit_smin(hit, steth, MaterialId::OutfitTrim, 0.015);
                hit_smin(hit, disc, MaterialId::Accessory, 0.015)
            }

            RealOutfit::StudioHoodie => {
                let roll = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.04, p.y + 0.34),
                    Vec3::ZERO,
                    if self.build == HumanBuild::Female {
                        0.30
                    } else {
                        0.35
                    },
                    0.11,
                );
                let cord = sd_capsule(
                    qx,
                    Vec3::new(0.14, -0.44, 0.32 + breath),
                    Vec3::new(0.15, -0.96, 0.36 + breath),
                    0.024,
                );
                hit = hit_smin(hit, roll, MaterialId::Outfit, 0.04);
                hit_smin(hit, cord, MaterialId::OutfitTrim, 0.015)
            }

            RealOutfit::EveningOffShoulder => {
                let drape = sd_capsule(
                    qx,
                    Vec3::new(0.18, -0.64, 0.32 + breath),
                    Vec3::new(shoulder_x + 0.10, -0.68, 0.04),
                    0.095,
                );
                hit_smin(hit, drape, MaterialId::OutfitTrim, 0.03)
            }

            RealOutfit::CardiganScarf => {
                let scarf = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.04, p.y + 0.32),
                    Vec3::ZERO,
                    0.28,
                    0.105,
                );
                let drape = sd_capsule(
                    p,
                    Vec3::new(-0.18, -0.42, 0.26),
                    Vec3::new(-0.26, -1.08, 0.34 + breath),
                    0.085,
                );
                hit = hit_smin(hit, scarf, MaterialId::OutfitTrim, 0.04);
                hit_smin(hit, drape, MaterialId::OutfitTrim, 0.04)
            }

            RealOutfit::ZipAthletic => {
                let collar = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.02, p.y + 0.22),
                    Vec3::ZERO,
                    0.26,
                    0.075,
                );
                let zip = sd_capsule(
                    p,
                    Vec3::new(0.0, -0.28, 0.26),
                    Vec3::new(0.0, -1.28, 0.36 + breath),
                    0.024,
                );
                let stripe = sd_capsule(
                    qx,
                    Vec3::new(shoulder_x * 0.70, -0.42, 0.02),
                    Vec3::new(shoulder_x + 0.12, -1.42, 0.02),
                    0.045,
                );
                hit = hit_smin(hit, collar, MaterialId::Outfit, 0.03);
                hit = hit_smin(hit, zip, MaterialId::Accessory, 0.015);
                hit_smin(hit, stripe, MaterialId::OutfitTrim, 0.02)
            }

            RealOutfit::BomberShearling => {
                let fur_collar = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.05, p.y + 0.30),
                    Vec3::ZERO,
                    0.34,
                    0.12,
                );
                let zip = sd_capsule(
                    p,
                    Vec3::new(0.0, -0.40, 0.34 + breath),
                    Vec3::new(0.0, -1.30, 0.36 + breath),
                    0.028,
                );
                hit = hit_smin(hit, fur_collar, MaterialId::OutfitTrim, 0.05);
                hit_smin(hit, zip, MaterialId::Accessory, 0.015)
            }
        }
    }

    /// True-proportion anatomical human head sculptor.
    #[inline(always)]
    fn eval_head(&self, p: Vec3, pose: &CharacterPose) -> SdfHit {
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let is_male = self.build == HumanBuild::Male;

        // 1. Cranium + anatomical jawline + chin
        let radii = if is_male {
            Vec3::new(0.84, 1.02, 0.92)
        } else {
            Vec3::new(0.80, 0.98, 0.88)
        };
        let cranium = sd_ellipsoid(p, Vec3::new(0.0, 0.16, -0.06), radii);
        let jaw = sd_round_cone(
            p,
            Vec3::new(0.0, -0.78, 0.06),
            Vec3::new(0.0, 0.08, -0.02),
            if is_male { 0.36 } else { 0.26 },
            radii.x * 0.86,
        );
        let chin = sd_ellipsoid(
            p,
            Vec3::new(0.0, -0.80, 0.24),
            if is_male {
                Vec3::new(0.28, 0.18, 0.22)
            } else {
                Vec3::new(0.21, 0.15, 0.19)
            },
        );
        // Sculpted cheekbones (zygomatic fullness) & brow ridge
        let cheek = sd_ellipsoid(
            qx,
            Vec3::new(0.48, -0.08, 0.48),
            Vec3::new(0.30, 0.24, 0.28),
        );
        let brow_ridge = sd_capsule(
            p,
            Vec3::new(-0.46, 0.27, 0.72),
            Vec3::new(0.46, 0.27, 0.72),
            if is_male { 0.105 } else { 0.075 },
        );

        let mut head_d = smin(cranium, jaw, 0.22);
        head_d = smin(head_d, chin, 0.14);
        head_d = smin(head_d, cheek, 0.18);
        head_d = smin(head_d, brow_ridge, 0.10);

        // Realistic ears at eye-to-nose vertical span
        let ear = sd_ellipsoid(
            qx,
            Vec3::new(radii.x * 0.96, -0.04, -0.06),
            Vec3::new(0.11, 0.23, 0.12),
        );
        head_d = smin(head_d, ear, 0.05);

        let mut hit = SdfHit::new(head_d, MaterialId::Skin);

        // 2. Recessed realistic orbital sockets + almond human eyes
        let eye_x = 0.30;
        let eye_y = 0.10;
        let eye_w = if is_male { 0.155 } else { 0.168 };
        let eye_h = if is_male { 0.082 } else { 0.096 };
        let ez = ellipsoid_surface_z(eye_x, eye_y, radii) * 0.90;

        for (sign, blink) in [(-1.0_f32, pose.blink_l), (1.0_f32, pose.blink_r)] {
            let ex = sign * eye_x;
            let socket = sd_ellipsoid(
                p,
                Vec3::new(ex, eye_y, ez + 0.04),
                Vec3::new(eye_w * 1.32, eye_h * 1.45, 0.16),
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
                        ex + pose.look_x * 0.75,
                        eye_y + pose.look_y * 0.65 * open,
                        ez + 0.095,
                    ),
                    eye_h * 0.86,
                );
                hit = hit_smin(hit, iris, MaterialId::Pupil, 0.01);
            }

            // Upper eyelid crease / lash line
            let lid = sd_capsule(
                p,
                Vec3::new(ex - eye_w * 0.92, eye_y + eye_h * 0.78 * open, ez + 0.08),
                Vec3::new(ex + eye_w * 0.92, eye_y + eye_h * 0.72 * open, ez + 0.07),
                if is_male { 0.022 } else { 0.026 },
            );
            hit = hit_smin(hit, lid, MaterialId::Hair, 0.012);

            // Natural realistic eyebrows following the brow ridge
            let by = eye_y + 0.18 + pose.eyebrow_raise * 0.08 + sign * pose.eyebrow_asym * 0.05;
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

        // 3. Sculpted anatomical 3D nose (bridge + tip + nostril wings)
        let bridge = sd_round_cone(
            p,
            Vec3::new(0.0, 0.15, 0.78),
            Vec3::new(0.0, -0.17, if is_male { 0.98 } else { 0.95 }),
            0.068,
            if is_male { 0.088 } else { 0.072 },
        );
        let nostrils = sd_ellipsoid(
            qx,
            Vec3::new(0.078, -0.19, 0.86),
            Vec3::new(0.068, 0.055, 0.068),
        );
        hit = hit_smin(hit, bridge, MaterialId::Skin, 0.055);
        hit = hit_smin(hit, nostrils, MaterialId::Skin, 0.035);

        // 4. Sculpted 3D lips + lip-synced mouth cavity
        let mouth_y = -0.46;
        let mw = (0.22 * pose.mouth_width_factor).max(0.10);
        let mh = 0.028 + pose.mouth_open * 0.18;
        let mz = ellipsoid_surface_z(0.0, mouth_y, radii) * 0.92;
        let mut pm = p;
        let nx = (pm.x / mw.max(0.08)).clamp(-1.3, 1.3);
        pm.y -= pose.smile * 0.095 * nx * nx;

        // Upper & lower sculpted lips (natural lip shade via MaterialId::Blush)
        let upper_lip = sd_capsule(
            pm,
            Vec3::new(-mw * 0.85, mouth_y + mh + 0.032, mz - 0.02),
            Vec3::new(mw * 0.85, mouth_y + mh + 0.032, mz - 0.02),
            if is_male { 0.038 } else { 0.048 },
        );
        let lower_lip = sd_capsule(
            pm,
            Vec3::new(-mw * 0.72, mouth_y - mh - 0.038, mz - 0.01),
            Vec3::new(mw * 0.72, mouth_y - mh - 0.038, mz - 0.01),
            if is_male { 0.042 } else { 0.056 },
        );
        hit = hit_smin(hit, upper_lip, MaterialId::Blush, 0.03);
        hit = hit_smin(hit, lower_lip, MaterialId::Blush, 0.03);

        let cavity = sd_ellipsoid(
            pm,
            Vec3::new(0.0, mouth_y, mz + 0.01),
            Vec3::new(mw, mh, 0.18),
        );
        hit = hit_ssub(hit, cavity, MaterialId::Mouth, 0.04);

        // 5. Realistic facial hair (beards / stubble / goatee)
        hit = self.add_beard(hit, p, qx, pose);

        // 6. Realistic hairstyle & headwear/accessories
        hit = self.add_hair(hit, p, qx, pose);
        self.add_head_accessory(hit, p, qx)
    }

    #[inline(always)]
    fn add_beard(&self, mut hit: SdfHit, p: Vec3, qx: Vec3, pose: &CharacterPose) -> SdfHit {
        match self.beard {
            BeardStyle::Clean => hit,
            BeardStyle::Stubble => {
                let jaw_stub =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.66, 0.16), Vec3::new(0.68, 0.34, 0.68))
                        .max(p.y + 0.38);
                hit_smin(hit, jaw_stub, MaterialId::Hair, 0.05)
            }
            BeardStyle::TrimmedBeard => {
                let jaw_b = sd_round_cone(
                    p,
                    Vec3::new(0.0, -0.84, 0.10),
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
                    sd_ellipsoid(p, Vec3::new(0.0, -0.82, 0.24), Vec3::new(0.38, 0.24, 0.30));
                hit = hit_smin(hit, jaw_b, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, chin_b, MaterialId::Hair, 0.06);
                hit_smin(hit, stache, MaterialId::Hair, 0.03)
            }
            BeardStyle::FullBeard => {
                let beard = sd_round_cone(
                    p,
                    Vec3::new(0.0, -1.04, 0.16),
                    Vec3::new(0.0, -0.22, 0.0),
                    0.46,
                    0.82,
                )
                .max(p.y + 0.26);
                let stache = sd_capsule(
                    qx,
                    Vec3::new(0.04, -0.34, 0.82),
                    Vec3::new(0.32, -0.42 - pose.mouth_open * 0.04, 0.72),
                    0.072,
                );
                hit = hit_smin(hit, beard, MaterialId::Hair, 0.06);
                hit_smin(hit, stache, MaterialId::Hair, 0.03)
            }
            BeardStyle::Goatee => {
                let chin_g = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.82 - pose.mouth_open * 0.08, 0.32),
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
        }
    }

    #[inline(always)]
    fn add_hair(&self, mut hit: SdfHit, p: Vec3, qx: Vec3, pose: &CharacterPose) -> SdfHit {
        let sway = (pose.time * 1.8).sin() * 0.025;
        match self.hair {
            RealHair::ShoulderWaves => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.14), Vec3::new(0.94, 0.94, 0.96));
                let waves = sd_round_cone(
                    qx,
                    Vec3::new(0.78, 0.36, -0.02),
                    Vec3::new(0.92 + sway, -1.02, 0.04),
                    0.28,
                    0.22,
                );
                let back =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.38, -0.52), Vec3::new(0.92, 0.96, 0.46));
                let part = sd_capsule(
                    p,
                    Vec3::new(-0.34, 0.84, 0.42),
                    Vec3::new(0.68, 0.46, 0.50),
                    0.22,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, waves, MaterialId::Hair, 0.10);
                hit = hit_smin(hit, back, MaterialId::Hair, 0.12);
                hit_smin(hit, part, MaterialId::Hair, 0.06)
            }

            RealHair::LongLayered => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.14), Vec3::new(0.94, 0.92, 0.96));
                let drape = sd_round_cone(
                    qx,
                    Vec3::new(0.76, 0.42, 0.0),
                    Vec3::new(0.88 + sway, -1.38, 0.12),
                    0.26,
                    0.18,
                );
                let back =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.52, -0.54), Vec3::new(0.94, 1.18, 0.48));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, drape, MaterialId::Hair, 0.10);
                hit_smin(hit, back, MaterialId::Hair, 0.12)
            }

            RealHair::PartedBob => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.12), Vec3::new(0.94, 0.94, 0.96));
                let bob = sd_capsule(
                    qx,
                    Vec3::new(0.78, 0.36, 0.04),
                    Vec3::new(0.76, -0.62, 0.16),
                    0.22,
                );
                let sweep = sd_capsule(
                    p,
                    Vec3::new(-0.32, 0.80, 0.48),
                    Vec3::new(0.66, 0.54, 0.50),
                    0.18,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, bob, MaterialId::Hair, 0.09);
                hit_smin(hit, sweep, MaterialId::Hair, 0.06)
            }

            RealHair::CurlyAfro => {
                // Sculpted voluminous natural curly coils framing the face!
                let halo =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.32, -0.18), Vec3::new(1.28, 1.24, 1.14));
                let side_puff = sd_sphere(qx, Vec3::new(0.96, 0.36, -0.12), 0.54);
                let top_puff = sd_sphere(qx, Vec3::new(0.46, 0.98, -0.10), 0.50);
                let lower_puff = sd_sphere(qx, Vec3::new(0.94, -0.26, -0.14), 0.46);
                let crown = smin(
                    smin(halo, side_puff, 0.22),
                    smin(top_puff, lower_puff, 0.22),
                    0.22,
                );
                // Carve face opening cleanly so features stay fully lit
                let face_open =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.06, 0.48), Vec3::new(0.84, 0.96, 0.72));
                let afro = super::ssub(face_open, crown, 0.10);
                hit_smin(hit, afro, MaterialId::Hair, 0.05)
            }

            RealHair::HighBun => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.28, -0.12), Vec3::new(0.88, 0.88, 0.92));
                let bun = sd_sphere(p, Vec3::new(0.0, 1.18, -0.34), 0.42);
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.06);
                hit_smin(hit, bun, MaterialId::Hair, 0.08)
            }

            RealHair::ShortPixie => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.32, -0.10), Vec3::new(0.90, 0.88, 0.94));
                let sweep = sd_round_cone(
                    p,
                    Vec3::new(-0.46, 0.84, 0.28),
                    Vec3::new(0.76, 0.50, 0.48),
                    0.26,
                    0.12,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit_smin(hit, sweep, MaterialId::Hair, 0.06)
            }

            RealHair::ShortFade => {
                // Clean short barber fade with crisp top volume
                let top = sd_rounded_box(
                    p,
                    Vec3::new(0.0, 0.76, -0.04),
                    Vec3::new(0.74, 0.32, 0.78),
                    0.26,
                );
                let back =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.22), Vec3::new(0.86, 0.76, 0.82));
                hit = hit_smin(hit, back, MaterialId::Hair, 0.06);
                hit_smin(hit, top, MaterialId::Hair, 0.08)
            }

            RealHair::TexturedCrop => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.36, -0.10), Vec3::new(0.92, 0.86, 0.96));
                let quiff =
                    sd_ellipsoid(p, Vec3::new(0.04, 0.94, 0.24), Vec3::new(0.72, 0.28, 0.56));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit_smin(hit, quiff, MaterialId::Hair, 0.08)
            }

            RealHair::SidePartClassic => {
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

            RealHair::SweptExecutive => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.16), Vec3::new(0.94, 0.88, 0.98));
                let sweep = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.84, 0.26),
                    Vec3::new(0.0, 1.04, -0.54),
                    0.48,
                    0.30,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit_smin(hit, sweep, MaterialId::Hair, 0.08)
            }

            RealHair::WavyMedium => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.12), Vec3::new(0.96, 0.90, 0.98));
                let side = sd_capsule(
                    qx,
                    Vec3::new(0.82, 0.44, -0.02),
                    Vec3::new(0.86, -0.26, 0.04),
                    0.22,
                );
                let top = sd_ellipsoid(p, Vec3::new(0.0, 0.96, 0.06), Vec3::new(0.76, 0.28, 0.66));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, side, MaterialId::Hair, 0.09);
                hit_smin(hit, top, MaterialId::Hair, 0.08)
            }

            RealHair::ShoulderFlow => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.30, -0.14), Vec3::new(0.94, 0.90, 0.96));
                let flow = sd_round_cone(
                    qx,
                    Vec3::new(0.80, 0.36, -0.04),
                    Vec3::new(0.92 + sway, -0.88, -0.04),
                    0.25,
                    0.18,
                );
                let back =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.30, -0.52), Vec3::new(0.90, 0.86, 0.46));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.07);
                hit = hit_smin(hit, flow, MaterialId::Hair, 0.09);
                hit_smin(hit, back, MaterialId::Hair, 0.10)
            }
        }
    }

    #[inline(always)]
    fn add_head_accessory(&self, mut hit: SdfHit, p: Vec3, qx: Vec3) -> SdfHit {
        match self.accessory {
            RealAccessory::None | RealAccessory::PearlNecklace | RealAccessory::GoldChoker => hit,
            RealAccessory::RoundGlasses => {
                let rim = sd_torus_z(qx, Vec3::new(0.31, 0.10, 0.86), 0.20, 0.024);
                let bridge = sd_capsule(
                    p,
                    Vec3::new(-0.11, 0.12, 0.86),
                    Vec3::new(0.11, 0.12, 0.86),
                    0.020,
                );
                hit = hit_smin(hit, rim, MaterialId::Accessory, 0.01);
                hit_smin(hit, bridge, MaterialId::Accessory, 0.01)
            }
            RealAccessory::RectGlasses => {
                let outer = sd_rounded_box(
                    qx,
                    Vec3::new(0.32, 0.10, 0.86),
                    Vec3::new(0.22, 0.14, 0.03),
                    0.03,
                );
                let inner = sd_rounded_box(
                    qx,
                    Vec3::new(0.32, 0.10, 0.86),
                    Vec3::new(0.18, 0.10, 0.08),
                    0.02,
                );
                let frame = super::ssub(inner, outer, 0.005);
                let bridge = sd_capsule(
                    p,
                    Vec3::new(-0.10, 0.12, 0.86),
                    Vec3::new(0.10, 0.12, 0.86),
                    0.022,
                );
                hit = hit_smin(hit, frame, MaterialId::Accessory, 0.01);
                hit_smin(hit, bridge, MaterialId::Accessory, 0.01)
            }
            RealAccessory::StudioHeadphones => {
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
            RealAccessory::GoldEarrings => {
                let stud = sd_sphere(qx, Vec3::new(0.84, -0.24, 0.00), 0.065);
                hit_smin(hit, stud, MaterialId::Accessory, 0.01)
            }
        }
    }

    #[inline(always)]
    fn add_neck_accessory(&self, hit: SdfHit, p: Vec3) -> SdfHit {
        match self.accessory {
            RealAccessory::PearlNecklace => {
                let chain = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.02, p.y + 0.34),
                    Vec3::ZERO,
                    0.24,
                    0.032,
                );
                hit_smin(hit, chain, MaterialId::Accessory, 0.015)
            }
            RealAccessory::GoldChoker => {
                let choker = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.02, p.y + 0.24),
                    Vec3::ZERO,
                    0.19,
                    0.032,
                );
                let pendant = sd_sphere(p, Vec3::new(0.0, -0.28, 0.22), 0.05);
                let hit = hit_smin(hit, choker, MaterialId::Accessory, 0.015);
                hit_smin(hit, pendant, MaterialId::Accent, 0.015)
            }
            _ => hit,
        }
    }
}

impl CharacterPlugin for RealisticCharacter {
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
        1.0
    }

    fn colors(&self) -> Option<&CharacterColors> {
        Some(&self.colors)
    }

    fn handles_own_rotation(&self) -> bool {
        true
    }

    fn eval(&self, world_p: Vec3, pose: &CharacterPose) -> SdfHit {
        const HEAD_PIVOT: Vec3 = Vec3::new(0.0, 0.50, 0.0);
        const HEAD_SCALE: f32 = 0.58;

        let p_torso = pose.torso_rot_inv * (world_p - Vec3::new(0.0, -0.06, 0.0));
        let mut torso_hit = self.eval_body(p_torso, pose);
        torso_hit = self.add_neck_accessory(torso_hit, p_torso);

        if world_p.y < -0.60 {
            return torso_hit;
        }

        let p_head = (pose.head_rot_inv * (world_p - HEAD_PIVOT)) / HEAD_SCALE;
        let mut head_hit = self.eval_head(p_head, pose);
        head_hit.dist *= HEAD_SCALE;

        hit_smin(torso_hit, head_hit.dist, head_hit.mat, 0.05)
    }
}

// Authentic diverse human skin tones & natural lip shades
const SKIN_PORCELAIN: [f32; 3] = [0.95, 0.84, 0.78];
const SKIN_FAIR: [f32; 3] = [0.92, 0.76, 0.65];
const SKIN_OLIVE: [f32; 3] = [0.82, 0.65, 0.50];
const SKIN_TAN: [f32; 3] = [0.76, 0.56, 0.42];
const SKIN_CARAMEL: [f32; 3] = [0.64, 0.44, 0.30];
const SKIN_BROWN: [f32; 3] = [0.46, 0.30, 0.20];
const SKIN_DEEP: [f32; 3] = [0.32, 0.20, 0.14];

const LIP_ROSE: [f32; 3] = [0.76, 0.38, 0.40];
const LIP_BERRY: [f32; 3] = [0.66, 0.24, 0.30];
const LIP_NATURAL_F: [f32; 3] = [0.78, 0.48, 0.46];
const LIP_NATURAL_M: [f32; 3] = [0.68, 0.46, 0.42];
const LIP_DEEP: [f32; 3] = [0.46, 0.26, 0.24];

/// Build all 24 realistic half-body human portraits (12 female + 12 male).
pub fn builtin_realistic_characters() -> Vec<RealisticCharacter> {
    let mut out = Vec::with_capacity(24);
    out.extend(builtin_realistic_female());
    out.extend(builtin_realistic_male());
    out
}

/// 12 Realistic Half-Body Female Avatars (`realistic-female`).
pub fn builtin_realistic_female() -> Vec<RealisticCharacter> {
    vec![
        RealisticCharacter {
            id: "elena_exec",
            display_name: "Elena (Executive)",
            group: "realistic-female",
            tags: &["realistic", "professional"],
            description: "Chestnut waves, tailored charcoal blazer, ivory blouse, pearl necklace",
            build: HumanBuild::Female,
            hair: RealHair::ShoulderWaves,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::BlazerBlouse,
            accessory: RealAccessory::PearlNecklace,
            colors: CharacterColors {
                skin: Some(SKIN_OLIVE),
                hair: Some([0.24, 0.15, 0.11]),
                pupil: Some([0.24, 0.18, 0.12]),
                blush: Some(LIP_ROSE),
                outfit: Some([0.20, 0.22, 0.28]),
                outfit_trim: Some([0.95, 0.94, 0.92]),
                accessory: Some([0.96, 0.95, 0.92]),
                rim: Some([0.62, 0.78, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "claire_anchor",
            display_name: "Claire (News Anchor)",
            group: "realistic-female",
            tags: &["realistic", "professional"],
            description: "Honey-blonde layered hair, royal-blue blazer, gold stud earrings",
            build: HumanBuild::Female,
            hair: RealHair::LongLayered,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::BlazerBlouse,
            accessory: RealAccessory::GoldEarrings,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.82, 0.66, 0.36]),
                pupil: Some([0.20, 0.44, 0.68]),
                blush: Some(LIP_ROSE),
                outfit: Some([0.16, 0.34, 0.68]),
                outfit_trim: Some([0.96, 0.96, 0.98]),
                accessory: Some([0.94, 0.78, 0.32]),
                rim: Some([0.74, 0.84, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "amara_tech",
            display_name: "Amara (Tech Lead)",
            group: "realistic-female",
            tags: &["realistic", "professional"],
            description: "Natural curly afro, rectangular glasses, burgundy knit turtleneck",
            build: HumanBuild::Female,
            hair: RealHair::CurlyAfro,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::Turtleneck,
            accessory: RealAccessory::RectGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_DEEP),
                hair: Some([0.10, 0.08, 0.08]),
                pupil: Some([0.14, 0.10, 0.08]),
                blush: Some(LIP_DEEP),
                outfit: Some([0.52, 0.14, 0.22]),
                accessory: Some([0.64, 0.42, 0.22]),
                rim: Some([0.92, 0.68, 0.48]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "mei_designer",
            display_name: "Mei (UX Designer)",
            group: "realistic-female",
            tags: &["realistic", "professional"],
            description: "Sleek jet-black parted bob, minimalist cream turtleneck, gold pendant",
            build: HumanBuild::Female,
            hair: RealHair::PartedBob,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::Turtleneck,
            accessory: RealAccessory::GoldChoker,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.10, 0.11, 0.15]),
                pupil: Some([0.14, 0.12, 0.12]),
                blush: Some(LIP_NATURAL_F),
                outfit: Some([0.90, 0.86, 0.78]),
                accessory: Some([0.94, 0.78, 0.30]),
                accent: Some([0.96, 0.84, 0.42]),
                rim: Some([0.82, 0.86, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "sofia_model",
            display_name: "Sofia (Editorial)",
            group: "realistic-female",
            tags: &["realistic", "glam"],
            description: "Long espresso waves, emerald off-shoulder evening top, gold choker",
            build: HumanBuild::Female,
            hair: RealHair::LongLayered,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::EveningOffShoulder,
            accessory: RealAccessory::GoldChoker,
            colors: CharacterColors {
                skin: Some(SKIN_TAN),
                hair: Some([0.16, 0.10, 0.08]),
                pupil: Some([0.28, 0.20, 0.12]),
                blush: Some(LIP_BERRY),
                outfit: Some([0.10, 0.46, 0.36]),
                outfit_trim: Some([0.14, 0.56, 0.44]),
                accessory: Some([0.96, 0.80, 0.30]),
                accent: Some([0.18, 0.82, 0.58]),
                rim: Some([0.96, 0.78, 0.52]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "priya_doctor",
            display_name: "Dr. Priya (Physician)",
            group: "realistic-female",
            tags: &["realistic", "professional"],
            description: "Neat dark high bun, white physician coat, teal scrubs, stethoscope",
            build: HumanBuild::Female,
            hair: RealHair::HighBun,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::DoctorCoat,
            accessory: RealAccessory::GoldEarrings,
            colors: CharacterColors {
                skin: Some(SKIN_CARAMEL),
                hair: Some([0.11, 0.09, 0.10]),
                pupil: Some([0.16, 0.12, 0.10]),
                blush: Some(LIP_ROSE),
                outfit: Some([0.95, 0.96, 0.98]),
                outfit_trim: Some([0.20, 0.24, 0.30]),
                accent: Some([0.14, 0.54, 0.58]),
                accessory: Some([0.82, 0.84, 0.88]),
                rim: Some([0.56, 0.86, 0.96]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "hannah_podcaster",
            display_name: "Hannah (Podcaster)",
            group: "realistic-female",
            tags: &["realistic"],
            description: "Auburn waves, over-ear studio headphones, slate-blue hoodie",
            build: HumanBuild::Female,
            hair: RealHair::ShoulderWaves,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::StudioHoodie,
            accessory: RealAccessory::StudioHeadphones,
            colors: CharacterColors {
                skin: Some(SKIN_PORCELAIN),
                hair: Some([0.62, 0.26, 0.16]),
                pupil: Some([0.20, 0.52, 0.36]),
                blush: Some(LIP_NATURAL_F),
                outfit: Some([0.24, 0.32, 0.44]),
                outfit_trim: Some([0.88, 0.90, 0.94]),
                accessory: Some([0.18, 0.20, 0.26]),
                accent: Some([0.24, 0.84, 0.96]),
                rim: Some([0.54, 0.82, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "nadia_architect",
            display_name: "Nadia (Architect)",
            group: "realistic-female",
            tags: &["realistic", "professional"],
            description: "Sleek high bun, thin round glasses, structured black turtleneck",
            build: HumanBuild::Female,
            hair: RealHair::HighBun,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::Turtleneck,
            accessory: RealAccessory::RoundGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_OLIVE),
                hair: Some([0.14, 0.12, 0.12]),
                pupil: Some([0.22, 0.16, 0.12]),
                blush: Some(LIP_ROSE),
                outfit: Some([0.14, 0.15, 0.18]),
                accessory: Some([0.84, 0.72, 0.36]),
                rim: Some([0.74, 0.80, 0.94]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "zoe_creative",
            display_name: "Zoe (Creative Dir.)",
            group: "realistic-female",
            tags: &["realistic"],
            description: "Short textured pixie cut, black leather moto jacket over white tee",
            build: HumanBuild::Female,
            hair: RealHair::ShortPixie,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::LeatherJacket,
            accessory: RealAccessory::GoldEarrings,
            colors: CharacterColors {
                skin: Some(SKIN_TAN),
                hair: Some([0.20, 0.14, 0.10]),
                pupil: Some([0.26, 0.18, 0.12]),
                blush: Some(LIP_BERRY),
                outfit: Some([0.14, 0.14, 0.18]),
                outfit_trim: Some([0.94, 0.94, 0.96]),
                accessory: Some([0.82, 0.84, 0.88]),
                rim: Some([0.82, 0.74, 0.98]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "freya_nordic",
            display_name: "Freya (Minimalist)",
            group: "realistic-female",
            tags: &["realistic"],
            description: "Porcelain complexion, long ash-blonde hair, cozy oatmeal knit",
            build: HumanBuild::Female,
            hair: RealHair::LongLayered,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::Turtleneck,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_PORCELAIN),
                hair: Some([0.88, 0.82, 0.68]),
                pupil: Some([0.24, 0.56, 0.78]),
                blush: Some(LIP_NATURAL_F),
                outfit: Some([0.76, 0.72, 0.66]),
                rim: Some([0.78, 0.88, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "carmen_singer",
            display_name: "Carmen (Vocalist)",
            group: "realistic-female",
            tags: &["realistic", "glam"],
            description: "Rich bronze skin, glossy dark waves, deep crimson V-neck gown",
            build: HumanBuild::Female,
            hair: RealHair::ShoulderWaves,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::SilkVNeck,
            accessory: RealAccessory::GoldEarrings,
            colors: CharacterColors {
                skin: Some(SKIN_BROWN),
                hair: Some([0.12, 0.08, 0.08]),
                pupil: Some([0.18, 0.12, 0.08]),
                blush: Some(LIP_BERRY),
                outfit: Some([0.66, 0.10, 0.18]),
                outfit_trim: Some([0.82, 0.20, 0.28]),
                accessory: Some([0.96, 0.80, 0.30]),
                rim: Some([1.0, 0.58, 0.48]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "evelyn_mentor",
            display_name: "Evelyn (Mentor)",
            group: "realistic-female",
            tags: &["realistic", "professional"],
            description: "Distinguished silver bob, reading glasses, navy cardigan and scarf",
            build: HumanBuild::Female,
            hair: RealHair::PartedBob,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::CardiganScarf,
            accessory: RealAccessory::RoundGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.82, 0.84, 0.88]),
                pupil: Some([0.26, 0.46, 0.62]),
                blush: Some(LIP_ROSE),
                outfit: Some([0.18, 0.26, 0.44]),
                outfit_trim: Some([0.84, 0.78, 0.70]),
                accessory: Some([0.72, 0.76, 0.84]),
                rim: Some([0.72, 0.84, 1.0]),
                ..Default::default()
            },
        },
    ]
}

/// 12 Realistic Half-Body Male Avatars (`realistic-male`).
pub fn builtin_realistic_male() -> Vec<RealisticCharacter> {
    vec![
        RealisticCharacter {
            id: "marcus_ceo",
            display_name: "Marcus (Executive)",
            group: "realistic-male",
            tags: &["realistic", "professional"],
            description: "Short fade, trimmed beard, tailored navy suit, burgundy silk tie",
            build: HumanBuild::Male,
            hair: RealHair::ShortFade,
            beard: BeardStyle::TrimmedBeard,
            outfit: RealOutfit::BlazerTie,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_DEEP),
                hair: Some([0.10, 0.09, 0.09]),
                pupil: Some([0.14, 0.10, 0.08]),
                blush: Some(LIP_DEEP),
                outfit: Some([0.14, 0.20, 0.36]),
                outfit_trim: Some([0.96, 0.96, 0.98]),
                accent: Some([0.62, 0.12, 0.20]),
                rim: Some([0.62, 0.78, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "liam_founder",
            display_name: "Liam (Tech Founder)",
            group: "realistic-male",
            tags: &["realistic", "professional"],
            description: "Textured brown crop, light stubble, minimalist charcoal turtleneck",
            build: HumanBuild::Male,
            hair: RealHair::TexturedCrop,
            beard: BeardStyle::Stubble,
            outfit: RealOutfit::Turtleneck,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.34, 0.22, 0.14]),
                pupil: Some([0.22, 0.46, 0.68]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.18, 0.20, 0.24]),
                rim: Some([0.68, 0.82, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "mateo_creative",
            display_name: "Mateo (Creative)",
            group: "realistic-male",
            tags: &["realistic"],
            description: "Wavy dark hair, full manicured beard, black leather jacket over tee",
            build: HumanBuild::Male,
            hair: RealHair::WavyMedium,
            beard: BeardStyle::FullBeard,
            outfit: RealOutfit::LeatherJacket,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_OLIVE),
                hair: Some([0.14, 0.10, 0.09]),
                pupil: Some([0.22, 0.16, 0.10]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.14, 0.14, 0.18]),
                outfit_trim: Some([0.90, 0.90, 0.92]),
                accessory: Some([0.78, 0.80, 0.86]),
                rim: Some([0.92, 0.72, 0.56]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "kenji_architect",
            display_name: "Kenji (Architect)",
            group: "realistic-male",
            tags: &["realistic", "professional"],
            description: "Side-parted jet-black hair, round metal glasses, slate blazer",
            build: HumanBuild::Male,
            hair: RealHair::SidePartClassic,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::BlazerTie,
            accessory: RealAccessory::RoundGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.10, 0.11, 0.15]),
                pupil: Some([0.14, 0.12, 0.12]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.24, 0.28, 0.36]),
                outfit_trim: Some([0.95, 0.96, 0.98]),
                accent: Some([0.18, 0.22, 0.28]),
                accessory: Some([0.76, 0.78, 0.84]),
                rim: Some([0.64, 0.82, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "david_anchor",
            display_name: "David (Broadcaster)",
            group: "realistic-male",
            tags: &["realistic", "professional"],
            description: "Classic swept chestnut hair, charcoal suit and sky-blue tie",
            build: HumanBuild::Male,
            hair: RealHair::SidePartClassic,
            beard: BeardStyle::Clean,
            outfit: RealOutfit::BlazerTie,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_TAN),
                hair: Some([0.28, 0.18, 0.12]),
                pupil: Some([0.22, 0.36, 0.52]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.20, 0.22, 0.26]),
                outfit_trim: Some([0.96, 0.97, 0.99]),
                accent: Some([0.24, 0.60, 0.92]),
                rim: Some([0.64, 0.82, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "omar_doctor",
            display_name: "Dr. Omar (Surgeon)",
            group: "realistic-male",
            tags: &["realistic", "professional"],
            description: "Short dark crop, trimmed beard, crisp white lab coat and stethoscope",
            build: HumanBuild::Male,
            hair: RealHair::TexturedCrop,
            beard: BeardStyle::TrimmedBeard,
            outfit: RealOutfit::DoctorCoat,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_OLIVE),
                hair: Some([0.12, 0.10, 0.10]),
                pupil: Some([0.18, 0.12, 0.09]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.95, 0.96, 0.98]),
                outfit_trim: Some([0.20, 0.22, 0.28]),
                accent: Some([0.16, 0.32, 0.58]),
                accessory: Some([0.82, 0.84, 0.88]),
                rim: Some([0.56, 0.84, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "alex_streamer",
            display_name: "Alex (Audio Eng.)",
            group: "realistic-male",
            tags: &["realistic"],
            description: "Auburn textured crop, studio headphones, olive zip hoodie",
            build: HumanBuild::Male,
            hair: RealHair::TexturedCrop,
            beard: BeardStyle::Stubble,
            outfit: RealOutfit::StudioHoodie,
            accessory: RealAccessory::StudioHeadphones,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.54, 0.26, 0.16]),
                pupil: Some([0.22, 0.48, 0.34]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.24, 0.32, 0.24]),
                outfit_trim: Some([0.86, 0.88, 0.84]),
                accessory: Some([0.16, 0.18, 0.22]),
                accent: Some([0.96, 0.54, 0.18]),
                rim: Some([0.94, 0.72, 0.46]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "vikram_prof",
            display_name: "Prof. Vikram",
            group: "realistic-male",
            tags: &["realistic", "professional"],
            description: "Salt-and-pepper swept hair, full beard, glasses, warm tweed blazer",
            build: HumanBuild::Male,
            hair: RealHair::SweptExecutive,
            beard: BeardStyle::FullBeard,
            outfit: RealOutfit::BlazerTie,
            accessory: RealAccessory::RectGlasses,
            colors: CharacterColors {
                skin: Some(SKIN_CARAMEL),
                hair: Some([0.36, 0.36, 0.40]),
                pupil: Some([0.16, 0.12, 0.09]),
                blush: Some(LIP_DEEP),
                outfit: Some([0.42, 0.34, 0.26]),
                outfit_trim: Some([0.94, 0.92, 0.88]),
                accent: Some([0.18, 0.38, 0.30]),
                accessory: Some([0.22, 0.20, 0.18]),
                rim: Some([0.92, 0.78, 0.56]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "noah_athlete",
            display_name: "Noah (Coach)",
            group: "realistic-male",
            tags: &["realistic"],
            description: "Clean short fade, athletic goatee, striped dark zip track jacket",
            build: HumanBuild::Male,
            hair: RealHair::ShortFade,
            beard: BeardStyle::Goatee,
            outfit: RealOutfit::ZipAthletic,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_TAN),
                hair: Some([0.16, 0.12, 0.10]),
                pupil: Some([0.22, 0.16, 0.10]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.14, 0.18, 0.26]),
                outfit_trim: Some([0.92, 0.94, 0.98]),
                accessory: Some([0.84, 0.86, 0.90]),
                rim: Some([0.46, 0.80, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "julian_silver",
            display_name: "Julian (Silver Fox)",
            group: "realistic-male",
            tags: &["realistic", "professional"],
            description: "Swept silver-white hair, groomed beard, charcoal cashmere coat & scarf",
            build: HumanBuild::Male,
            hair: RealHair::SweptExecutive,
            beard: BeardStyle::TrimmedBeard,
            outfit: RealOutfit::CardiganScarf,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.84, 0.86, 0.90]),
                pupil: Some([0.24, 0.46, 0.66]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.16, 0.18, 0.22]),
                outfit_trim: Some([0.56, 0.16, 0.22]),
                rim: Some([0.74, 0.86, 1.0]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "diego_musician",
            display_name: "Diego (Guitarist)",
            group: "realistic-male",
            tags: &["realistic"],
            description: "Shoulder-length dark hair, goatee, classic indigo denim jacket",
            build: HumanBuild::Male,
            hair: RealHair::ShoulderFlow,
            beard: BeardStyle::Goatee,
            outfit: RealOutfit::DenimJacket,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_BROWN),
                hair: Some([0.12, 0.09, 0.08]),
                pupil: Some([0.18, 0.12, 0.08]),
                blush: Some(LIP_DEEP),
                outfit: Some([0.20, 0.34, 0.56]),
                outfit_trim: Some([0.16, 0.16, 0.20]),
                accessory: Some([0.82, 0.72, 0.44]),
                rim: Some([0.92, 0.72, 0.48]),
                ..Default::default()
            },
        },
        RealisticCharacter {
            id: "ethan_pilot",
            display_name: "Ethan (Aviator)",
            group: "realistic-male",
            tags: &["realistic"],
            description: "Classic side-parted hair, dark aviator bomber jacket with shearling collar",
            build: HumanBuild::Male,
            hair: RealHair::SidePartClassic,
            beard: BeardStyle::Stubble,
            outfit: RealOutfit::BomberShearling,
            accessory: RealAccessory::None,
            colors: CharacterColors {
                skin: Some(SKIN_FAIR),
                hair: Some([0.42, 0.30, 0.18]),
                pupil: Some([0.20, 0.48, 0.64]),
                blush: Some(LIP_NATURAL_M),
                outfit: Some([0.28, 0.20, 0.14]),
                outfit_trim: Some([0.88, 0.84, 0.76]),
                accessory: Some([0.84, 0.78, 0.56]),
                rim: Some([0.96, 0.80, 0.52]),
                ..Default::default()
            },
        },
    ]
}
