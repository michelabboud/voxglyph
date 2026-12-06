//! Example: registering a custom Rust `CharacterPlugin` AND loading a drop-in JSON plugin.
//!
//! Run with:
//!   cargo run --example plugin_character --no-default-features

use std::path::Path;
use std::sync::Arc;

use glam::Vec3;
use voxglyph::prelude::*;
use voxglyph::sdf::{hit_smin, hit_ssub, sd_ellipsoid, sd_sphere, sd_torus_z};

struct CrystalGolemPlugin {
    colors: CharacterColors,
}

impl CharacterPlugin for CrystalGolemPlugin {
    fn id(&self) -> &str {
        "crystal_golem"
    }

    fn display_name(&self) -> &str {
        "Crystal Golem"
    }

    fn group(&self) -> &str {
        "my-plugins"
    }

    fn description(&self) -> &str {
        "Custom Rust plugin character with orbiting crystal halo"
    }

    fn colors(&self) -> Option<&CharacterColors> {
        Some(&self.colors)
    }

    fn eval(&self, p: Vec3, pose: &CharacterPose) -> SdfHit {
        let mut hit = SdfHit::new(
            sd_ellipsoid(p, Vec3::ZERO, Vec3::new(1.0, 1.08, 0.92)),
            MaterialId::Skin,
        );
        let qx = Vec3::new(p.x.abs(), p.y, p.z);
        let eyes = sd_sphere(
            qx,
            Vec3::new(0.36, 0.18, 0.84),
            0.16 * (1.0 - pose.blink_r * 0.8),
        );
        hit = hit_smin(hit, eyes, MaterialId::Accent, 0.03);
        let mouth = sd_ellipsoid(
            p,
            Vec3::new(0.0, -0.42, 0.85),
            Vec3::new(
                0.28 * pose.mouth_width_factor,
                0.06 + pose.mouth_open * 0.22,
                0.20,
            ),
        );
        hit = hit_ssub(hit, mouth, MaterialId::Mouth, 0.05);
        let crown = sd_torus_z(Vec3::new(p.x, p.z, p.y - 1.24), Vec3::ZERO, 0.62, 0.09);
        hit_smin(hit, crown, MaterialId::Accessory, 0.03)
    }
}

fn main() -> anyhow::Result<()> {
    let mut engine = VoxGlyphEngine::builder()
        .mode(RenderMode::HalfBlock)
        .idle(false)
        .build();

    // 1. Register a compiled Rust CharacterPlugin:
    engine.register_plugin(Arc::new(CrystalGolemPlugin {
        colors: CharacterColors {
            skin: Some([0.32, 0.42, 0.68]),
            accent: Some([0.20, 0.98, 1.0]),
            accessory: Some([0.96, 0.48, 1.0]),
            accent_emissive: 0.6,
            accessory_emissive: 0.4,
            ..Default::default()
        },
    }));

    // 2. Load a zero-code JSON plugin file:
    let loaded = engine.load_plugin_file(Path::new("examples/plugins/cyber_fox.json"))?;
    eprintln!("Loaded JSON plugin(s): {loaded:?}");

    // 3. Create a custom group mixing built-in anime + custom plugins:
    engine.create_group(
        "favorites",
        &["kitsune_bride", "shonen", "crystal_golem", "cyber_fox"],
    );
    eprintln!("Available groups: {:?}", engine.registry().groups());

    engine.set_character_id("cyber_fox");
    engine.set_mouth(0.45, 1.0, 0.1);
    engine.step(0.016);
    println!("{}", engine.render_ansi(60, 22));
    Ok(())
}
