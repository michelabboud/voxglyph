//! 50 half-body sculpted 3D anime characters (25 female + 25 male) with chest, shoulders,
//! themed outfits, hair silhouettes, accessories, expressions, and FFT lip-sync.

use glam::Vec3;

use super::material::{CharacterColors, MaterialId, PaletteKind, SdfHit};
use super::plugin::{CharacterPlugin, CharacterPose};
use super::{
    ellipsoid_surface_z, hit_smin, hit_ssub, sd_capsule, sd_ellipsoid, sd_round_cone,
    sd_rounded_box, sd_sphere, sd_torus_z, smin, ssub,
};

/// Half-body anatomical silhouette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyType {
    Female,
    Male,
}

/// Hair / headwear silhouette sculpted around the anime head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HairStyle {
    SpikyShonen,
    BobCut,
    SweptLong,
    TwinTails,
    HighPonytail,
    RoninTopknot,
    UndercutCyber,
    ShaggyWild,
    TwinBuns,
    ChibiAhoge,
    WizardHat,
    StrawHat,
    MechaHelmet,
    ReaperHood,
    AstroHelmet,
    SlickBack,
    TousledNeat,
}

/// Optional 3D anime accessories / kemonomimi ears / headwear details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessoryStyle {
    None,
    Headband,
    ShinobiMask,
    CatEars,
    FoxEars,
    BunnyEars,
    WolfEars,
    ShibaEars,
    ElfEars,
    OniHorns,
    DragonHorns,
    AngelHalo,
    CyberVisor,
    Glasses,
    IdolHeadset,
    MaidFrill,
    Tiara,
    SakuraClip,
    CrystalCrown,
}

/// Sculpted half-body chest & shoulder outfit styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutfitStyle {
    SailorUniform,
    SchoolBlazer,
    OffShoulderGlam,
    StraplessCorset,
    SummerHalter,
    ValkyrieArmor,
    MageCloak,
    ShrineKimono,
    MaidDress,
    GothicDress,
    KunoichiWrap,
    CyberSuit,
    HoodieCasual,
    Gakuran,
    ButlerTux,
    MartialGi,
}

/// Declarative definition for a half-body 3D anime character.
#[derive(Debug, Clone)]
pub struct AnimeCharacter {
    pub id: &'static str,
    pub display_name: &'static str,
    pub group: &'static str,
    pub tags: &'static [&'static str],
    pub description: &'static str,
    pub palette: PaletteKind,
    pub body: BodyType,
    pub hair: HairStyle,
    pub accessory: AccessoryStyle,
    pub outfit: OutfitStyle,
    pub eye_size: f32,
    pub jaw_taper: f32,
    pub blush: bool,
    pub fangs: bool,
    pub cat_slit: bool,
    pub scar: bool,
    pub colors: CharacterColors,
}

impl AnimeCharacter {
    /// Evaluate the half-body torso (neck, shoulders, upper arms, chest, and 3D outfit).
    #[inline(always)]
    fn eval_half_body(&self, p: Vec3, pose: &CharacterPose) -> SdfHit {
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let breath = (pose.time * 2.4).sin() * 0.015;

        // 1. Neck & collarbone base
        let (neck_r, shoulder_x, chest_w, chest_d, arm_r) = match self.body {
            BodyType::Female => (0.165, 0.72, 0.56, 0.34, 0.19),
            BodyType::Male => (0.215, 0.92, 0.74, 0.39, 0.24),
        };

        let neck = sd_capsule(
            p,
            Vec3::new(0.0, 0.12, -0.04),
            Vec3::new(0.0, -0.34, -0.02),
            neck_r,
        );
        let trapezius = sd_capsule(
            qx,
            Vec3::new(0.08, -0.26, -0.04),
            Vec3::new(shoulder_x, -0.46, -0.04),
            if self.body == BodyType::Female {
                0.15
            } else {
                0.20
            },
        );
        let torso_core = sd_ellipsoid(
            p,
            Vec3::new(0.0, -0.92, -0.02 + breath),
            Vec3::new(chest_w, 0.66, chest_d),
        );
        let upper_arm = sd_capsule(
            qx,
            Vec3::new(shoulder_x, -0.46, -0.04),
            Vec3::new(shoulder_x + 0.14, -1.48, -0.02),
            arm_r,
        );

        let mut body_d = smin(neck, trapezius, 0.14);
        body_d = smin(body_d, torso_core, 0.18);
        body_d = smin(body_d, upper_arm, 0.12);

        // Sculpted upper chest contours (tasteful anime PG-13 feminine bust or male pectorals)
        if self.body == BodyType::Female {
            let bust = sd_ellipsoid(
                qx,
                Vec3::new(0.24, -0.78, 0.24 + breath),
                Vec3::new(0.27, 0.25, 0.25),
            );
            body_d = smin(body_d, bust, 0.14);
        } else {
            let pecs = sd_rounded_box(
                p,
                Vec3::new(0.0, -0.72, 0.16 + breath),
                Vec3::new(0.56, 0.22, 0.22),
                0.12,
            );
            body_d = smin(body_d, pecs, 0.14);
        }

        // Determine where skin transitions into the outfit surface based on OutfitStyle
        let mut hit = self.apply_outfit_surface(p, qx, body_d, shoulder_x, chest_w, breath);

        // Add 3D sculpted outfit details (collars, ribbons, armor pauldrons, scarves, chokers)
        hit = self.add_outfit_details(hit, p, qx, shoulder_x, chest_w, breath);
        hit
    }

    #[inline(always)]
    fn apply_outfit_surface(
        &self,
        p: Vec3,
        qx: Vec3,
        body_d: f32,
        shoulder_x: f32,
        _chest_w: f32,
        _breath: f32,
    ) -> SdfHit {
        let on_outfit = match self.outfit {
            // Exposes graceful neck, collarbones & shoulders (PG-13 anime glam)
            OutfitStyle::OffShoulderGlam => p.y < -0.64,
            OutfitStyle::StraplessCorset => p.y < -0.68 && qx.x < shoulder_x * 0.90,
            OutfitStyle::SummerHalter => p.y < -0.68 && qx.x < shoulder_x * 0.86,
            // Open-V necklines (Sailor, Blazer, Kimono, Martial Gi, Butler)
            OutfitStyle::SailorUniform | OutfitStyle::SchoolBlazer | OutfitStyle::ButlerTux => {
                p.y < -0.34 && !(p.y > -0.72 && qx.x < (p.y + 0.72) * 0.65 && p.z > 0.05)
            }
            OutfitStyle::ShrineKimono | OutfitStyle::MartialGi => {
                p.y < -0.34 && !(p.y > -0.82 && qx.x < (p.y + 0.82) * 0.56 && p.z > 0.05)
            }
            // Sleeveless / fitted warrior & kunoichi tops
            OutfitStyle::KunoichiWrap => p.y < -0.44 && qx.x < shoulder_x * 0.95,
            // Full coverage armor / robes / suits / hoodies / gakuran / maid / gothic
            OutfitStyle::ValkyrieArmor
            | OutfitStyle::MageCloak
            | OutfitStyle::MaidDress
            | OutfitStyle::GothicDress
            | OutfitStyle::CyberSuit
            | OutfitStyle::HoodieCasual
            | OutfitStyle::Gakuran => p.y < -0.35,
        };

        let mat = if on_outfit {
            MaterialId::Outfit
        } else {
            MaterialId::Skin
        };
        SdfHit::new(body_d, mat)
    }

    #[inline(always)]
    fn add_outfit_details(
        &self,
        mut hit: SdfHit,
        p: Vec3,
        qx: Vec3,
        shoulder_x: f32,
        _chest_w: f32,
        breath: f32,
    ) -> SdfHit {
        match self.outfit {
            OutfitStyle::SailorUniform => {
                // Crisp folded white sailor collar + bright ribbon bow at chest
                let collar = sd_capsule(
                    qx,
                    Vec3::new(0.06, -0.70, 0.34),
                    Vec3::new(shoulder_x * 0.86, -0.38, 0.12),
                    0.095,
                );
                let bow_knot = sd_sphere(p, Vec3::new(0.0, -0.72, 0.38 + breath), 0.085);
                let bow_wing = sd_ellipsoid(
                    qx,
                    Vec3::new(0.14, -0.76, 0.38 + breath),
                    Vec3::new(0.14, 0.08, 0.06),
                );
                hit = hit_smin(hit, collar, MaterialId::OutfitTrim, 0.03);
                hit = hit_smin(hit, bow_knot, MaterialId::Accent, 0.02);
                hit_smin(hit, bow_wing, MaterialId::Accent, 0.02)
            }

            OutfitStyle::SchoolBlazer | OutfitStyle::ButlerTux => {
                // Crisp white inner shirt V + sculpted blazer lapels + necktie
                let shirt = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.58, 0.24 + breath),
                    Vec3::new(0.24, 0.26, 0.14),
                );
                let lapel = sd_capsule(
                    qx,
                    Vec3::new(0.16, -0.84, 0.32 + breath),
                    Vec3::new(0.32, -0.34, 0.18),
                    0.075,
                );
                let tie = sd_round_cone(
                    p,
                    Vec3::new(0.0, -0.44, 0.32 + breath),
                    Vec3::new(0.0, -0.98, 0.38 + breath),
                    0.045,
                    0.085,
                );
                hit = hit_smin(hit, shirt, MaterialId::OutfitTrim, 0.03);
                hit = hit_smin(hit, lapel, MaterialId::Outfit, 0.03);
                hit_smin(hit, tie, MaterialId::Accent, 0.02)
            }

