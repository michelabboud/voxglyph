//! Material IDs, SDF hit records, and truecolor studio palettes.

#[cfg(feature = "cli")]
use clap::ValueEnum;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Semantic surface material returned by SDF evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaterialId {
    Skin,
    Eye,
    Pupil,
    Mouth,
    Teeth,
    Visor,
    Accent,
}

/// Signed distance paired with the winning material ID.
#[derive(Debug, Clone, Copy)]
pub struct SdfHit {
    pub dist: f32,
    pub mat: MaterialId,
}

impl SdfHit {
    #[inline(always)]
    pub const fn new(dist: f32, mat: MaterialId) -> Self {
        Self { dist, mat }
    }
}

/// Surface shading properties for a material.
#[derive(Debug, Clone, Copy)]
pub struct MaterialProps {
    pub base: Vec3,     // Linear-ish RGB in 0..1
    pub spec: f32,      // Specular strength
    pub shininess: f32, // Blinn-Phong exponent
    pub emissive: f32,  // Self-illumination boost (glowing eyes/visors)
}

/// Built-in terminal color palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "cli", derive(ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum PaletteKind {
    #[default]
    Studio,
    Robot,
    Sunset,
    Ghost,
    Neon,
    Alien,
    Ocean,
    Mono,
}

impl PaletteKind {
    pub const ALL: &'static [PaletteKind] = &[
        PaletteKind::Studio,
        PaletteKind::Robot,
        PaletteKind::Sunset,
        PaletteKind::Ghost,
        PaletteKind::Neon,
        PaletteKind::Alien,
        PaletteKind::Ocean,
        PaletteKind::Mono,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Studio => "studio",
            Self::Robot => "robot",
            Self::Sunset => "sunset",
            Self::Ghost => "ghost",
            Self::Neon => "neon",
            Self::Alien => "alien",
            Self::Ocean => "ocean",
            Self::Mono => "mono",
        }
    }

    pub fn background(self) -> Vec3 {
        match self {
            Self::Neon => Vec3::new(0.04, 0.02, 0.08),
            Self::Ocean => Vec3::new(0.02, 0.05, 0.09),
            Self::Alien => Vec3::new(0.02, 0.06, 0.04),
            _ => Vec3::new(0.035, 0.045, 0.065),
        }
    }

    pub fn rim_color(self) -> Vec3 {
        match self {
            Self::Studio => Vec3::new(0.35, 0.65, 1.0),
            Self::Robot => Vec3::new(0.10, 0.90, 1.0),
            Self::Sunset => Vec3::new(1.0, 0.55, 0.25),
            Self::Ghost => Vec3::new(0.55, 0.75, 1.0),
            Self::Neon => Vec3::new(0.0, 1.0, 0.90),
            Self::Alien => Vec3::new(0.30, 1.0, 0.55),
            Self::Ocean => Vec3::new(0.20, 0.85, 1.0),
            Self::Mono => Vec3::new(0.75, 0.80, 0.85),
        }
    }

    #[inline]
    pub fn material(self, mat: MaterialId) -> MaterialProps {
        match (self, mat) {
            // === Studio (warm organic skin) ===
            (Self::Studio, MaterialId::Skin) => MaterialProps {
                base: Vec3::new(0.86, 0.72, 0.62),
                spec: 0.28,
                shininess: 22.0,
                emissive: 0.0,
            },
            (Self::Studio, MaterialId::Accent) => MaterialProps {
                base: Vec3::new(0.78, 0.58, 0.45),
                spec: 0.30,
                shininess: 20.0,
                emissive: 0.0,
            },
            (Self::Studio, MaterialId::Mouth) => MaterialProps {
                base: Vec3::new(0.55, 0.18, 0.20),
                spec: 0.15,
                shininess: 10.0,
                emissive: 0.0,
            },
            // === Robot (brushed titanium + cyan optics) ===
            (Self::Robot, MaterialId::Skin) => MaterialProps {
                base: Vec3::new(0.54, 0.64, 0.74),
                spec: 0.75,
                shininess: 48.0,
                emissive: 0.0,
            },
            (Self::Robot, MaterialId::Accent) => MaterialProps {
                base: Vec3::new(0.20, 0.88, 1.0),
                spec: 0.80,
                shininess: 40.0,
                emissive: 0.35,
            },
            (Self::Robot, MaterialId::Eye) => MaterialProps {
                base: Vec3::new(0.10, 0.92, 1.0),
                spec: 0.90,
                shininess: 64.0,
                emissive: 0.55,
            },
            (Self::Robot, MaterialId::Pupil) => MaterialProps {
                base: Vec3::new(0.02, 0.22, 0.38),
                spec: 0.50,
                shininess: 32.0,
                emissive: 0.05,
            },
            (Self::Robot, MaterialId::Mouth) => MaterialProps {
                base: Vec3::new(0.10, 0.28, 0.38),
                spec: 0.30,
                shininess: 20.0,
                emissive: 0.15,
            },
            // === Sunset (warm feline/amber) ===
            (Self::Sunset, MaterialId::Skin) => MaterialProps {
                base: Vec3::new(0.98, 0.60, 0.34),
                spec: 0.28,
                shininess: 18.0,
                emissive: 0.0,
            },
            (Self::Sunset, MaterialId::Accent) => MaterialProps {
                base: Vec3::new(0.95, 0.42, 0.30),
                spec: 0.25,
                shininess: 16.0,
                emissive: 0.0,
            },
            (Self::Sunset, MaterialId::Mouth) => MaterialProps {
                base: Vec3::new(0.75, 0.22, 0.28),
                spec: 0.15,
                shininess: 12.0,
                emissive: 0.0,
            },
            // === Ghost (bone/spectral skull) ===
            (Self::Ghost, MaterialId::Skin) => MaterialProps {
                base: Vec3::new(0.84, 0.86, 0.94),
                spec: 0.35,
                shininess: 28.0,
                emissive: 0.04,
            },
            (Self::Ghost, MaterialId::Accent) => MaterialProps {
                base: Vec3::new(0.68, 0.72, 0.86),
                spec: 0.30,
                shininess: 24.0,
                emissive: 0.05,
            },
            (Self::Ghost, MaterialId::Mouth) => MaterialProps {
                base: Vec3::new(0.22, 0.24, 0.34),
                spec: 0.10,
                shininess: 8.0,
                emissive: 0.0,
            },
            // === Neon (cyberpunk magenta/cyan) ===
            (Self::Neon, MaterialId::Skin) => MaterialProps {
                base: Vec3::new(0.94, 0.20, 0.76),
                spec: 0.60,
                shininess: 36.0,
                emissive: 0.08,
            },
            (Self::Neon, MaterialId::Accent) => MaterialProps {
                base: Vec3::new(0.05, 0.95, 0.95),
                spec: 0.80,
                shininess: 48.0,
                emissive: 0.30,
            },
            (Self::Neon, MaterialId::Eye) => MaterialProps {
                base: Vec3::new(0.10, 1.0, 0.95),
                spec: 0.80,
                shininess: 48.0,
                emissive: 0.45,
            },
            (Self::Neon, MaterialId::Pupil) => MaterialProps {
                base: Vec3::new(1.0, 0.92, 0.10),
                spec: 0.50,
                shininess: 32.0,
                emissive: 0.35,
            },
            (Self::Neon, MaterialId::Mouth) => MaterialProps {
                base: Vec3::new(0.45, 0.05, 0.35),
                spec: 0.20,
                shininess: 16.0,
                emissive: 0.05,
            },
            // === Alien (emerald bio-skin + amber eyes) ===
            (Self::Alien, MaterialId::Skin) => MaterialProps {
                base: Vec3::new(0.38, 0.78, 0.44),
                spec: 0.45,
                shininess: 32.0,
                emissive: 0.04,
            },
            (Self::Alien, MaterialId::Accent) => MaterialProps {
                base: Vec3::new(0.24, 0.62, 0.34),
                spec: 0.40,
                shininess: 24.0,
                emissive: 0.04,
            },
            (Self::Alien, MaterialId::Eye) => MaterialProps {
                base: Vec3::new(0.08, 0.09, 0.12),
                spec: 0.95,
                shininess: 96.0,
                emissive: 0.02,
            },
            (Self::Alien, MaterialId::Pupil) => MaterialProps {
                base: Vec3::new(1.0, 0.48, 0.08),
                spec: 0.80,
                shininess: 64.0,
                emissive: 0.45,
            },
            (Self::Alien, MaterialId::Mouth) => MaterialProps {
                base: Vec3::new(0.16, 0.36, 0.20),
                spec: 0.15,
                shininess: 12.0,
                emissive: 0.0,
            },
            // === Ocean (aquatic teal/coral) ===
            (Self::Ocean, MaterialId::Skin) => MaterialProps {
                base: Vec3::new(0.24, 0.66, 0.86),
                spec: 0.55,
                shininess: 36.0,
                emissive: 0.02,
            },
            (Self::Ocean, MaterialId::Accent) => MaterialProps {
                base: Vec3::new(0.35, 0.90, 0.84),
                spec: 0.50,
                shininess: 32.0,
                emissive: 0.08,
            },
            (Self::Ocean, MaterialId::Mouth) => MaterialProps {
                base: Vec3::new(0.92, 0.42, 0.48),
                spec: 0.35,
                shininess: 24.0,
                emissive: 0.0,
            },
            // === Mono (classic phosphor terminal green) ===
            (Self::Mono, MaterialId::Skin) => MaterialProps {
                base: Vec3::new(0.22, 0.92, 0.46),
                spec: 0.35,
                shininess: 24.0,
                emissive: 0.05,
            },
            (Self::Mono, MaterialId::Accent) => MaterialProps {
                base: Vec3::new(0.16, 0.78, 0.38),
                spec: 0.30,
                shininess: 20.0,
                emissive: 0.05,
            },
            (Self::Mono, MaterialId::Eye) => MaterialProps {
                base: Vec3::new(0.70, 1.0, 0.80),
                spec: 0.60,
                shininess: 48.0,
                emissive: 0.20,
            },
            (Self::Mono, MaterialId::Pupil) => MaterialProps {
                base: Vec3::new(0.04, 0.16, 0.08),
                spec: 0.30,
                shininess: 24.0,
                emissive: 0.0,
            },
            (Self::Mono, MaterialId::Mouth) => MaterialProps {
                base: Vec3::new(0.10, 0.34, 0.18),
                spec: 0.15,
                shininess: 12.0,
                emissive: 0.0,
            },
            // === Shared defaults (Eye, Pupil, Teeth, Visor) ===
            (_, MaterialId::Eye) => MaterialProps {
                base: Vec3::new(0.96, 0.97, 0.99),
                spec: 0.75,
                shininess: 64.0,
                emissive: 0.08,
            },
            (_, MaterialId::Pupil) => MaterialProps {
                base: Vec3::new(0.08, 0.09, 0.12),
                spec: 0.85,
                shininess: 96.0,
                emissive: 0.0,
            },
            (_, MaterialId::Teeth) => MaterialProps {
                base: Vec3::new(0.95, 0.94, 0.88),
                spec: 0.50,
                shininess: 40.0,
                emissive: 0.05,
            },
            (_, MaterialId::Visor) => MaterialProps {
                base: Vec3::new(0.08, 0.14, 0.22),
                spec: 0.90,
                shininess: 80.0,
                emissive: 0.05,
            },
        }
    }
}
