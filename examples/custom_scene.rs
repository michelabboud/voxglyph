//! Custom 3D SDF scene example showing how downstream apps can render any custom
//! geometry with VoxGlyph's parallel Rayon raymarcher and studio lighting.
//!
//! Run with:
//!   cargo run --example custom_scene --no-default-features

use glam::Vec3;
use voxglyph::prelude::*;
use voxglyph::sdf::{hit_smin, sd_sphere, sd_torus_z};

struct FloatingOrbScene {
    phase: f32,
}

impl Scene for FloatingOrbScene {
    fn eval(&self, p: Vec3) -> SdfHit {
        let core = SdfHit::new(sd_sphere(p, Vec3::ZERO, 0.72), MaterialId::Skin);
        let ring_dist = sd_torus_z(p, Vec3::new(0.0, self.phase.sin() * 0.08, 0.0), 1.05, 0.14);
        hit_smin(core, ring_dist, MaterialId::Accent, 0.16)
    }
}

fn main() {
    let scene = FloatingOrbScene { phase: 0.7 };
    let fb = render_scene(
        &scene,
        64,
        24,
        RenderMode::HalfBlock,
        &Camera::default(),
        PaletteKind::Neon,
        &RaymarchConfig::default(),
    );
    println!("{}", encode_frame(&fb, RenderMode::HalfBlock, true));
}