            OutfitStyle::OffShoulderGlam => {
                // Stylish off-shoulder draped sleeves + chic neck choker with pendant gem
                let choker = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.03, p.y + 0.22),
                    Vec3::ZERO,
                    0.19,
                    0.035,
                );
                let gem = sd_sphere(p, Vec3::new(0.0, -0.26, 0.22), 0.055);
                let sleeve_band = sd_capsule(
                    qx,
                    Vec3::new(0.26, -0.64, 0.34 + breath),
                    Vec3::new(shoulder_x + 0.12, -0.68, 0.04),
                    0.10,
                );
                hit = hit_smin(hit, choker, MaterialId::Accessory, 0.015);
                hit = hit_smin(hit, gem, MaterialId::Accent, 0.015);
                hit_smin(hit, sleeve_band, MaterialId::OutfitTrim, 0.03)
            }

            OutfitStyle::StraplessCorset => {
                // Classy PG-13 sweetheart corset trim + ribbon choker & bowtie
                let choker = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.03, p.y + 0.20),
                    Vec3::ZERO,
                    0.19,
                    0.042,
                );
                let bowtie = sd_ellipsoid(
                    qx,
                    Vec3::new(0.10, -0.22, 0.22),
                    Vec3::new(0.10, 0.055, 0.045),
                );
                let trim = sd_capsule(
                    qx,
                    Vec3::new(0.02, -0.74, 0.42 + breath),
                    Vec3::new(0.46, -0.66, 0.28 + breath),
                    0.05,
                );
                hit = hit_smin(hit, choker, MaterialId::OutfitTrim, 0.015);
                hit = hit_smin(hit, bowtie, MaterialId::Accent, 0.015);
                hit_smin(hit, trim, MaterialId::OutfitTrim, 0.025)
            }

            OutfitStyle::SummerHalter => {
                // Delicate PG-13 summer halter neck straps + center seashell/floral clasp
                let strap = sd_capsule(
                    qx,
                    Vec3::new(0.22, -0.66, 0.38 + breath),
                    Vec3::new(0.14, -0.26, 0.04),
                    0.036,
                );
                let clasp = sd_sphere(p, Vec3::new(0.0, -0.72, 0.44 + breath), 0.075);
                let necklace = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.02, p.y + 0.28),
                    Vec3::ZERO,
                    0.22,
                    0.025,
                );
                hit = hit_smin(hit, strap, MaterialId::OutfitTrim, 0.015);
                hit = hit_smin(hit, necklace, MaterialId::Accessory, 0.015);
                hit_smin(hit, clasp, MaterialId::Accent, 0.015)
            }

            OutfitStyle::ValkyrieArmor => {
                // Gleaming armored pauldrons + sculpted breastplate trim + glowing crest gem
                let pauldron = sd_ellipsoid(
                    qx,
                    Vec3::new(shoulder_x + 0.06, -0.44, -0.02),
                    Vec3::new(0.32, 0.22, 0.30),
                );
                let trim = sd_capsule(
                    qx,
                    Vec3::new(0.0, -0.62, 0.40 + breath),
                    Vec3::new(shoulder_x * 0.82, -0.40, 0.22),
                    0.055,
                );
                let crest = sd_sphere(p, Vec3::new(0.0, -0.62, 0.44 + breath), 0.09);
                hit = hit_smin(hit, pauldron, MaterialId::OutfitTrim, 0.04);
                hit = hit_smin(hit, trim, MaterialId::Accessory, 0.02);
                hit_smin(hit, crest, MaterialId::Accent, 0.02)
            }

            OutfitStyle::MageCloak => {
                // Dramatic high-collar mantle + shoulder cape + glowing arcane brooch
                let mantle = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.46, -0.14),
                    Vec3::new(shoulder_x + 0.22, 0.28, 0.44),
                );
                let collar = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.08, p.y + 0.24),
                    Vec3::ZERO,
                    0.34,
                    0.10,
                );
                let brooch = sd_sphere(p, Vec3::new(0.0, -0.56, 0.36 + breath), 0.095);
                hit = hit_smin(hit, mantle, MaterialId::Outfit, 0.06);
                hit = hit_smin(hit, collar, MaterialId::OutfitTrim, 0.04);
                hit_smin(hit, brooch, MaterialId::Accent, 0.02)
            }

            OutfitStyle::ShrineKimono => {
                // Layered Japanese crossed kimono collar + golden sash hint
                let left_fold = sd_capsule(
                    p,
                    Vec3::new(-0.28, -0.34, 0.22),
                    Vec3::new(0.24, -0.96, 0.38 + breath),
                    0.075,
                );
                let right_fold = sd_capsule(
                    p,
                    Vec3::new(0.28, -0.34, 0.22),
                    Vec3::new(-0.24, -0.96, 0.38 + breath),
                    0.075,
                );
                let sash = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -1.26, 0.02),
                    Vec3::new(shoulder_x * 0.78, 0.16, 0.42),
                );
                hit = hit_smin(hit, left_fold, MaterialId::OutfitTrim, 0.025);
                hit = hit_smin(hit, right_fold, MaterialId::OutfitTrim, 0.025);
                hit_smin(hit, sash, MaterialId::Accent, 0.03)
            }

            OutfitStyle::MaidDress => {
                // Puffy shoulder sleeves + crisp white pinafore straps + cute neck bow
                let puff = sd_sphere(qx, Vec3::new(shoulder_x + 0.02, -0.48, 0.0), 0.26);
                let strap = sd_capsule(
                    qx,
                    Vec3::new(0.36, -0.38, 0.22),
                    Vec3::new(0.34, -1.32, 0.34 + breath),
                    0.075,
                );
                let bow = sd_ellipsoid(
                    qx,
                    Vec3::new(0.11, -0.40, 0.28),
                    Vec3::new(0.11, 0.065, 0.05),
                );
                hit = hit_smin(hit, puff, MaterialId::Outfit, 0.04);
                hit = hit_smin(hit, strap, MaterialId::OutfitTrim, 0.025);
                hit_smin(hit, bow, MaterialId::Accent, 0.02)
            }

            OutfitStyle::GothicDress => {
                // High Victorian lace collar + puff sleeves + central cameo gem
                let puff = sd_sphere(qx, Vec3::new(shoulder_x + 0.04, -0.48, 0.0), 0.28);
                let lace = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.02, p.y + 0.28),
                    Vec3::ZERO,
                    0.24,
                    0.07,
                );
                let cameo = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.52, 0.36 + breath),
                    Vec3::new(0.075, 0.10, 0.05),
                );
                hit = hit_smin(hit, puff, MaterialId::Outfit, 0.04);
                hit = hit_smin(hit, lace, MaterialId::OutfitTrim, 0.025);
                hit_smin(hit, cameo, MaterialId::Accent, 0.015)
            }

            OutfitStyle::KunoichiWrap => {
                // Flowing anime ninja scarf wrapped snugly around neck + trailing tail
                let scarf = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.04, p.y + 0.32),
                    Vec3::ZERO,
                    0.30,
                    0.11,
                );
                let tail = sd_capsule(
                    p,
                    Vec3::new(0.24, -0.40, 0.24),
                    Vec3::new(0.46, -1.16, 0.26),
                    0.085,
                );
                hit = hit_smin(hit, scarf, MaterialId::Accent, 0.04);
                hit_smin(hit, tail, MaterialId::Accent, 0.04)
            }

            OutfitStyle::CyberSuit => {
                // Popped high-tech anime jacket collar + glowing shoulder & chest lines
                let collar = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.06, p.y + 0.22),
                    Vec3::ZERO,
                    0.32,
                    0.09,
                );
                let stripe = sd_capsule(
                    qx,
                    Vec3::new(0.32, -0.44, 0.34 + breath),
                    Vec3::new(0.24, -1.18, 0.38 + breath),
                    0.042,
                );
                let core = sd_rounded_box(
                    p,
                    Vec3::new(0.0, -0.66, 0.38 + breath),
                    Vec3::new(0.11, 0.07, 0.05),
                    0.02,
                );
                hit = hit_smin(hit, collar, MaterialId::Outfit, 0.03);
                hit = hit_smin(hit, stripe, MaterialId::OutfitTrim, 0.02);
                hit_smin(hit, core, MaterialId::Accent, 0.015)
            }

            OutfitStyle::HoodieCasual => {
                // Cozy bunched hoodie collar + twin dangling drawstrings
                let hood_roll = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.04, p.y + 0.34),
                    Vec3::ZERO,
                    0.34,
                    0.12,
                );
                let string = sd_capsule(
                    qx,
                    Vec3::new(0.14, -0.42, 0.34 + breath),
                    Vec3::new(0.15, -0.96, 0.38 + breath),
                    0.026,
                );
                hit = hit_smin(hit, hood_roll, MaterialId::Outfit, 0.05);
                hit_smin(hit, string, MaterialId::OutfitTrim, 0.015)
            }

            OutfitStyle::Gakuran => {
                // Standing Japanese schoolboy gakuran collar + gleaming gold buttons
                let collar = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.02, p.y + 0.22),
                    Vec3::ZERO,
                    0.26,
                    0.08,
                );
                let b1 = sd_sphere(p, Vec3::new(0.0, -0.58, 0.38 + breath), 0.045);
                let b2 = sd_sphere(p, Vec3::new(0.0, -0.84, 0.40 + breath), 0.045);
                let b3 = sd_sphere(p, Vec3::new(0.0, -1.10, 0.38 + breath), 0.045);
                hit = hit_smin(hit, collar, MaterialId::Outfit, 0.025);
                hit = hit_smin(hit, b1, MaterialId::Accessory, 0.01);
                hit = hit_smin(hit, b2, MaterialId::Accessory, 0.01);
                hit_smin(hit, b3, MaterialId::Accessory, 0.01)
            }

            OutfitStyle::MartialGi => {
                // Bold open-V martial gi lapel bands + chest wrap
                let lapel = sd_capsule(
                    qx,
                    Vec3::new(0.26, -0.34, 0.24),
                    Vec3::new(0.06, -0.92, 0.40 + breath),
                    0.08,
                );
                let shoulder_pad = sd_ellipsoid(
                    qx,
                    Vec3::new(shoulder_x, -0.44, 0.0),
                    Vec3::new(0.24, 0.16, 0.24),
                );
                hit = hit_smin(hit, lapel, MaterialId::OutfitTrim, 0.03);
                hit_smin(hit, shoulder_pad, MaterialId::Outfit, 0.05)
            }
        }
    }

    #[inline(always)]
    fn eval_head_only(&self, p: Vec3, pose: &CharacterPose) -> SdfHit {
        let radii = if self.hair == HairStyle::ChibiAhoge {
            Vec3::new(1.06, 0.96, 0.94)
        } else if self.body == BodyType::Male {
            Vec3::new(0.95, 1.04, 0.93)
        } else {
            Vec3::new(0.92, 1.00, 0.90)
        };
        let cranium = sd_ellipsoid(p, Vec3::new(0.0, 0.14, -0.02), radii);
        let chin_r = (0.34 - self.jaw_taper * 0.13).clamp(0.15, 0.40);
        let jaw = sd_round_cone(
            p,
            Vec3::new(0.0, -0.80, 0.06),
            Vec3::new(0.0, 0.08, 0.0),
            chin_r,
            radii.x * 0.84,
        );
        let mut hit = SdfHit::new(smin(cranium, jaw, 0.24), MaterialId::Skin);

        if !matches!(
            self.hair,
            HairStyle::MechaHelmet | HairStyle::ReaperHood | HairStyle::AstroHelmet
        ) && self.accessory != AccessoryStyle::ElfEars
        {
            let qx = Vec3::new(p.x.abs(), p.y, p.z);
            let ear = sd_ellipsoid(
                qx,
                Vec3::new(radii.x * 0.94, -0.02, -0.06),
                Vec3::new(0.12, 0.21, 0.11),
            );
            hit = hit_smin(hit, ear, MaterialId::Skin, 0.06);
        }

        hit = self.add_anime_face(hit, p, radii, pose);
        hit = self.add_hair(hit, p, pose);
        self.add_accessory(hit, p, pose)
    }

    #[inline(always)]
    fn add_anime_face(
        &self,
        mut hit: SdfHit,
        p: Vec3,
        radii: Vec3,
        pose: &CharacterPose,
    ) -> SdfHit {
        let eye_x = 0.34;
        let eye_y = 0.10;
        let eye_r = self.eye_size;
        let eye_h = eye_r
            * if self.body == BodyType::Female {
                1.24
            } else {
                1.04
            };
        let ez = ellipsoid_surface_z(eye_x, eye_y, radii) * 0.94;

        for (sign, blink) in [(-1.0_f32, pose.blink_l), (1.0_f32, pose.blink_r)] {
            let ex = sign * eye_x;
            let sock = sd_ellipsoid(
                p,
                Vec3::new(ex, eye_y, ez + 0.03),
                Vec3::new(eye_r * 1.12, eye_h * 1.05, 0.16),
            );
            hit = hit_ssub(hit, sock, MaterialId::Skin, 0.05);

            let open = 1.0 - blink * 0.88;
            if open > 0.10 {
                let sclera = sd_ellipsoid(
                    p,
                    Vec3::new(ex, eye_y, ez + 0.02),
                    Vec3::new(eye_r, eye_h * open, eye_r * 0.72),
                );
                hit = hit_smin(hit, sclera, MaterialId::Eye, 0.015);

                let px = ex + pose.look_x;
                let py = eye_y + pose.look_y * open;
                let pz = ez + eye_r * 0.60;
                let iris = if self.cat_slit {
                    sd_ellipsoid(
                        p,
                        Vec3::new(px, py, pz),
                        Vec3::new(eye_r * 0.32, eye_h * 0.72 * open, 0.07),
                    )
                } else {
                    sd_ellipsoid(
                        p,
                        Vec3::new(px, py, pz),
                        Vec3::new(eye_r * 0.62, eye_h * 0.68 * open, 0.07),
                    )
                };
                hit = hit_smin(hit, iris, MaterialId::Pupil, 0.012);
            } else {
                let lash = sd_capsule(
                    p,
                    Vec3::new(ex - eye_r * 0.85, eye_y, ez + 0.08),
                    Vec3::new(ex + eye_r * 0.85, eye_y, ez + 0.08),
                    0.028,
                );
                hit = hit_smin(hit, lash, MaterialId::Hair, 0.01);
            }

            if self.hair != HairStyle::MechaHelmet {
                let by = eye_y
                    + eye_h
                    + 0.10
                    + pose.eyebrow_raise * 0.10
                    + sign * pose.eyebrow_asym * 0.06;
                let bz = ellipsoid_surface_z(eye_x, by.clamp(-0.6, 0.7), radii) * 0.96 + 0.04;
                let inner_y = by + pose.eyebrow_raise.min(0.0) * 0.08;
                let outer_y = by + pose.eyebrow_raise.max(0.0) * 0.05;
                let brow_r = if self.body == BodyType::Male {
                    0.032
                } else {
                    0.024
                };
                let brow = sd_capsule(
                    p,
                    Vec3::new(sign * (eye_x - eye_r * 0.78), inner_y, bz),
                    Vec3::new(sign * (eye_x + eye_r * 0.85), outer_y, bz - 0.04),
                    brow_r,
                );
                hit = hit_smin(hit, brow, MaterialId::Hair, 0.015);
            }
        }

        let nose = sd_ellipsoid(
            p,
            Vec3::new(0.0, -0.15, radii.z * 0.94),
            Vec3::new(0.052, 0.07, 0.072),
        );
        hit = hit_smin(hit, nose, MaterialId::Skin, 0.035);

        if self.blush {
            let qx = Vec3::new(p.x.abs(), p.y, p.z);
            let blush = sd_ellipsoid(
                qx,
                Vec3::new(eye_x + 0.14, eye_y - eye_h - 0.05, ez - 0.02),
                Vec3::new(0.14, 0.065, 0.07),
            );
            hit = hit_smin(hit, blush, MaterialId::Blush, 0.03);
        }

        if self.scar {
            let scar = sd_capsule(
                p,
                Vec3::new(-0.24, -0.10, radii.z * 0.88),
                Vec3::new(-0.50, -0.22, radii.z * 0.74),
                0.024,
            );
            hit = hit_smin(hit, scar, MaterialId::Blush, 0.01);
        }

        let mouth_y = -0.44;
        let mw = (0.20 * pose.mouth_width_factor).max(0.07);
        let mh = 0.035 + pose.mouth_open * 0.20;
        let mz = ellipsoid_surface_z(0.0, mouth_y, radii) * 0.92;
        let mut pm = p;
        let norm_x = (pm.x / mw.max(0.08)).clamp(-1.3, 1.3);
        pm.y -= pose.smile * 0.11 * norm_x * norm_x;

        let mouth = sd_ellipsoid(pm, Vec3::new(0.0, mouth_y, mz), Vec3::new(mw, mh, 0.20));
        hit = hit_ssub(hit, mouth, MaterialId::Mouth, 0.06);

        if self.fangs && (pose.mouth_open > 0.12 || pose.smile > 0.25) {
            let qx = Vec3::new(pm.x.abs(), pm.y, pm.z);
            let fang = sd_round_cone(
                qx,
                Vec3::new(mw * 0.55, mouth_y + mh * 0.55, mz - 0.02),
                Vec3::new(mw * 0.52, mouth_y - 0.02, mz - 0.01),
                0.032,
                0.008,
            );
            hit = hit_smin(hit, fang, MaterialId::Teeth, 0.008);
        }

        hit
    }

    #[inline(always)]
    fn add_hair(&self, mut hit: SdfHit, p: Vec3, pose: &CharacterPose) -> SdfHit {
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let sway = (pose.time * 2.2).sin() * 0.04;

        match self.hair {
            HairStyle::SpikyShonen => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.12), Vec3::new(1.04, 0.90, 0.98));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                let top_spike = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.85, -0.05),
                    Vec3::new(0.18 + sway, 1.56, 0.10),
                    0.34,
                    0.04,
                );
                let mid_spikes = sd_round_cone(
                    qx,
                    Vec3::new(0.42, 0.74, -0.08),
                    Vec3::new(1.08, 1.32, 0.06),
                    0.28,
                    0.04,
                );
                let side_spikes = sd_round_cone(
                    qx,
                    Vec3::new(0.74, 0.34, -0.06),
                    Vec3::new(1.30, 0.58, 0.04),
                    0.24,
                    0.04,
                );
                let bang = sd_round_cone(
                    p,
                    Vec3::new(-0.08, 0.78, 0.64),
                    Vec3::new(0.04, 0.30, 0.86),
                    0.24,
                    0.04,
                );
                hit = hit_smin(hit, top_spike, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, mid_spikes, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, side_spikes, MaterialId::Hair, 0.08);
                hit_smin(hit, bang, MaterialId::Hair, 0.05)
            }

            HairStyle::BobCut => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.30, -0.14), Vec3::new(1.04, 0.94, 0.98));
                let side_bob = sd_capsule(
                    qx,
                    Vec3::new(0.84, 0.38, 0.08),
                    Vec3::new(0.80 + sway * 0.5, -0.56, 0.22),
                    0.23,
                );
                let bangs =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.66, 0.52), Vec3::new(0.84, 0.28, 0.42));
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, side_bob, MaterialId::Hair, 0.10);
                hit_smin(hit, bangs, MaterialId::Hair, 0.06)
            }

            HairStyle::SweptLong => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.32, -0.14), Vec3::new(1.04, 0.92, 0.98));
                let locks = sd_round_cone(
                    qx,
                    Vec3::new(0.82, 0.46, 0.02),
                    Vec3::new(0.98 + sway, -1.28, 0.10),
                    0.28,
                    0.16,
                );
                let back_hair =
                    sd_ellipsoid(p, Vec3::new(0.0, -0.45, -0.54), Vec3::new(0.98, 1.12, 0.50));
                let bang = sd_round_cone(
                    qx,
                    Vec3::new(0.24, 0.78, 0.58),
                    Vec3::new(0.56, 0.24, 0.72),
                    0.22,
                    0.05,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, locks, MaterialId::Hair, 0.10);
                hit = hit_smin(hit, back_hair, MaterialId::Hair, 0.12);
                hit_smin(hit, bang, MaterialId::Hair, 0.05)
            }

            HairStyle::TwinTails => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.12), Vec3::new(1.02, 0.90, 0.96));
                let bangs =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.68, 0.52), Vec3::new(0.82, 0.26, 0.40));
                let tie = sd_sphere(qx, Vec3::new(0.92, 0.72, -0.04), 0.17);
                let tail = sd_round_cone(
                    qx,
                    Vec3::new(1.04, 0.66, -0.06),
                    Vec3::new(1.38 + sway * 1.4, -1.05, -0.02),
                    0.28,
                    0.12,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, bangs, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, tail, MaterialId::Hair, 0.08);
                hit_smin(hit, tie, MaterialId::Accessory, 0.03)
            }

            HairStyle::HighPonytail => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.32, -0.12), Vec3::new(1.02, 0.90, 0.96));
                let bangs = sd_round_cone(
                    qx,
                    Vec3::new(0.20, 0.78, 0.58),
                    Vec3::new(0.46, 0.26, 0.76),
                    0.20,
                    0.04,
                );
                let tie = sd_sphere(p, Vec3::new(0.0, 0.94, -0.68), 0.18);
                let tail = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.92, -0.74),
                    Vec3::new(0.55 + sway * 1.5, -0.92, -0.64),
                    0.34,
                    0.14,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, bangs, MaterialId::Hair, 0.05);
                hit = hit_smin(hit, tail, MaterialId::Hair, 0.08);
                hit_smin(hit, tie, MaterialId::Accent, 0.02)
            }

            HairStyle::RoninTopknot => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.14), Vec3::new(1.00, 0.86, 0.96));
                let tie = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.18, p.y - 1.12),
                    Vec3::ZERO,
                    0.18,
                    0.055,
                );
                let knot = sd_round_cone(
                    p,
                    Vec3::new(0.0, 1.12, -0.18),
                    Vec3::new(0.0, 1.48, -0.52),
                    0.22,
                    0.12,
                );
                let side_lock = sd_round_cone(
                    qx,
                    Vec3::new(0.80, 0.40, 0.18),
                    Vec3::new(0.76, -0.54, 0.28),
                    0.15,
                    0.04,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, knot, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, side_lock, MaterialId::Hair, 0.06);
                hit_smin(hit, tie, MaterialId::Accessory, 0.02)
            }

            HairStyle::UndercutCyber => {
                let cap = sd_ellipsoid(
                    p,
                    Vec3::new(-0.08, 0.38, -0.08),
                    Vec3::new(0.98, 0.86, 0.96),
                );
                let sweep = sd_round_cone(
                    p,
                    Vec3::new(-0.55, 0.90, 0.15),
                    Vec3::new(0.98 + sway, 0.68, 0.35),
                    0.34,
                    0.10,
                );
                let side_wave = sd_round_cone(
                    p,
                    Vec3::new(0.68, 0.72, 0.18),
                    Vec3::new(1.02, -0.34, 0.24),
                    0.22,
                    0.06,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, sweep, MaterialId::Hair, 0.08);
                hit_smin(hit, side_wave, MaterialId::Hair, 0.06)
            }

            HairStyle::ShaggyWild => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.14), Vec3::new(1.06, 0.92, 1.00));
                let crest = sd_round_cone(
                    qx,
                    Vec3::new(0.28, 0.86, -0.10),
                    Vec3::new(0.84, 1.44, -0.12),
                    0.26,
                    0.04,
                );
                let mane = sd_round_cone(
                    qx,
                    Vec3::new(0.82, 0.20, -0.14),
                    Vec3::new(1.30, -0.45, -0.10),
                    0.26,
                    0.05,
                );
                let bangs = sd_round_cone(
                    qx,
                    Vec3::new(0.18, 0.82, 0.60),
                    Vec3::new(0.32, 0.32, 0.82),
                    0.20,
                    0.04,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, crest, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, mane, MaterialId::Hair, 0.08);
                hit_smin(hit, bangs, MaterialId::Hair, 0.05)
            }

            HairStyle::TwinBuns => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.32, -0.12), Vec3::new(1.02, 0.92, 0.96));
                let bangs =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.68, 0.50), Vec3::new(0.82, 0.26, 0.40));
                let bun = sd_sphere(qx, Vec3::new(0.98, 0.72, -0.06), 0.36);
                let ribbon = sd_torus_z(qx - Vec3::new(0.76, 0.64, -0.04), Vec3::ZERO, 0.22, 0.055);
                let lock = sd_capsule(
                    qx,
                    Vec3::new(0.78, 0.26, 0.24),
                    Vec3::new(0.74, -0.70, 0.26),
                    0.14,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, bangs, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, bun, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, lock, MaterialId::Hair, 0.06);
                hit_smin(hit, ribbon, MaterialId::Accessory, 0.02)
            }

            HairStyle::ChibiAhoge => {
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.30, -0.10), Vec3::new(1.08, 0.94, 1.00));
                let bangs =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.64, 0.54), Vec3::new(0.86, 0.28, 0.40));
                let ahoge = sd_round_cone(
                    p,
                    Vec3::new(0.0, 1.02, 0.05),
                    Vec3::new(0.32 + sway * 2.2, 1.64, 0.12),
                    0.14,
                    0.03,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, bangs, MaterialId::Hair, 0.06);
                hit_smin(hit, ahoge, MaterialId::Hair, 0.05)
            }

            HairStyle::WizardHat => {
                let locks = sd_capsule(
                    qx,
                    Vec3::new(0.84, 0.22, 0.04),
                    Vec3::new(0.92, -0.82, 0.08),
                    0.20,
                );
                let brim =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.68, -0.02), Vec3::new(1.50, 0.14, 1.40));
                let cone = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.72, -0.04),
                    Vec3::new(0.36 + sway, 1.88, -0.24),
                    0.78,
                    0.07,
                );
                let band =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.80, -0.02), Vec3::new(0.82, 0.12, 0.80));
                hit = hit_smin(hit, locks, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, brim, MaterialId::Accessory, 0.05);
                hit = hit_smin(hit, cone, MaterialId::Accessory, 0.08);
                hit_smin(hit, band, MaterialId::Accent, 0.02)
            }

            HairStyle::StrawHat => {
                let hair_cap =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.26, -0.14), Vec3::new(0.98, 0.82, 0.94));
                let bangs = sd_round_cone(
                    qx,
                    Vec3::new(0.22, 0.66, 0.62),
                    Vec3::new(0.34, 0.26, 0.82),
                    0.18,
                    0.04,
                );
                let brim =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.64, -0.06), Vec3::new(1.52, 0.13, 1.42));
                let dome =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.84, -0.08), Vec3::new(0.94, 0.46, 0.92));
                let ribbon =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.74, -0.06), Vec3::new(0.97, 0.12, 0.95));
                hit = hit_smin(hit, hair_cap, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, bangs, MaterialId::Hair, 0.04);
                hit = hit_smin(hit, brim, MaterialId::Accessory, 0.04);
                hit = hit_smin(hit, dome, MaterialId::Accessory, 0.06);
                hit_smin(hit, ribbon, MaterialId::Accent, 0.02)
            }

            HairStyle::MechaHelmet => {
                let shell =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.24, -0.12), Vec3::new(1.12, 1.04, 1.06));
                let crest = sd_rounded_box(
                    p,
                    Vec3::new(0.0, 1.04, 0.08),
                    Vec3::new(0.12, 0.34, 0.76),
                    0.05,
                );
                let ear_pod = sd_ellipsoid(
                    qx,
                    Vec3::new(1.06, 0.06, -0.02),
                    Vec3::new(0.22, 0.32, 0.30),
                );
                let fin = sd_round_cone(
                    qx,
                    Vec3::new(1.10, 0.20, -0.04),
                    Vec3::new(1.38, 1.12, -0.22),
                    0.16,
                    0.04,
                );
                hit = hit_smin(hit, shell, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, crest, MaterialId::Accent, 0.04);
                hit = hit_smin(hit, ear_pod, MaterialId::Accessory, 0.04);
                hit_smin(hit, fin, MaterialId::Accent, 0.04)
            }

            HairStyle::ReaperHood => {
                let hood_outer =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.20, -0.26), Vec3::new(1.22, 1.20, 1.06));
                let hood_peak = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.88, -0.26),
                    Vec3::new(0.0, 1.48, -0.60),
                    0.50,
                    0.12,
                );
                let hood_cut =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.02, 0.56), Vec3::new(0.96, 0.96, 0.86));
                let cowl = ssub(hood_cut, smin(hood_outer, hood_peak, 0.20), 0.06);
                let bangs = sd_round_cone(
                    qx,
                    Vec3::new(0.20, 0.70, 0.58),
                    Vec3::new(0.32, 0.30, 0.78),
                    0.16,
                    0.04,
                );
                hit = hit_smin(hit, bangs, MaterialId::Accent, 0.04);
                hit_smin(hit, cowl, MaterialId::Hair, 0.06)
            }

            HairStyle::AstroHelmet => {
                let shell =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.16, -0.24), Vec3::new(1.16, 1.12, 1.02));
                let rim = sd_torus_z(p, Vec3::new(0.0, 0.06, 0.42), 0.98, 0.14);
                let bangs =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.62, 0.50), Vec3::new(0.76, 0.24, 0.36));
                let ant = sd_capsule(
                    qx,
                    Vec3::new(0.92, 0.68, -0.06),
                    Vec3::new(1.24, 1.36 + sway, -0.06),
                    0.045,
                );
                let tip = sd_sphere(qx, Vec3::new(1.24, 1.40 + sway, -0.06), 0.12);
                hit = hit_smin(hit, bangs, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, shell, MaterialId::Accessory, 0.08);
                hit = hit_smin(hit, rim, MaterialId::Accessory, 0.04);
                hit = hit_smin(hit, ant, MaterialId::Accessory, 0.03);
                hit_smin(hit, tip, MaterialId::Accent, 0.02)
            }

            HairStyle::SlickBack => {
                // Sleek swept-back aristocratic anime hair (Vampire Lord / Butler)
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.18), Vec3::new(1.02, 0.92, 1.04));
                let crest = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.78, 0.24),
                    Vec3::new(0.0, 1.06, -0.58),
                    0.46,
                    0.22,
                );
                let lock = sd_round_cone(
                    p,
                    Vec3::new(-0.18, 0.76, 0.62),
                    Vec3::new(-0.34, 0.26, 0.84),
                    0.16,
                    0.03,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, crest, MaterialId::Hair, 0.08);
                hit_smin(hit, lock, MaterialId::Hair, 0.04)
            }

            HairStyle::TousledNeat => {
                // Neat tousled anime student / prince hair with layered bangs
                let cap = sd_ellipsoid(p, Vec3::new(0.0, 0.34, -0.10), Vec3::new(1.04, 0.90, 0.98));
                let b1 = sd_round_cone(
                    qx,
                    Vec3::new(0.24, 0.80, 0.56),
                    Vec3::new(0.42, 0.30, 0.80),
                    0.22,
                    0.05,
                );
                let b2 = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.84, 0.58),
                    Vec3::new(0.08, 0.32, 0.84),
                    0.20,
                    0.04,
                );
                hit = hit_smin(hit, cap, MaterialId::Hair, 0.08);
                hit = hit_smin(hit, b1, MaterialId::Hair, 0.05);
                hit_smin(hit, b2, MaterialId::Hair, 0.05)
            }
        }
    }

    #[inline(always)]
    fn add_accessory(&self, mut hit: SdfHit, p: Vec3, pose: &CharacterPose) -> SdfHit {
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let twitch = ((pose.time * 2.1).sin().powi(5)) * 0.08;

        match self.accessory {
            AccessoryStyle::None => hit,

            AccessoryStyle::Headband => {
                let band = sd_ellipsoid(p, Vec3::new(0.0, 0.56, 0.08), Vec3::new(1.02, 0.14, 0.96));
                hit_smin(hit, band, MaterialId::Accessory, 0.03)
            }

            AccessoryStyle::ShinobiMask => {
                let band = sd_ellipsoid(p, Vec3::new(0.0, 0.56, 0.06), Vec3::new(1.02, 0.14, 0.96));
                let plate = sd_rounded_box(
                    p,
                    Vec3::new(0.0, 0.56, 0.88),
                    Vec3::new(0.36, 0.11, 0.08),
                    0.02,
                );
                let mask = sd_ellipsoid(
                    p,
                    Vec3::new(0.0, -0.46 - pose.mouth_open * 0.08, 0.24),
                    Vec3::new(0.88, 0.44 + pose.mouth_open * 0.06, 0.78),
                );
                hit = hit_smin(hit, band, MaterialId::Accessory, 0.02);
                hit = hit_smin(hit, plate, MaterialId::Accent, 0.02);
                hit_smin(hit, mask, MaterialId::Accessory, 0.05)
            }

            AccessoryStyle::CatEars => {
                let outer = sd_round_cone(
                    qx,
                    Vec3::new(0.58, 0.82, 0.02),
                    Vec3::new(0.84 + twitch, 1.54, 0.12),
                    0.28,
                    0.04,
                );
                let inner = sd_round_cone(
                    qx,
                    Vec3::new(0.58, 0.86, 0.16),
                    Vec3::new(0.80 + twitch, 1.42, 0.20),
                    0.14,
                    0.02,
                );
                hit = hit_smin(hit, outer, MaterialId::Hair, 0.06);
                hit_smin(hit, inner, MaterialId::Blush, 0.03)
            }

            AccessoryStyle::FoxEars => {
                let outer = sd_round_cone(
                    qx,
                    Vec3::new(0.50, 0.86, -0.02),
                    Vec3::new(0.86 + twitch, 1.78, 0.08),
                    0.26,
                    0.035,
                );
                let tip = sd_round_cone(
                    qx,
                    Vec3::new(0.72 + twitch * 0.6, 1.40, 0.05),
                    Vec3::new(0.86 + twitch, 1.78, 0.08),
                    0.12,
                    0.03,
                );
                let mark = sd_ellipsoid(p, Vec3::new(0.0, 0.48, 0.86), Vec3::new(0.07, 0.10, 0.04));
                hit = hit_smin(hit, outer, MaterialId::Hair, 0.06);
                hit = hit_smin(hit, tip, MaterialId::Accent, 0.03);
                hit_smin(hit, mark, MaterialId::Accessory, 0.01)
            }

            AccessoryStyle::BunnyEars => {
                // Tall sculpted anime bunny ears headband (left upright, right playfully bent!)
                let band = sd_torus_z(p, Vec3::new(0.0, 0.22, 0.08), 1.00, 0.07).max(-(p.y - 0.30));
                let left_ear = sd_capsule(
                    p,
                    Vec3::new(-0.34, 0.96, 0.04),
                    Vec3::new(-0.46 - twitch, 1.98, 0.08),
                    0.17,
                );
                let right_base = sd_capsule(
                    p,
                    Vec3::new(0.34, 0.96, 0.04),
                    Vec3::new(0.46, 1.62, 0.08),
                    0.17,
                );
                let right_tip = sd_capsule(
                    p,
                    Vec3::new(0.46, 1.62, 0.08),
                    Vec3::new(0.82 + twitch, 1.38, 0.22),
                    0.15,
                );
                hit = hit_smin(hit, band, MaterialId::Accessory, 0.02);
                hit = hit_smin(hit, left_ear, MaterialId::Accessory, 0.04);
                hit = hit_smin(hit, right_base, MaterialId::Accessory, 0.04);
                hit_smin(hit, right_tip, MaterialId::Accessory, 0.04)
            }

            AccessoryStyle::WolfEars => {
                let outer = sd_round_cone(
                    qx,
                    Vec3::new(0.56, 0.84, -0.02),
                    Vec3::new(0.96 + twitch, 1.62, 0.06),
                    0.30,
                    0.05,
                );
                let inner = sd_round_cone(
                    qx,
                    Vec3::new(0.60, 0.88, 0.14),
                    Vec3::new(0.90 + twitch, 1.48, 0.18),
                    0.14,
                    0.03,
                );
                hit = hit_smin(hit, outer, MaterialId::Hair, 0.07);
                hit_smin(hit, inner, MaterialId::OutfitTrim, 0.03)
            }

            AccessoryStyle::ShibaEars => {
                let ear = sd_round_cone(
                    qx,
                    Vec3::new(0.60, 0.80, 0.02),
                    Vec3::new(0.86 + twitch, 1.44, 0.14),
                    0.28,
                    0.11,
                );
                let inner =
                    sd_ellipsoid(qx, Vec3::new(0.70, 1.06, 0.20), Vec3::new(0.11, 0.16, 0.06));
                hit = hit_smin(hit, ear, MaterialId::Hair, 0.08);
                hit_smin(hit, inner, MaterialId::Skin, 0.03)
            }

            AccessoryStyle::ElfEars => {
                let ear = sd_round_cone(
                    qx,
                    Vec3::new(0.86, 0.04, -0.02),
                    Vec3::new(1.54, 0.34, -0.22),
                    0.16,
                    0.03,
                );
                let circlet =
                    sd_ellipsoid(p, Vec3::new(0.0, 0.56, 0.06), Vec3::new(1.01, 0.06, 0.94));
                let gem = sd_sphere(p, Vec3::new(0.0, 0.56, 0.94), 0.10);
                hit = hit_smin(hit, ear, MaterialId::Skin, 0.06);
                hit = hit_smin(hit, circlet, MaterialId::Accessory, 0.02);
                hit_smin(hit, gem, MaterialId::Accent, 0.01)
            }

            AccessoryStyle::OniHorns => {
                let base = sd_round_cone(
                    qx,
                    Vec3::new(0.36, 0.78, 0.34),
                    Vec3::new(0.64, 1.36, 0.44),
                    0.16,
                    0.09,
                );
                let tip = sd_round_cone(
                    qx,
                    Vec3::new(0.64, 1.36, 0.44),
                    Vec3::new(0.46, 1.68, 0.54),
                    0.09,
                    0.025,
                );
                hit = hit_smin(hit, base, MaterialId::Accessory, 0.04);
                hit_smin(hit, tip, MaterialId::Accent, 0.03)
            }

            AccessoryStyle::DragonHorns => {
                let h1 = sd_round_cone(
                    qx,
                    Vec3::new(0.48, 0.76, 0.10),
                    Vec3::new(1.04, 1.26, -0.26),
                    0.18,
                    0.10,
                );
                let h2 = sd_round_cone(
                    qx,
                    Vec3::new(1.04, 1.26, -0.26),
                    Vec3::new(1.32, 1.62, -0.58),
                    0.10,
                    0.03,
                );
                hit = hit_smin(hit, h1, MaterialId::Accessory, 0.05);
                hit_smin(hit, h2, MaterialId::Accent, 0.04)
            }

            AccessoryStyle::AngelHalo => {
                let bob = (pose.time * 3.0).sin() * 0.06;
                let halo = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.04, p.y - (1.40 + bob)),
                    Vec3::ZERO,
                    0.64,
                    0.075,
                );
                let wing = sd_round_cone(
                    qx,
                    Vec3::new(0.92, 0.06, -0.06),
                    Vec3::new(1.46, 0.48 + bob, -0.28),
                    0.16,
                    0.05,
                );
                hit = hit_smin(hit, halo, MaterialId::Accessory, 0.02);
                hit_smin(hit, wing, MaterialId::Eye, 0.04)
            }

            AccessoryStyle::CyberVisor => {
                let visor = sd_rounded_box(
                    p,
                    Vec3::new(0.0, 0.12, 0.86),
                    Vec3::new(0.76, 0.20, 0.14),
                    0.07,
                );
                let pod = sd_rounded_box(
                    qx,
                    Vec3::new(0.96, 0.12, 0.06),
                    Vec3::new(0.14, 0.22, 0.22),
                    0.05,
                );
                hit = hit_smin(hit, visor, MaterialId::Accessory, 0.02);
                hit_smin(hit, pod, MaterialId::Accent, 0.03)
            }

            AccessoryStyle::Glasses => {
                let frame = sd_torus_z(qx, Vec3::new(0.34, 0.10, 0.90), 0.24, 0.028);
                let bridge = sd_capsule(
                    p,
                    Vec3::new(-0.10, 0.13, 0.90),
                    Vec3::new(0.10, 0.13, 0.90),
                    0.024,
                );
                hit = hit_smin(hit, frame, MaterialId::Accessory, 0.01);
                hit_smin(hit, bridge, MaterialId::Accessory, 0.01)
            }

            AccessoryStyle::IdolHeadset => {
                let star = sd_sphere(qx, Vec3::new(0.72, 0.64, 0.46), 0.13);
                let ear_cup =
                    sd_ellipsoid(p, Vec3::new(0.96, 0.06, 0.08), Vec3::new(0.14, 0.22, 0.22));
                let boom = sd_capsule(
                    p,
                    Vec3::new(0.94, -0.08, 0.22),
                    Vec3::new(0.30, -0.44, 0.88),
                    0.032,
                );
                let mic = sd_sphere(p, Vec3::new(0.28, -0.44, 0.90), 0.07);
                hit = hit_smin(hit, star, MaterialId::Accessory, 0.02);
                hit = hit_smin(hit, ear_cup, MaterialId::Accent, 0.02);
                hit = hit_smin(hit, boom, MaterialId::Accessory, 0.01);
                hit_smin(hit, mic, MaterialId::Accent, 0.01)
            }

            AccessoryStyle::MaidFrill => {
                let arch = sd_torus_z(p, Vec3::new(0.0, 0.34, 0.14), 0.96, 0.12).max(-(p.y - 0.36));
                let ruffle = sd_sphere(
                    Vec3::new((p.x / 0.22).round() * 0.22 - p.x, p.y - 1.12, p.z - 0.16),
                    Vec3::ZERO,
                    0.12,
                )
                .max(p.x.abs() - 0.72);
                hit = hit_smin(hit, arch, MaterialId::Accessory, 0.03);
                hit_smin(hit, ruffle, MaterialId::Accessory, 0.03)
            }

            AccessoryStyle::Tiara => {
                let band = sd_ellipsoid(p, Vec3::new(0.0, 0.72, 0.38), Vec3::new(0.56, 0.08, 0.22));
                let gem = sd_sphere(p, Vec3::new(0.0, 0.84, 0.56), 0.13);
                let wing = sd_round_cone(
                    qx,
                    Vec3::new(0.88, 0.44, 0.02),
                    Vec3::new(1.42, 0.88, -0.18),
                    0.14,
                    0.04,
                );
                hit = hit_smin(hit, band, MaterialId::Accessory, 0.02);
                hit = hit_smin(hit, gem, MaterialId::Accent, 0.02);
                hit_smin(hit, wing, MaterialId::Accessory, 0.03)
            }

            AccessoryStyle::SakuraClip => {
                let clip = sd_sphere(p, Vec3::new(-0.62, 0.58, 0.62), 0.14);
                let center = sd_sphere(p, Vec3::new(-0.62, 0.58, 0.72), 0.06);
                hit = hit_smin(hit, clip, MaterialId::Accessory, 0.02);
                hit_smin(hit, center, MaterialId::Accent, 0.01)
            }

            AccessoryStyle::CrystalCrown => {
                let base = sd_torus_z(
                    Vec3::new(p.x, p.z + 0.04, p.y - 0.94),
                    Vec3::ZERO,
                    0.56,
                    0.07,
                );
                let spike = sd_round_cone(
                    qx,
                    Vec3::new(0.28, 0.96, 0.32),
                    Vec3::new(0.32, 1.44, 0.36),
                    0.09,
                    0.025,
                );
                let center_spike = sd_round_cone(
                    p,
                    Vec3::new(0.0, 0.96, 0.42),
                    Vec3::new(0.0, 1.54, 0.46),
                    0.11,
                    0.025,
                );
                hit = hit_smin(hit, base, MaterialId::Accessory, 0.02);
                hit = hit_smin(hit, spike, MaterialId::Accessory, 0.02);
                hit_smin(hit, center_spike, MaterialId::Accent, 0.02)
            }
        }
    }
}

impl CharacterPlugin for AnimeCharacter {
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
        self.palette
    }

    fn scale(&self) -> f32 {
        1.0
    }

    fn colors(&self) -> Option<&CharacterColors> {
        Some(&self.colors)
    }

    /// Half-body evaluation: head sits gracefully above neck, shoulders, and sculpted chest/outfit!
    /// Head follows full rig rotation while chest & shoulders follow smoothly at 25% sway.
    fn eval(&self, world_p: Vec3, pose: &CharacterPose) -> SdfHit {
        // Head pivot at (0.0, 0.50, 0.0) scaled to 0.58 so tall hats/bunny ears/halos + chest & shoulders all fit with headroom!
        const HEAD_PIVOT: Vec3 = Vec3::new(0.0, 0.50, 0.0);
        const HEAD_SCALE: f32 = 0.58;

        let p_torso = pose.torso_rot_inv * (world_p - Vec3::new(0.0, -0.06, 0.0));
        let torso_hit = self.eval_half_body(p_torso, pose);

        if world_p.y < -0.60 {
            return torso_hit;
        }

        let p_head = (pose.head_rot_inv * (world_p - HEAD_PIVOT)) / HEAD_SCALE;
        let mut head_hit = self.eval_head_only(p_head, pose);
        head_hit.dist *= HEAD_SCALE;

        hit_smin(torso_hit, head_hit.dist, head_hit.mat, 0.05)
    }

    fn handles_own_rotation(&self) -> bool {
        true
    }
}

const FAIR_SKIN: [f32; 3] = [0.96, 0.84, 0.76];
const WARM_SKIN: [f32; 3] = [0.91, 0.74, 0.62];
const TAN_SKIN: [f32; 3] = [0.87, 0.67, 0.52];
const PALE_SKIN: [f32; 3] = [0.94, 0.90, 0.95];
const ROSY_BLUSH: [f32; 3] = [0.98, 0.45, 0.56];

/// Build all 50 sculpted half-body 3D anime characters (25 Female + 25 Male).
pub fn builtin_anime_characters() -> Vec<AnimeCharacter> {
    let mut list = Vec::with_capacity(50);
    list.extend(builtin_female_anime());
    list.extend(builtin_male_anime());
    list
}

/// 25 sculpted half-body Female Anime Characters (`anime-female`).
pub fn builtin_female_anime() -> Vec<AnimeCharacter> {
    vec![
        // 1. Schoolgirl
        AnimeCharacter {
            id: "sakura_school",
            display_name: "Sakura (Schoolgirl)",
            group: "anime-female",
            tags: &["anime", "school"],
            description: "Pink bob cut with cherry clip and navy sailor uniform",
            palette: PaletteKind::Sunset,
            body: BodyType::Female,
            hair: HairStyle::BobCut,
            accessory: AccessoryStyle::SakuraClip,
            outfit: OutfitStyle::SailorUniform,
            eye_size: 0.24,
            jaw_taper: 0.85,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.98, 0.56, 0.74]),
                pupil: Some([0.16, 0.74, 0.48]),
                accessory: Some([1.0, 0.88, 0.94]),
                accent: Some([0.92, 0.18, 0.26]),
                outfit: Some([0.14, 0.20, 0.40]),
                outfit_trim: Some([0.96, 0.97, 1.0]),
                blush: Some(ROSY_BLUSH),
                rim: Some([1.0, 0.56, 0.82]),
                ..Default::default()
            },
        },
        // 2. Class Rep
        AnimeCharacter {
            id: "class_rep",
            display_name: "Aoi (Class Rep)",
            group: "anime-female",
            tags: &["anime", "school"],
            description: "Long navy hair, sleek anime glasses, and crisp academy blazer",
            palette: PaletteKind::Studio,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::Glasses,
            outfit: OutfitStyle::SchoolBlazer,
            eye_size: 0.22,
            jaw_taper: 0.86,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.14, 0.20, 0.42]),
                pupil: Some([0.22, 0.48, 0.92]),
                accessory: Some([0.84, 0.24, 0.30]),
                accent: Some([0.88, 0.22, 0.28]),
                outfit: Some([0.20, 0.24, 0.34]),
                outfit_trim: Some([0.97, 0.97, 0.99]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.48, 0.72, 1.0]),
                ..Default::default()
            },
        },
        // 3. Gyaru (PG-13 Glam)
        AnimeCharacter {
            id: "gyaru",
            display_name: "Mika (Gyaru)",
            group: "anime-female",
            tags: &["anime", "school", "glam"],
            description: "Blonde twin-tails with stylish off-shoulder cardigan and choker",
            palette: PaletteKind::Sunset,
            body: BodyType::Female,
            hair: HairStyle::TwinTails,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::OffShoulderGlam,
            eye_size: 0.25,
            jaw_taper: 0.88,
            blush: true,
            fangs: true,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(TAN_SKIN),
                hair: Some([0.98, 0.82, 0.34]),
                pupil: Some([0.96, 0.38, 0.68]),
                accessory: Some([0.16, 0.14, 0.20]),
                accent: Some([1.0, 0.28, 0.66]),
                outfit: Some([0.96, 0.52, 0.72]),
                outfit_trim: Some([1.0, 0.90, 0.95]),
                blush: Some(ROSY_BLUSH),
                rim: Some([1.0, 0.62, 0.82]),
                ..Default::default()
            },
        },
        // 4. Pop Idol (PG-13 Glam)
        AnimeCharacter {
            id: "pop_idol",
            display_name: "Hana (Pop Idol)",
            group: "anime-female",
            tags: &["anime", "glam"],
            description: "Coral-rose stage idol with headset mic and off-shoulder top",
            palette: PaletteKind::Neon,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::IdolHeadset,
            outfit: OutfitStyle::OffShoulderGlam,
            eye_size: 0.25,
            jaw_taper: 0.88,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([1.0, 0.42, 0.52]),
                pupil: Some([0.48, 0.28, 0.98]),
                accessory: Some([1.0, 0.86, 0.24]),
                accent: Some([0.20, 0.92, 0.98]),
                outfit: Some([0.92, 0.20, 0.58]),
                outfit_trim: Some([1.0, 0.92, 0.42]),
                blush: Some(ROSY_BLUSH),
                rim: Some([1.0, 0.48, 0.84]),
                accessory_emissive: 0.25,
                ..Default::default()
            },
        },
        // 5. Summer Beach Idol (PG-13 Glam)
        AnimeCharacter {
            id: "summer_idol",
            display_name: "Nami (Summer Beach)",
            group: "anime-female",
            tags: &["anime", "glam"],
            description: "Sun-kissed anime resort style with straw hat and tropical halter",
            palette: PaletteKind::Sunset,
            body: BodyType::Female,
            hair: HairStyle::StrawHat,
            accessory: AccessoryStyle::SakuraClip,
            outfit: OutfitStyle::SummerHalter,
            eye_size: 0.24,
            jaw_taper: 0.86,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(TAN_SKIN),
                hair: Some([0.98, 0.56, 0.20]),
                pupil: Some([0.14, 0.72, 0.96]),
                accessory: Some([0.98, 0.84, 0.40]),
                accent: Some([1.0, 0.30, 0.48]),
                outfit: Some([0.14, 0.78, 0.92]),
                outfit_trim: Some([1.0, 0.94, 0.88]),
                blush: Some(ROSY_BLUSH),
                rim: Some([1.0, 0.84, 0.36]),
                ..Default::default()
            },
        },
        // 6. Bunny Hostess (PG-13 Glam)
        AnimeCharacter {
            id: "bunny_hostess",
            display_name: "Luna (Bunny Hostess)",
            group: "anime-female",
            tags: &["anime", "glam"],
            description: "Silver-violet anime bunny ears, strapless corset, and bowtie choker",
            palette: PaletteKind::Neon,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::BunnyEars,
            outfit: OutfitStyle::StraplessCorset,
            eye_size: 0.24,
            jaw_taper: 0.90,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.80, 0.76, 0.96]),
                pupil: Some([0.92, 0.22, 0.62]),
                accessory: Some([0.16, 0.14, 0.24]),
                accent: Some([0.96, 0.18, 0.42]),
                outfit: Some([0.16, 0.14, 0.24]),
                outfit_trim: Some([0.98, 0.96, 1.0]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.96, 0.38, 0.88]),
                ..Default::default()
            },
        },
        // 7. Valkyrie Warrior
        AnimeCharacter {
            id: "valkyrie",
            display_name: "Freya (Valkyrie)",
            group: "anime-female",
            tags: &["anime", "warriors", "fantasy"],
            description: "Platinum blonde warrior with winged tiara and gleaming gold armor",
            palette: PaletteKind::Ghost,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::Tiara,
            outfit: OutfitStyle::ValkyrieArmor,
            eye_size: 0.23,
            jaw_taper: 0.86,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.98, 0.94, 0.78]),
                pupil: Some([0.20, 0.66, 0.98]),
                accessory: Some([0.98, 0.82, 0.26]),
                accent: Some([0.24, 0.88, 1.0]),
                outfit: Some([0.90, 0.93, 0.98]),
                outfit_trim: Some([0.96, 0.80, 0.28]),
                rim: Some([0.98, 0.88, 0.46]),
                accent_emissive: 0.35,
                ..Default::default()
            },
        },
        // 8. Swordswoman
        AnimeCharacter {
            id: "swordswoman",
            display_name: "Kaede (Blade Maiden)",
            group: "anime-female",
            tags: &["anime", "warriors"],
            description: "Crimson high-ponytail swordswoman in martial haori",
            palette: PaletteKind::Sunset,
            body: BodyType::Female,
            hair: HairStyle::HighPonytail,
            accessory: AccessoryStyle::Headband,
            outfit: OutfitStyle::MartialGi,
            eye_size: 0.22,
            jaw_taper: 0.82,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.84, 0.16, 0.24]),
                pupil: Some([0.98, 0.68, 0.16]),
                accessory: Some([0.96, 0.94, 0.92]),
                accent: Some([0.96, 0.78, 0.22]),
                outfit: Some([0.18, 0.18, 0.26]),
                outfit_trim: Some([0.88, 0.18, 0.24]),
                rim: Some([1.0, 0.42, 0.34]),
                ..Default::default()
            },
        },
        // 9. Kunoichi
        AnimeCharacter {
            id: "kunoichi",
            display_name: "Yuki (Kunoichi)",
            group: "anime-female",
            tags: &["anime", "warriors", "glam"],
            description: "Indigo-haired female ninja with headband, wrap top, and crimson scarf",
            palette: PaletteKind::Robot,
            body: BodyType::Female,
            hair: HairStyle::HighPonytail,
            accessory: AccessoryStyle::Headband,
            outfit: OutfitStyle::KunoichiWrap,
            eye_size: 0.23,
            jaw_taper: 0.86,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.18, 0.24, 0.48]),
                pupil: Some([0.32, 0.84, 0.98]),
                accessory: Some([0.74, 0.80, 0.88]),
                accent: Some([0.92, 0.18, 0.28]),
                outfit: Some([0.16, 0.18, 0.28]),
                outfit_trim: Some([0.34, 0.40, 0.56]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.36, 0.76, 1.0]),
                ..Default::default()
            },
        },
        // 10. Arcane Witch
        AnimeCharacter {
            id: "witch",
            display_name: "Lilith (Arcane Witch)",
            group: "anime-female",
            tags: &["anime", "mages", "fantasy"],
            description: "Violet-haired witch with tilted pointed hat and star-brooch cloak",
            palette: PaletteKind::Neon,
            body: BodyType::Female,
            hair: HairStyle::WizardHat,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::MageCloak,
            eye_size: 0.24,
            jaw_taper: 0.86,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.62, 0.34, 0.94]),
                pupil: Some([1.0, 0.74, 0.18]),
                accessory: Some([0.18, 0.18, 0.42]),
                accent: Some([1.0, 0.82, 0.22]),
                outfit: Some([0.22, 0.16, 0.44]),
                outfit_trim: Some([0.98, 0.78, 0.24]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.72, 0.44, 1.0]),
                accent_emissive: 0.35,
                ..Default::default()
            },
        },
        // 11. Shrine Maiden
        AnimeCharacter {
            id: "priestess",
            display_name: "Miko (Shrine Maiden)",
            group: "anime-female",
            tags: &["anime", "mages", "fantasy"],
            description: "Jet-black hair with red ribbon and traditional white-crimson kimono",
            palette: PaletteKind::Sunset,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::Headband,
            outfit: OutfitStyle::ShrineKimono,
            eye_size: 0.23,
            jaw_taper: 0.86,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.12, 0.12, 0.18]),
                pupil: Some([0.82, 0.20, 0.28]),
                accessory: Some([0.92, 0.18, 0.22]),
                accent: Some([0.92, 0.16, 0.20]),
                outfit: Some([0.96, 0.96, 0.98]),
                outfit_trim: Some([0.90, 0.16, 0.22]),
                blush: Some(ROSY_BLUSH),
                rim: Some([1.0, 0.48, 0.52]),
                ..Default::default()
            },
        },
        // 12. Ice Queen Mage
        AnimeCharacter {
            id: "ice_queen",
            display_name: "Elsaia (Frost Mage)",
            group: "anime-female",
            tags: &["anime", "mages", "glam"],
            description: "Crystal-blue flowing hair, frost tiara crown, and off-shoulder gown",
            palette: PaletteKind::Ocean,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::CrystalCrown,
            outfit: OutfitStyle::OffShoulderGlam,
            eye_size: 0.23,
            jaw_taper: 0.90,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(PALE_SKIN),
                hair: Some([0.74, 0.92, 1.0]),
                pupil: Some([0.22, 0.78, 1.0]),
                accessory: Some([0.52, 0.94, 1.0]),
                accent: Some([0.86, 0.98, 1.0]),
                outfit: Some([0.24, 0.58, 0.92]),
                outfit_trim: Some([0.84, 0.96, 1.0]),
                rim: Some([0.46, 0.94, 1.0]),
                accessory_emissive: 0.35,
                ..Default::default()
            },
        },
        // 13. High Elf Archer
        AnimeCharacter {
            id: "elf_archer",
            display_name: "Sylph (Elf Archer)",
            group: "anime-female",
            tags: &["anime", "mages", "warriors", "fantasy"],
            description: "Golden hair, long elf ears, emerald circlet, and forest armor",
            palette: PaletteKind::Alien,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::ElfEars,
            outfit: OutfitStyle::ValkyrieArmor,
            eye_size: 0.23,
            jaw_taper: 0.90,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.98, 0.86, 0.42]),
                pupil: Some([0.18, 0.80, 0.46]),
                accessory: Some([0.98, 0.82, 0.26]),
                accent: Some([0.20, 0.96, 0.56]),
                outfit: Some([0.18, 0.48, 0.30]),
                outfit_trim: Some([0.94, 0.80, 0.32]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.42, 1.0, 0.64]),
                accent_emissive: 0.30,
                ..Default::default()
            },
        },
        // 14. Kitsune Spirit
        AnimeCharacter {
            id: "kitsune_bride",
            display_name: "Tamamo (Kitsune)",
            group: "anime-female",
            tags: &["anime", "fantasy", "glam"],
            description: "Snow-white hair, crimson-tipped fox ears, and ornate gold kimono",
            palette: PaletteKind::Ghost,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::FoxEars,
            outfit: OutfitStyle::ShrineKimono,
            eye_size: 0.23,
            jaw_taper: 0.90,
            blush: true,
            fangs: true,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some(PALE_SKIN),
                hair: Some([0.95, 0.96, 1.0]),
                pupil: Some([0.98, 0.56, 0.14]),
                accessory: Some([0.98, 0.80, 0.24]),
                accent: Some([0.94, 0.20, 0.24]),
                outfit: Some([0.82, 0.16, 0.24]),
                outfit_trim: Some([0.98, 0.82, 0.28]),
                blush: Some(ROSY_BLUSH),
                rim: Some([1.0, 0.52, 0.36]),
                pupil_emissive: 0.28,
                ..Default::default()
            },
        },
        // 15. Neko Maid
        AnimeCharacter {
            id: "neko_maid",
            display_name: "Mochi (Neko Maid)",
            group: "anime-female",
            tags: &["anime", "fantasy"],
            description: "Lavender bob, twitching cat ears, maid frills, and pinafore dress",
            palette: PaletteKind::Neon,
            body: BodyType::Female,
            hair: HairStyle::BobCut,
            accessory: AccessoryStyle::CatEars,
            outfit: OutfitStyle::MaidDress,
            eye_size: 0.25,
            jaw_taper: 0.86,
            blush: true,
            fangs: true,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.68, 0.50, 0.98]),
                pupil: Some([0.98, 0.76, 0.18]),
                accent: Some([0.98, 0.36, 0.68]),
                outfit: Some([0.16, 0.16, 0.24]),
                outfit_trim: Some([0.97, 0.98, 1.0]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.82, 0.56, 1.0]),
                ..Default::default()
            },
        },
        // 16. Gothic Lolita
        AnimeCharacter {
            id: "gothic_lady",
            display_name: "Celeste (Gothic)",
            group: "anime-female",
            tags: &["anime", "glam"],
            description: "Deep plum twin hair buns and Victorian lace gothic corset dress",
            palette: PaletteKind::Neon,
            body: BodyType::Female,
            hair: HairStyle::TwinBuns,
            accessory: AccessoryStyle::MaidFrill,
            outfit: OutfitStyle::GothicDress,
            eye_size: 0.24,
            jaw_taper: 0.88,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(PALE_SKIN),
                hair: Some([0.30, 0.14, 0.44]),
                pupil: Some([0.82, 0.26, 0.98]),
                accessory: Some([0.94, 0.92, 0.98]),
                accent: Some([0.90, 0.16, 0.36]),
                outfit: Some([0.22, 0.12, 0.32]),
                outfit_trim: Some([0.96, 0.94, 0.98]),
                blush: Some([0.92, 0.42, 0.66]),
                rim: Some([0.82, 0.36, 1.0]),
                ..Default::default()
            },
        },
        // 17. Vampire Countess (PG-13 Glam)
        AnimeCharacter {
            id: "vampire_countess",
            display_name: "Carmilla (Vampire)",
            group: "anime-female",
            tags: &["anime", "fantasy", "glam"],
            description: "Nocturnal noble with ruby eyes, fangs, choker, and crimson corset",
            palette: PaletteKind::Ghost,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::CrystalCrown,
            outfit: OutfitStyle::StraplessCorset,
            eye_size: 0.23,
            jaw_taper: 0.92,
            blush: false,
            fangs: true,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some(PALE_SKIN),
                hair: Some([0.14, 0.12, 0.22]),
                pupil: Some([0.98, 0.12, 0.24]),
                accessory: Some([0.90, 0.18, 0.28]),
                accent: Some([0.96, 0.16, 0.28]),
                outfit: Some([0.52, 0.08, 0.18]),
                outfit_trim: Some([0.16, 0.14, 0.22]),
                rim: Some([0.96, 0.20, 0.42]),
                pupil_emissive: 0.45,
                ..Default::default()
            },
        },
        // 18. Oni Demon Princess (PG-13 Glam)
        AnimeCharacter {
            id: "demon_princess",
            display_name: "Akane (Oni Princess)",
            group: "anime-female",
            tags: &["anime", "warriors", "fantasy", "glam"],
            description: "Ruby shaggy hair, twin forehead horns, and off-shoulder battle top",
            palette: PaletteKind::Sunset,
            body: BodyType::Female,
            hair: HairStyle::ShaggyWild,
            accessory: AccessoryStyle::OniHorns,
            outfit: OutfitStyle::OffShoulderGlam,
            eye_size: 0.24,
            jaw_taper: 0.84,
            blush: true,
            fangs: true,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.78, 0.14, 0.28]),
                pupil: Some([1.0, 0.82, 0.16]),
                accessory: Some([0.96, 0.90, 0.78]),
                accent: Some([1.0, 0.76, 0.22]),
                outfit: Some([0.24, 0.12, 0.22]),
                outfit_trim: Some([0.96, 0.28, 0.24]),
                blush: Some(ROSY_BLUSH),
                rim: Some([1.0, 0.32, 0.44]),
                pupil_emissive: 0.35,
                ..Default::default()
            },
        },
        // 19. Seraph Angel
        AnimeCharacter {
            id: "angel_seraph",
            display_name: "Sera (Seraph Angel)",
            group: "anime-female",
            tags: &["anime", "fantasy"],
            description: "Golden halo, feathered ear-wings, and luminous ivory celestial gown",
            palette: PaletteKind::Ghost,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::AngelHalo,
            outfit: OutfitStyle::OffShoulderGlam,
            eye_size: 0.24,
            jaw_taper: 0.88,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.98, 0.92, 0.72]),
                pupil: Some([0.26, 0.72, 1.0]),
                accessory: Some([1.0, 0.86, 0.28]),
                accent: Some([0.46, 0.86, 1.0]),
                outfit: Some([0.96, 0.97, 1.0]),
                outfit_trim: Some([0.98, 0.84, 0.32]),
                blush: Some(ROSY_BLUSH),
                rim: Some([1.0, 0.92, 0.56]),
                accessory_emissive: 0.45,
                ..Default::default()
            },
        },
        // 20. Ocean Siren (PG-13 Glam)
        AnimeCharacter {
            id: "siren",
            display_name: "Coral (Ocean Siren)",
            group: "anime-female",
            tags: &["anime", "fantasy", "glam"],
            description: "Flowing turquoise waves, pearl tiara, and shimmering ocean halter",
            palette: PaletteKind::Ocean,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::Tiara,
            outfit: OutfitStyle::SummerHalter,
            eye_size: 0.25,
            jaw_taper: 0.88,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.16, 0.86, 0.84]),
                pupil: Some([0.96, 0.36, 0.72]),
                accessory: Some([0.98, 0.94, 0.88]),
                accent: Some([1.0, 0.52, 0.64]),
                outfit: Some([0.24, 0.76, 0.92]),
                outfit_trim: Some([0.98, 0.92, 0.84]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.24, 0.96, 1.0]),
                ..Default::default()
            },
        },
        // 21. Cyberpunk Diva (PG-13 Glam + Sci-Fi)
        AnimeCharacter {
            id: "cyber_diva",
            display_name: "Nova (Cyber Diva)",
            group: "anime-female",
            tags: &["anime", "scifi", "glam"],
            description: "Electric-cyan undercut, neon magenta visor, and glowing tech suit",
            palette: PaletteKind::Neon,
            body: BodyType::Female,
            hair: HairStyle::UndercutCyber,
            accessory: AccessoryStyle::CyberVisor,
            outfit: OutfitStyle::CyberSuit,
            eye_size: 0.23,
            jaw_taper: 0.86,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.08, 0.92, 0.98]),
                accessory: Some([0.98, 0.16, 0.74]),
                accent: Some([0.98, 0.86, 0.16]),
                outfit: Some([0.14, 0.16, 0.28]),
                outfit_trim: Some([0.08, 0.94, 0.98]),
                rim: Some([0.0, 1.0, 0.92]),
                accessory_emissive: 0.45,
                accent_emissive: 0.35,
                ..Default::default()
            },
        },
        // 22. Mecha Pilot Girl
        AnimeCharacter {
            id: "mecha_girl",
            display_name: "Rei (Mecha Pilot)",
            group: "anime-female",
            tags: &["anime", "scifi"],
            description: "Sleek ice-blue bob and futuristic white-and-crimson anime plugsuit",
            palette: PaletteKind::Robot,
            body: BodyType::Female,
            hair: HairStyle::BobCut,
            accessory: AccessoryStyle::IdolHeadset,
            outfit: OutfitStyle::CyberSuit,
            eye_size: 0.24,
            jaw_taper: 0.88,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(PALE_SKIN),
                hair: Some([0.54, 0.82, 0.98]),
                pupil: Some([0.96, 0.22, 0.26]),
                accessory: Some([0.92, 0.95, 0.99]),
                accent: Some([0.95, 0.20, 0.26]),
                outfit: Some([0.90, 0.93, 0.98]),
                outfit_trim: Some([0.94, 0.20, 0.26]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.32, 0.84, 1.0]),
                ..Default::default()
            },
        },
        // 23. Astro Girl
        AnimeCharacter {
            id: "astro_girl",
            display_name: "Stella (Astro Girl)",
            group: "anime-female",
            tags: &["anime", "scifi"],
            description: "Retro-anime space explorer with helmet frame, antennae, and space suit",
            palette: PaletteKind::Ocean,
            body: BodyType::Female,
            hair: HairStyle::AstroHelmet,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::CyberSuit,
            eye_size: 0.24,
            jaw_taper: 0.84,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.98, 0.50, 0.22]),
                pupil: Some([0.18, 0.64, 0.98]),
                accessory: Some([0.92, 0.95, 0.99]),
                accent: Some([0.14, 0.94, 0.98]),
                outfit: Some([0.90, 0.94, 0.99]),
                outfit_trim: Some([0.98, 0.48, 0.20]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.38, 0.90, 1.0]),
                accent_emissive: 0.40,
                ..Default::default()
            },
        },
        // 24. Dragon Maiden
        AnimeCharacter {
            id: "dragon_maiden",
            display_name: "Tiamat (Dragon Maiden)",
            group: "anime-female",
            tags: &["anime", "warriors", "fantasy"],
            description: "Emerald dragon-kin warrior with swept horns and gilded scale armor",
            palette: PaletteKind::Alien,
            body: BodyType::Female,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::DragonHorns,
            outfit: OutfitStyle::ValkyrieArmor,
            eye_size: 0.23,
            jaw_taper: 0.86,
            blush: false,
            fangs: true,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.12, 0.68, 0.58]),
                pupil: Some([1.0, 0.68, 0.12]),
                accessory: Some([0.24, 0.22, 0.30]),
                accent: Some([1.0, 0.74, 0.18]),
                outfit: Some([0.12, 0.44, 0.38]),
                outfit_trim: Some([0.96, 0.78, 0.24]),
                rim: Some([0.24, 0.98, 0.74]),
                pupil_emissive: 0.38,
                ..Default::default()
            },
        },
        // 25. Shiba Kemono Girl
        AnimeCharacter {
            id: "shiba_girl",
            display_name: "Koro (Shiba Girl)",
            group: "anime-female",
            tags: &["anime", "fantasy"],
            description: "Fluffy warm-tan shiba-inu kemonomimi in a cozy anime hoodie",
            palette: PaletteKind::Sunset,
            body: BodyType::Female,
            hair: HairStyle::BobCut,
            accessory: AccessoryStyle::ShibaEars,
            outfit: OutfitStyle::HoodieCasual,
            eye_size: 0.25,
            jaw_taper: 0.78,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.92, 0.62, 0.30]),
                pupil: Some([0.38, 0.22, 0.14]),
                outfit: Some([0.92, 0.28, 0.28]),
                outfit_trim: Some([0.98, 0.96, 0.92]),
                blush: Some(ROSY_BLUSH),
                rim: Some([1.0, 0.74, 0.38]),
                ..Default::default()
            },
        },
    ]
}

/// 25 sculpted half-body Male Anime Characters (`anime-male`).
pub fn builtin_male_anime() -> Vec<AnimeCharacter> {
    vec![
        // 1. Shonen Protagonist
        AnimeCharacter {
            id: "shonen",
            display_name: "Ren (Shonen Hero)",
            group: "anime-male",
            tags: &["anime", "warriors"],
            description: "Spiky golden protagonist with crimson headband and heroic gi",
            palette: PaletteKind::Sunset,
            body: BodyType::Male,
            hair: HairStyle::SpikyShonen,
            accessory: AccessoryStyle::Headband,
            outfit: OutfitStyle::MartialGi,
            eye_size: 0.21,
            jaw_taper: 0.68,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.98, 0.74, 0.14]),
                pupil: Some([0.12, 0.48, 0.96]),
                accessory: Some([0.92, 0.18, 0.22]),
                outfit: Some([0.94, 0.42, 0.12]),
                outfit_trim: Some([0.14, 0.24, 0.56]),
                rim: Some([1.0, 0.72, 0.22]),
                ..Default::default()
            },
        },
        // 2. Ronin Samurai
        AnimeCharacter {
            id: "samurai",
            display_name: "Kenshin (Samurai)",
            group: "anime-male",
            tags: &["anime", "warriors"],
            description: "Stoic ronin with chonmage topknot, cheek scar, and layered kimono",
            palette: PaletteKind::Studio,
            body: BodyType::Male,
            hair: HairStyle::RoninTopknot,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::ShrineKimono,
            eye_size: 0.19,
            jaw_taper: 0.58,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: true,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.14, 0.18, 0.30]),
                pupil: Some([0.18, 0.22, 0.28]),
                accessory: Some([0.92, 0.24, 0.20]),
                accent: Some([0.88, 0.20, 0.24]),
                outfit: Some([0.16, 0.22, 0.38]),
                outfit_trim: Some([0.90, 0.92, 0.96]),
                blush: Some([0.76, 0.26, 0.28]),
                rim: Some([0.52, 0.72, 1.0]),
                ..Default::default()
            },
        },
        // 3. Shadow Shinobi
        AnimeCharacter {
            id: "shinobi",
            display_name: "Kage (Shinobi)",
            group: "anime-male",
            tags: &["anime", "warriors"],
            description: "Stealth ninja with metal headband plate, lower mask, and scarf",
            palette: PaletteKind::Robot,
            body: BodyType::Male,
            hair: HairStyle::SpikyShonen,
            accessory: AccessoryStyle::ShinobiMask,
            outfit: OutfitStyle::KunoichiWrap,
            eye_size: 0.20,
            jaw_taper: 0.65,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.16, 0.20, 0.32]),
                pupil: Some([0.92, 0.18, 0.22]),
                accessory: Some([0.14, 0.20, 0.30]),
                accent: Some([0.76, 0.82, 0.90]),
                outfit: Some([0.16, 0.26, 0.24]),
                outfit_trim: Some([0.32, 0.38, 0.48]),
                rim: Some([0.36, 0.66, 1.0]),
                pupil_emissive: 0.35,
                ..Default::default()
            },
        },
        // 4. Holy Paladin
        AnimeCharacter {
            id: "paladin",
            display_name: "Arthur (Paladin)",
            group: "anime-male",
            tags: &["anime", "warriors", "fantasy"],
            description: "Golden-haired noble knight in broad silver-gold plate armor",
            palette: PaletteKind::Ghost,
            body: BodyType::Male,
            hair: HairStyle::TousledNeat,
            accessory: AccessoryStyle::Tiara,
            outfit: OutfitStyle::ValkyrieArmor,
            eye_size: 0.20,
            jaw_taper: 0.64,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.96, 0.82, 0.34]),
                pupil: Some([0.20, 0.56, 0.96]),
                accessory: Some([0.96, 0.80, 0.26]),
                accent: Some([0.24, 0.66, 1.0]),
                outfit: Some([0.76, 0.82, 0.90]),
                outfit_trim: Some([0.96, 0.80, 0.26]),
                rim: Some([0.62, 0.84, 1.0]),
                ..Default::default()
            },
        },
        // 5. Dark Berserker
        AnimeCharacter {
            id: "berserker",
            display_name: "Gutsan (Berserker)",
            group: "anime-male",
            tags: &["anime", "warriors"],
            description: "Scarred spiky-haired swordsman in jagged black iron plate",
            palette: PaletteKind::Ghost,
            body: BodyType::Male,
            hair: HairStyle::SpikyShonen,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::ValkyrieArmor,
            eye_size: 0.19,
            jaw_taper: 0.52,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: true,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.12, 0.12, 0.16]),
                pupil: Some([0.92, 0.22, 0.22]),
                accessory: Some([0.42, 0.44, 0.50]),
                accent: Some([0.90, 0.16, 0.18]),
                outfit: Some([0.16, 0.17, 0.22]),
                outfit_trim: Some([0.36, 0.38, 0.46]),
                blush: Some([0.76, 0.26, 0.26]),
                rim: Some([0.88, 0.24, 0.28]),
                ..Default::default()
            },
        },
        // 6. Dragon Slayer
        AnimeCharacter {
            id: "dragon_slayer",
            display_name: "Ignis (Dragon Slayer)",
            group: "anime-male",
            tags: &["anime", "warriors", "fantasy"],
            description: "Crimson-maned dragon warrior with swept horns and martial scarf",
            palette: PaletteKind::Sunset,
            body: BodyType::Male,
            hair: HairStyle::ShaggyWild,
            accessory: AccessoryStyle::DragonHorns,
            outfit: OutfitStyle::KunoichiWrap,
            eye_size: 0.21,
            jaw_taper: 0.66,
            blush: false,
            fangs: true,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.92, 0.26, 0.22]),
                pupil: Some([1.0, 0.72, 0.12]),
                accessory: Some([0.24, 0.20, 0.24]),
                accent: Some([0.98, 0.88, 0.76]),
                outfit: Some([0.20, 0.16, 0.22]),
                outfit_trim: Some([0.98, 0.58, 0.16]),
                rim: Some([1.0, 0.46, 0.18]),
                pupil_emissive: 0.40,
                ..Default::default()
            },
        },
        // 7. Dark Mage
        AnimeCharacter {
            id: "dark_mage",
            display_name: "Vex (Dark Warlock)",
            group: "anime-male",
            tags: &["anime", "mages", "fantasy"],
            description: "Silver-violet sorcerer in high-collar obsidian mantle with glowing gem",
            palette: PaletteKind::Neon,
            body: BodyType::Male,
            hair: HairStyle::ShaggyWild,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::MageCloak,
            eye_size: 0.20,
            jaw_taper: 0.74,
            blush: false,
            fangs: false,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some(PALE_SKIN),
                hair: Some([0.66, 0.58, 0.86]),
                pupil: Some([0.78, 0.24, 1.0]),
                accent: Some([0.84, 0.24, 1.0]),
                outfit: Some([0.16, 0.12, 0.28]),
                outfit_trim: Some([0.48, 0.24, 0.82]),
                rim: Some([0.72, 0.34, 1.0]),
                pupil_emissive: 0.45,
                accent_emissive: 0.50,
                ..Default::default()
            },
        },
        // 8. State Alchemist
        AnimeCharacter {
            id: "alchemist",
            display_name: "Edric (Alchemist)",
            group: "anime-male",
            tags: &["anime", "mages"],
            description: "Golden-haired alchemist with ahoge cowlick and crimson longcoat",
            palette: PaletteKind::Sunset,
            body: BodyType::Male,
            hair: HairStyle::ChibiAhoge,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::MageCloak,
            eye_size: 0.22,
            jaw_taper: 0.74,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.98, 0.82, 0.24]),
                pupil: Some([0.96, 0.72, 0.16]),
                accent: Some([0.94, 0.86, 0.72]),
                outfit: Some([0.86, 0.16, 0.20]),
                outfit_trim: Some([0.18, 0.18, 0.22]),
                rim: Some([1.0, 0.62, 0.26]),
                ..Default::default()
            },
        },
        // 9. Necromancer / Reaper
        AnimeCharacter {
            id: "necromancer",
            display_name: "Reaper (Shinigami)",
            group: "anime-male",
            tags: &["anime", "mages", "fantasy"],
            description: "Deep hooded shinigami with silver bangs and spectral cyan eyes",
            palette: PaletteKind::Ghost,
            body: BodyType::Male,
            hair: HairStyle::ReaperHood,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::MageCloak,
            eye_size: 0.21,
            jaw_taper: 0.76,
            blush: false,
            fangs: false,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some([0.78, 0.82, 0.90]),
                hair: Some([0.12, 0.14, 0.22]),
                accent: Some([0.18, 0.94, 0.96]),
                pupil: Some([0.14, 0.98, 0.96]),
                outfit: Some([0.12, 0.14, 0.22]),
                outfit_trim: Some([0.30, 0.42, 0.56]),
                rim: Some([0.22, 0.92, 1.0]),
                pupil_emissive: 0.65,
                accent_emissive: 0.45,
                ..Default::default()
            },
        },
        // 10. Grand Sage Mage
        AnimeCharacter {
            id: "arcane_sage",
            display_name: "Merlinus (Sage)",
            group: "anime-male",
            tags: &["anime", "mages", "fantasy"],
            description: "Arcane grand mage with sapphire pointed hat and starry cloak",
            palette: PaletteKind::Ocean,
            body: BodyType::Male,
            hair: HairStyle::WizardHat,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::MageCloak,
            eye_size: 0.20,
            jaw_taper: 0.70,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.84, 0.88, 0.96]),
                pupil: Some([0.24, 0.76, 1.0]),
                accessory: Some([0.14, 0.24, 0.54]),
                accent: Some([1.0, 0.84, 0.24]),
                outfit: Some([0.14, 0.26, 0.56]),
                outfit_trim: Some([0.98, 0.82, 0.26]),
                rim: Some([0.36, 0.78, 1.0]),
                accent_emissive: 0.35,
                ..Default::default()
            },
        },
        // 11. Elf Prince
        AnimeCharacter {
            id: "elf_prince",
            display_name: "Legol (Elf Prince)",
            group: "anime-male",
            tags: &["anime", "mages", "fantasy"],
            description: "Silver-blonde elven prince with long pointed ears and royal cloak",
            palette: PaletteKind::Alien,
            body: BodyType::Male,
            hair: HairStyle::SweptLong,
            accessory: AccessoryStyle::ElfEars,
            outfit: OutfitStyle::MageCloak,
            eye_size: 0.21,
            jaw_taper: 0.82,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.92, 0.90, 0.74]),
                pupil: Some([0.22, 0.80, 0.52]),
                accessory: Some([0.96, 0.82, 0.28]),
                accent: Some([0.24, 0.94, 0.58]),
                outfit: Some([0.16, 0.42, 0.30]),
                outfit_trim: Some([0.92, 0.80, 0.34]),
                rim: Some([0.42, 0.98, 0.68]),
                ..Default::default()
            },
        },
        // 12. Vampire Lord
        AnimeCharacter {
            id: "vampire_lord",
            display_name: "Alucard (Vampire Lord)",
            group: "anime-male",
            tags: &["anime", "fantasy"],
            description: "Aristocratic crimson-eyed vampire with slicked hair and high tux collar",
            palette: PaletteKind::Ghost,
            body: BodyType::Male,
            hair: HairStyle::SlickBack,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::ButlerTux,
            eye_size: 0.20,
            jaw_taper: 0.78,
            blush: false,
            fangs: true,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some(PALE_SKIN),
                hair: Some([0.14, 0.12, 0.20]),
                pupil: Some([0.98, 0.14, 0.22]),
                accent: Some([0.88, 0.12, 0.20]),
                outfit: Some([0.16, 0.12, 0.20]),
                outfit_trim: Some([0.94, 0.92, 0.96]),
                rim: Some([0.92, 0.20, 0.36]),
                pupil_emissive: 0.45,
                ..Default::default()
            },
        },
        // 13. Demon King
        AnimeCharacter {
            id: "demon_king",
            display_name: "Maou (Demon King)",
            group: "anime-male",
            tags: &["anime", "warriors", "fantasy"],
            description: "Horned overlord with wild dark mane, golden slit eyes, and obsidian plate",
            palette: PaletteKind::Sunset,
            body: BodyType::Male,
            hair: HairStyle::ShaggyWild,
            accessory: AccessoryStyle::OniHorns,
            outfit: OutfitStyle::ValkyrieArmor,
            eye_size: 0.20,
            jaw_taper: 0.60,
            blush: false,
            fangs: true,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some([0.88, 0.74, 0.74]),
                hair: Some([0.24, 0.10, 0.20]),
                pupil: Some([1.0, 0.78, 0.14]),
                accessory: Some([0.96, 0.88, 0.74]),
                accent: Some([0.98, 0.22, 0.24]),
                outfit: Some([0.18, 0.14, 0.24]),
                outfit_trim: Some([0.92, 0.22, 0.26]),
                rim: Some([1.0, 0.28, 0.28]),
                pupil_emissive: 0.42,
                ..Default::default()
            },
        },
        // 14. Mecha Ace Pilot
        AnimeCharacter {
            id: "mecha_ace",
            display_name: "Shinji (Mecha Ace)",
            group: "anime-male",
            tags: &["anime", "scifi"],
            description: "Futuristic anime helmet with sweeping crimson fins and HUD plugsuit",
            palette: PaletteKind::Robot,
            body: BodyType::Male,
            hair: HairStyle::MechaHelmet,
            accessory: AccessoryStyle::CyberVisor,
            outfit: OutfitStyle::CyberSuit,
            eye_size: 0.20,
            jaw_taper: 0.65,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.90, 0.93, 0.98]),
                accent: Some([0.95, 0.20, 0.26]),
                accessory: Some([0.10, 0.92, 1.0]),
                outfit: Some([0.86, 0.90, 0.96]),
                outfit_trim: Some([0.16, 0.52, 0.96]),
                rim: Some([0.15, 0.90, 1.0]),
                accessory_emissive: 0.45,
                ..Default::default()
            },
        },
        // 15. Cyber Hacker
        AnimeCharacter {
            id: "cyber_hacker",
            display_name: "Zero (Cyber Hacker)",
            group: "anime-male",
            tags: &["anime", "scifi"],
            description: "Asymmetric neon-cyan undercut, magenta visor, and popped tech jacket",
            palette: PaletteKind::Neon,
            body: BodyType::Male,
            hair: HairStyle::UndercutCyber,
            accessory: AccessoryStyle::CyberVisor,
            outfit: OutfitStyle::CyberSuit,
            eye_size: 0.20,
            jaw_taper: 0.72,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.08, 0.90, 0.96]),
                accessory: Some([0.98, 0.16, 0.74]),
                accent: Some([0.98, 0.86, 0.16]),
                outfit: Some([0.14, 0.16, 0.26]),
                outfit_trim: Some([0.98, 0.20, 0.74]),
                rim: Some([0.0, 1.0, 0.92]),
                accessory_emissive: 0.42,
                accent_emissive: 0.30,
                ..Default::default()
            },
        },
        // 16. Space Ranger
        AnimeCharacter {
            id: "space_ranger",
            display_name: "Orion (Space Ranger)",
            group: "anime-male",
            tags: &["anime", "scifi"],
            description: "Retro-anime star commander with helmet ring, antennae, and space armor",
            palette: PaletteKind::Ocean,
            body: BodyType::Male,
            hair: HairStyle::AstroHelmet,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::ValkyrieArmor,
            eye_size: 0.21,
            jaw_taper: 0.66,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.24, 0.34, 0.64]),
                pupil: Some([0.18, 0.74, 0.98]),
                accessory: Some([0.92, 0.95, 0.99]),
                accent: Some([0.14, 0.94, 0.98]),
                outfit: Some([0.16, 0.32, 0.68]),
                outfit_trim: Some([0.92, 0.95, 0.99]),
                rim: Some([0.32, 0.88, 1.0]),
                accent_emissive: 0.40,
                ..Default::default()
            },
        },
        // 17. Straw-Hat Pirate
        AnimeCharacter {
            id: "pirate",
            display_name: "Luffi (Pirate Captain)",
            group: "anime-male",
            tags: &["anime", "warriors"],
            description: "Golden straw hat, cheek scar, and open crimson sea-captain vest",
            palette: PaletteKind::Sunset,
            body: BodyType::Male,
            hair: HairStyle::StrawHat,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::MartialGi,
            eye_size: 0.22,
            jaw_taper: 0.72,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: true,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.12, 0.13, 0.18]),
                pupil: Some([0.12, 0.12, 0.16]),
                accessory: Some([0.96, 0.78, 0.26]),
                accent: Some([0.92, 0.18, 0.20]),
                outfit: Some([0.88, 0.16, 0.20]),
                outfit_trim: Some([0.98, 0.80, 0.24]),
                blush: Some([0.76, 0.28, 0.28]),
                rim: Some([1.0, 0.78, 0.30]),
                ..Default::default()
            },
        },
        // 18. Silver Sensei
        AnimeCharacter {
            id: "sensei",
            display_name: "Gojo (Silver Sensei)",
            group: "anime-male",
            tags: &["anime", "mages", "school"],
            description: "Gravity-defying silver hair, round glasses, and high-collar uniform",
            palette: PaletteKind::Ghost,
            body: BodyType::Male,
            hair: HairStyle::ShaggyWild,
            accessory: AccessoryStyle::Glasses,
            outfit: OutfitStyle::Gakuran,
            eye_size: 0.20,
            jaw_taper: 0.72,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.86, 0.90, 0.98]),
                pupil: Some([0.22, 0.74, 1.0]),
                accessory: Some([0.20, 0.22, 0.30]),
                outfit: Some([0.12, 0.15, 0.24]),
                outfit_trim: Some([0.36, 0.42, 0.56]),
                rim: Some([0.52, 0.84, 1.0]),
                pupil_emissive: 0.30,
                ..Default::default()
            },
        },
        // 19. School Banchou
        AnimeCharacter {
            id: "banchou",
            display_name: "Ryuji (Banchou)",
            group: "anime-male",
            tags: &["anime", "school"],
            description: "Tough anime school rebel with spiky hair, scar, and gold-button gakuran",
            palette: PaletteKind::Studio,
            body: BodyType::Male,
            hair: HairStyle::SpikyShonen,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::Gakuran,
            eye_size: 0.19,
            jaw_taper: 0.58,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: true,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.22, 0.16, 0.16]),
                pupil: Some([0.42, 0.22, 0.14]),
                accessory: Some([0.98, 0.80, 0.24]),
                outfit: Some([0.12, 0.13, 0.18]),
                outfit_trim: Some([0.92, 0.20, 0.22]),
                blush: Some([0.76, 0.26, 0.26]),
                rim: Some([0.98, 0.74, 0.32]),
                ..Default::default()
            },
        },
        // 20. Transfer Student Boy
        AnimeCharacter {
            id: "transfer_boy",
            display_name: "Haru (Student)",
            group: "anime-male",
            tags: &["anime", "school"],
            description: "Friendly tousled chestnut hair in crisp anime academy blazer and tie",
            palette: PaletteKind::Studio,
            body: BodyType::Male,
            hair: HairStyle::TousledNeat,
            accessory: AccessoryStyle::None,
            outfit: OutfitStyle::SchoolBlazer,
            eye_size: 0.21,
            jaw_taper: 0.72,
            blush: true,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.46, 0.28, 0.20]),
                pupil: Some([0.24, 0.56, 0.90]),
                accent: Some([0.18, 0.42, 0.82]),
                outfit: Some([0.20, 0.26, 0.42]),
                outfit_trim: Some([0.97, 0.98, 1.0]),
                blush: Some(ROSY_BLUSH),
                rim: Some([0.52, 0.78, 1.0]),
                ..Default::default()
            },
        },
        // 21. Phantom Butler
        AnimeCharacter {
            id: "butler",
            display_name: "Sebastian (Butler)",
            group: "anime-male",
            tags: &["anime", "glam"],
            description: "Refined jet-black parted bangs in tailored tuxedo and crimson tie",
            palette: PaletteKind::Ghost,
            body: BodyType::Male,
            hair: HairStyle::SlickBack,
            accessory: AccessoryStyle::Glasses,
            outfit: OutfitStyle::ButlerTux,
            eye_size: 0.20,
            jaw_taper: 0.78,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(PALE_SKIN),
                hair: Some([0.10, 0.11, 0.16]),
                pupil: Some([0.82, 0.16, 0.22]),
                accessory: Some([0.78, 0.82, 0.90]),
                accent: Some([0.84, 0.16, 0.22]),
                outfit: Some([0.12, 0.12, 0.16]),
                outfit_trim: Some([0.96, 0.97, 1.0]),
                rim: Some([0.62, 0.72, 0.92]),
                ..Default::default()
            },
        },
        // 22. Thunder Monk
        AnimeCharacter {
            id: "martial_monk",
            display_name: "Ryu (Thunder Monk)",
            group: "anime-male",
            tags: &["anime", "warriors"],
            description: "Martial artist with headband and crisp white-and-navy fighting gi",
            palette: PaletteKind::Studio,
            body: BodyType::Male,
            hair: HairStyle::SpikyShonen,
            accessory: AccessoryStyle::Headband,
            outfit: OutfitStyle::MartialGi,
            eye_size: 0.20,
            jaw_taper: 0.56,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(TAN_SKIN),
                hair: Some([0.14, 0.14, 0.18]),
                pupil: Some([0.24, 0.18, 0.14]),
                accessory: Some([0.94, 0.18, 0.20]),
                outfit: Some([0.94, 0.94, 0.96]),
                outfit_trim: Some([0.16, 0.20, 0.34]),
                rim: Some([0.98, 0.76, 0.42]),
                ..Default::default()
            },
        },
        // 23. Kitsune Spirit Boy
        AnimeCharacter {
            id: "kitsune_boy",
            display_name: "Inari (Fox Spirit)",
            group: "anime-male",
            tags: &["anime", "fantasy"],
            description: "Snow-white hair, tall crimson-tipped fox ears, and shrine haori",
            palette: PaletteKind::Ghost,
            body: BodyType::Male,
            hair: HairStyle::TousledNeat,
            accessory: AccessoryStyle::FoxEars,
            outfit: OutfitStyle::ShrineKimono,
            eye_size: 0.21,
            jaw_taper: 0.78,
            blush: false,
            fangs: true,
            cat_slit: true,
            scar: false,
            colors: CharacterColors {
                skin: Some(PALE_SKIN),
                hair: Some([0.95, 0.96, 1.0]),
                pupil: Some([0.98, 0.58, 0.14]),
                accessory: Some([0.98, 0.80, 0.24]),
                accent: Some([0.92, 0.20, 0.24]),
                outfit: Some([0.94, 0.95, 0.98]),
                outfit_trim: Some([0.90, 0.18, 0.24]),
                rim: Some([1.0, 0.54, 0.38]),
                pupil_emissive: 0.28,
                ..Default::default()
            },
        },
        // 24. Visual-Kei Rockstar
        AnimeCharacter {
            id: "rockstar",
            display_name: "Kaito (Rockstar)",
            group: "anime-male",
            tags: &["anime", "glam"],
            description: "Asymmetric violet stage hair, mic headset, and sleek cyber jacket",
            palette: PaletteKind::Neon,
            body: BodyType::Male,
            hair: HairStyle::UndercutCyber,
            accessory: AccessoryStyle::IdolHeadset,
            outfit: OutfitStyle::CyberSuit,
            eye_size: 0.21,
            jaw_taper: 0.78,
            blush: false,
            fangs: false,
            cat_slit: false,
            scar: false,
            colors: CharacterColors {
                skin: Some(FAIR_SKIN),
                hair: Some([0.62, 0.24, 0.98]),
                pupil: Some([0.16, 0.94, 0.96]),
                accessory: Some([0.96, 0.84, 0.24]),
                accent: Some([0.98, 0.20, 0.72]),
                outfit: Some([0.14, 0.12, 0.20]),
                outfit_trim: Some([0.78, 0.28, 1.0]),
                rim: Some([0.84, 0.32, 1.0]),
                accent_emissive: 0.32,
                ..Default::default()
            },
        },
        // 25. Wolf Beast Hunter
        AnimeCharacter {
            id: "beast_hunter",
            display_name: "Fenrir (Wolf Hunter)",
            group: "anime-male",
            tags: &["anime", "warriors", "fantasy"],
            description: "Ash-grey wild hair, wolf ears, and rugged fur-trimmed hunter hoodie",
            palette: PaletteKind::Ghost,
            body: BodyType::Male,
            hair: HairStyle::ShaggyWild,
            accessory: AccessoryStyle::WolfEars,
            outfit: OutfitStyle::HoodieCasual,
            eye_size: 0.21,
            jaw_taper: 0.66,
            blush: false,
            fangs: true,
            cat_slit: true,
            scar: true,
            colors: CharacterColors {
                skin: Some(WARM_SKIN),
                hair: Some([0.62, 0.66, 0.74]),
                pupil: Some([0.98, 0.74, 0.16]),
                outfit: Some([0.24, 0.26, 0.32]),
                outfit_trim: Some([0.84, 0.86, 0.92]),
                blush: Some([0.76, 0.28, 0.28]),
                rim: Some([0.62, 0.78, 1.0]),
                pupil_emissive: 0.25,
                ..Default::default()
            },
        },
    ]
}
