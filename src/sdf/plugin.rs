//! Extensible character plugin trait, character groups, registry, and JSON plugin loader.
//!
//! External Rust projects can add new 3D characters in two ways:
//! 1. **Rust Trait Plugin**: implement [`CharacterPlugin`] and register via
//!    [`CharacterRegistry::register`] (or [`crate::VoxGlyphEngine::register_plugin`]).
//! 2. **Zero-Code JSON Plugin**: drop a `.json` file matching [`CharacterSpec`] into a folder
//!    and load it with [`CharacterRegistry::load_json_file`] or `--plugin` / `--plugin-dir`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use glam::{Mat3, Vec3};
use serde::{Deserialize, Serialize};

use super::anime::builtin_anime_characters;
use super::characters::{AvatarRig, BakedHead, CharacterKind};
use super::heads::builtin_human_heads;
use super::material::{CharacterColors, MaterialId, PaletteKind, SdfHit};
use super::realistic::builtin_realistic_characters;
use super::{
    ellipsoid_surface_z, hit_smin, hit_ssub, sd_capsule, sd_ellipsoid, sd_round_cone,
    sd_rounded_box, sd_sphere, sd_torus_z,
};

/// Stack-only per-frame facial expression and animation pose passed to every [`CharacterPlugin`].
#[derive(Debug, Clone, Copy)]
pub struct CharacterPose {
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
    /// Full inverse head rotation matrix (used by half-body plugins that split head vs torso rotation).
    pub head_rot_inv: Mat3,
    /// Gentle inverse torso follow rotation matrix (25% of head yaw/pitch/roll).
    pub torso_rot_inv: Mat3,
}

impl CharacterPose {
    pub fn from_rig(rig: &AvatarRig) -> Self {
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
        let tilt = rig
            .manual_tilt
            .unwrap_or(rig.expr_current.tilt + rig.idle_sway);
        let head_rot_inv = rig.rotation_matrix().transpose();
        let t_sub = tilt * 0.25;
        let torso_rot = Mat3::from_rotation_z(t_sub.z)
            * Mat3::from_rotation_y(t_sub.y)
            * Mat3::from_rotation_x(t_sub.x);
        Self {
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
            head_rot_inv,
            torso_rot_inv: torso_rot.transpose(),
        }
    }
}

/// Trait implemented by every built-in, anime, Rust-plugin, or JSON-plugin 3D character.
pub trait CharacterPlugin: Send + Sync {
    /// Unique lowercase identifier (e.g. `"robot"`, `"kitsune_bride"`, `"my_hero"`).
    fn id(&self) -> &str;

    /// Human-readable display name shown in UIs and CLI listings.
    fn display_name(&self) -> &str;

    /// Primary group this character belongs to (e.g. `"classic"`, `"anime-female"`, `"anime-male"`, `"custom"`).
    fn group(&self) -> &str;

    /// Additional group tags (e.g. `["anime", "warriors", "mages", "school", "glam"]`).
    fn tags(&self) -> &[&str] {
        &[]
    }

    /// Short description of the character.
    fn description(&self) -> &str {
        ""
    }

    /// Signature fallback color palette.
    fn default_palette(&self) -> PaletteKind {
        PaletteKind::Studio
    }

    /// Overall uniform scale multiplier (default `1.0`).
    fn scale(&self) -> f32 {
        1.0
    }

    /// Optional per-character RGB material overrides (hair, iris, blush, outfit, accessories, rim light).
    fn colors(&self) -> Option<&CharacterColors> {
        None
    }

    /// Return `true` if `eval` applies `pose.head_rot_inv` and `pose.torso_rot_inv` itself
    /// (used by half-body characters so the head pivots independently over the shoulders).
    fn handles_own_rotation(&self) -> bool {
        false
    }

    /// Evaluate the 3D Signed Distance Field at local point `local_p` (+Z faces camera, +Y is up).
    fn eval(&self, local_p: Vec3, pose: &CharacterPose) -> SdfHit;
}

/// Serializable character metadata returned by CLI listings and `/api/characters`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterMetadata {
    pub id: String,
    pub display_name: String,
    pub group: String,
    pub tags: Vec<String>,
    pub description: String,
    pub default_palette: String,
}

/// Adapter wrapping each of the 10 classic [`CharacterKind`] archetypes as a [`CharacterPlugin`].
struct ClassicCharacterAdapter(CharacterKind);

impl CharacterPlugin for ClassicCharacterAdapter {
    fn id(&self) -> &str {
        self.0.name()
    }

    fn display_name(&self) -> &str {
        match self.0 {
            CharacterKind::Human => "Human",
            CharacterKind::Robot => "Robot",
            CharacterKind::Cat => "Cat",
            CharacterKind::Dog => "Dog",
            CharacterKind::Alien => "Alien",
            CharacterKind::Skull => "Skull",
            CharacterKind::Monster => "Monster",
            CharacterKind::Cyclops => "Cyclops",
            CharacterKind::Fish => "Fish",
            CharacterKind::Baby => "Baby",
        }
    }

    fn group(&self) -> &str {
        "classic"
    }

    fn description(&self) -> &str {
        match self.0 {
            CharacterKind::Human => "Sculpted studio human portrait",
            CharacterKind::Robot => "Brushed-titanium chassis with glowing cyan optics",
            CharacterKind::Cat => "Feline head with twitching ears and whiskers",
            CharacterKind::Dog => "Friendly pup with bouncy floppy ears and muzzle",
            CharacterKind::Alien => "Teardrop-cranium extraterrestrial with almond eyes",
            CharacterKind::Skull => "Hollow-socket anatomical skull with teeth",
            CharacterKind::Monster => "Horned neon creature with expressive fangs",
            CharacterKind::Cyclops => "Giant single-eyed mythic cyclops",
            CharacterKind::Fish => "Ocean fish with swimming fins and round lips",
            CharacterKind::Baby => "Round-cheeked baby with big eyes and hair curl",
        }
    }

    fn default_palette(&self) -> PaletteKind {
        self.0.default_palette()
    }

    fn scale(&self) -> f32 {
        match self.0 {
            CharacterKind::Alien => 0.78,
            CharacterKind::Monster => 0.92,
            _ => 1.0,
        }
    }

    fn eval(&self, local_p: Vec3, pose: &CharacterPose) -> SdfHit {
        let baked = BakedHead {
            kind: self.0,
            rot_inv: glam::Mat3::IDENTITY,
            offset: Vec3::ZERO,
            scale: 1.0,
            time: pose.time,
            blink_l: pose.blink_l,
            blink_r: pose.blink_r,
            look_x: pose.look_x,
            look_y: pose.look_y,
            eyebrow_raise: pose.eyebrow_raise,
            eyebrow_asym: pose.eyebrow_asym,
            smile: pose.smile,
            mouth_open: pose.mouth_open,
            mouth_width_factor: pose.mouth_width_factor,
            pucker: pose.pucker,
        };
        baked.eval_local(local_p)
    }
}

// ============================================================================
// Data-Driven JSON Character Plugins (add characters without recompiling!)
// ============================================================================

/// Boolean operation for a declarative SDF primitive in a JSON plugin.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SdfBoolOp {
    #[default]
    Union,
    Subtract,
}

/// Declarative 3D SDF shape primitive for JSON character plugins.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum SdfShapeSpec {
    Sphere {
        center: [f32; 3],
        radius: f32,
    },
    Ellipsoid {
        center: [f32; 3],
        radii: [f32; 3],
    },
    RoundedBox {
        center: [f32; 3],
        half_extents: [f32; 3],
        radius: f32,
    },
    Capsule {
        a: [f32; 3],
        b: [f32; 3],
        radius: f32,
    },
    RoundCone {
        a: [f32; 3],
        b: [f32; 3],
        r1: f32,
        r2: f32,
    },
    Torus {
        center: [f32; 3],
        major_r: f32,
        minor_r: f32,
    },
}

/// Single sculpted part inside a declarative JSON character plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdfPartSpec {
    #[serde(flatten)]
    pub shape: SdfShapeSpec,
    #[serde(default)]
    pub op: SdfBoolOp,
    pub material: MaterialId,
    #[serde(default = "default_smooth_k")]
    pub smooth: f32,
    /// Mirror symmetrically across X (`p.x = p.x.abs()`).
    #[serde(default)]
    pub mirror_x: bool,
}

fn default_smooth_k() -> f32 {
    0.06
}
fn default_scale() -> f32 {
    0.94
}
fn default_radii() -> [f32; 3] {
    [0.95, 1.02, 0.92]
}
fn default_eye_x() -> f32 {
    0.34
}
fn default_eye_y() -> f32 {
    0.14
}
fn default_eye_r() -> f32 {
    0.22
}
fn default_mouth_y() -> f32 {
    -0.44
}
fn default_group() -> String {
    "custom".to_string()
}

/// Zero-code JSON specification for defining custom 3D SDF characters as drop-in plugins.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterSpec {
    pub id: String,
    pub display_name: String,
    #[serde(default = "default_group")]
    pub group: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub default_palette: PaletteKind,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default = "default_radii")]
    pub head_radii: [f32; 3],
    #[serde(default = "default_eye_x")]
    pub eye_x: f32,
    #[serde(default = "default_eye_y")]
    pub eye_y: f32,
    #[serde(default = "default_eye_r")]
    pub eye_radius: f32,
    #[serde(default = "default_mouth_y")]
    pub mouth_y: f32,
    #[serde(default)]
    pub blush: bool,
    #[serde(default)]
    pub colors: Option<CharacterColors>,
    #[serde(default)]
    pub parts: Vec<SdfPartSpec>,
}

/// Runtime [`CharacterPlugin`] instantiated from a JSON [`CharacterSpec`].
#[derive(Debug, Clone)]
pub struct JsonCharacterPlugin {
    spec: CharacterSpec,
}

impl JsonCharacterPlugin {
    pub fn new(mut spec: CharacterSpec) -> Result<Self> {
        spec.id = spec.id.trim().to_ascii_lowercase();
        if spec.id.is_empty() {
            bail!("JSON character plugin `id` cannot be empty");
        }
        if spec.group.trim().is_empty() {
            spec.group = "custom".to_string();
        } else {
            spec.group = spec.group.trim().to_ascii_lowercase();
        }
        Ok(Self { spec })
    }
}

impl CharacterPlugin for JsonCharacterPlugin {
    fn id(&self) -> &str {
        &self.spec.id
    }

    fn display_name(&self) -> &str {
        &self.spec.display_name
    }

    fn group(&self) -> &str {
        &self.spec.group
    }

    fn description(&self) -> &str {
        &self.spec.description
    }

    fn default_palette(&self) -> PaletteKind {
        self.spec.default_palette
    }

    fn scale(&self) -> f32 {
        self.spec.scale
    }

    fn colors(&self) -> Option<&CharacterColors> {
        self.spec.colors.as_ref()
    }

    fn eval(&self, p: Vec3, pose: &CharacterPose) -> SdfHit {
        let radii = Vec3::from_array(self.spec.head_radii);
        let mut hit = SdfHit::new(sd_ellipsoid(p, Vec3::ZERO, radii), MaterialId::Skin);

        // Eyes with blink + look saccades
        let ex_abs = self.spec.eye_x;
        let ey = self.spec.eye_y;
        let er = self.spec.eye_radius;
        let ez = ellipsoid_surface_z(ex_abs, ey, radii) * 0.94;
        for (sign, blink) in [(-1.0_f32, pose.blink_l), (1.0_f32, pose.blink_r)] {
            let ex = sign * ex_abs;
            let sock = sd_ellipsoid(
                p,
                Vec3::new(ex, ey, ez + 0.03),
                Vec3::new(er * 1.15, er * 1.1, 0.16),
            );
            hit = hit_ssub(hit, sock, MaterialId::Skin, 0.05);
            let open = 1.0 - blink * 0.88;
            if open > 0.10 {
                let eye = sd_ellipsoid(
                    p,
                    Vec3::new(ex, ey, ez + 0.02),
                    Vec3::new(er, er * open, er * 0.72),
                );
                hit = hit_smin(hit, eye, MaterialId::Eye, 0.015);
                let pup = sd_sphere(
                    p,
                    Vec3::new(ex + pose.look_x, ey + pose.look_y * open, ez + er * 0.62),
                    er * 0.52,
                );
                hit = hit_smin(hit, pup, MaterialId::Pupil, 0.012);
            }
        }

        if self.spec.blush {
            let qx = Vec3::new(p.x.abs(), p.y, p.z);
            let blush = sd_ellipsoid(
                qx,
                Vec3::new(ex_abs + 0.14, ey - er - 0.08, ez - 0.02),
                Vec3::new(0.14, 0.065, 0.07),
            );
            hit = hit_smin(hit, blush, MaterialId::Blush, 0.03);
        }

        // Lip-sync animated mouth
        let mw = (0.22 * pose.mouth_width_factor).max(0.08);
        let mh = 0.04 + pose.mouth_open * 0.21;
        let mz = ellipsoid_surface_z(0.0, self.spec.mouth_y, radii) * 0.92;
        let mut pm = p;
        let nx = (pm.x / mw.max(0.08)).clamp(-1.3, 1.3);
        pm.y -= pose.smile * 0.11 * nx * nx;
        let mouth = sd_ellipsoid(
            pm,
            Vec3::new(0.0, self.spec.mouth_y, mz),
            Vec3::new(mw, mh, 0.20),
        );
        hit = hit_ssub(hit, mouth, MaterialId::Mouth, 0.06);

        // Apply custom sculpted SDF parts declared in JSON
        for part in &self.spec.parts {
            let q = if part.mirror_x {
                Vec3::new(p.x.abs(), p.y, p.z)
            } else {
                p
            };
            let d = match part.shape {
                SdfShapeSpec::Sphere { center, radius } => {
                    sd_sphere(q, Vec3::from_array(center), radius)
                }
                SdfShapeSpec::Ellipsoid { center, radii } => {
                    sd_ellipsoid(q, Vec3::from_array(center), Vec3::from_array(radii))
                }
                SdfShapeSpec::RoundedBox {
                    center,
                    half_extents,
                    radius,
                } => sd_rounded_box(
                    q,
                    Vec3::from_array(center),
                    Vec3::from_array(half_extents),
                    radius,
                ),
                SdfShapeSpec::Capsule { a, b, radius } => {
                    sd_capsule(q, Vec3::from_array(a), Vec3::from_array(b), radius)
                }
                SdfShapeSpec::RoundCone { a, b, r1, r2 } => {
                    sd_round_cone(q, Vec3::from_array(a), Vec3::from_array(b), r1, r2)
                }
                SdfShapeSpec::Torus {
                    center,
                    major_r,
                    minor_r,
                } => sd_torus_z(q, Vec3::from_array(center), major_r, minor_r),
            };
            hit = match part.op {
                SdfBoolOp::Union => hit_smin(hit, d, part.material, part.smooth),
                SdfBoolOp::Subtract => hit_ssub(hit, d, part.material, part.smooth),
            };
        }

        hit
    }
}

// ============================================================================
// Central Character Registry & Group Manager
// ============================================================================

/// Central registry managing built-in characters (10 classic + 25 anime),
/// named character groups, custom Rust plugins, and external JSON plugins.
#[derive(Clone)]
pub struct CharacterRegistry {
    order: Vec<String>,
    characters: BTreeMap<String, Arc<dyn CharacterPlugin>>,
    custom_groups: BTreeMap<String, Vec<String>>,
}

impl std::fmt::Debug for CharacterRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CharacterRegistry")
            .field("count", &self.characters.len())
            .field("groups", &self.groups())
            .finish()
    }
}

impl Default for CharacterRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl CharacterRegistry {
    /// Create a registry pre-loaded with all 10 `classic`, 24 `heads`, 24 `realistic`, and 50 `anime` characters (108 total).
    pub fn with_builtins() -> Self {
        let mut reg = Self {
            order: Vec::new(),
            characters: BTreeMap::new(),
            custom_groups: BTreeMap::new(),
        };

        for &kind in CharacterKind::ALL {
            reg.register(Arc::new(ClassicCharacterAdapter(kind)));
        }
        for head in builtin_human_heads() {
            reg.register(Arc::new(head));
        }
        for real in builtin_realistic_characters() {
            reg.register(Arc::new(real));
        }
        for anime in builtin_anime_characters() {
            reg.register(Arc::new(anime));
        }

        reg
    }

    /// Create an empty registry (useful when you want only your own custom characters).
    pub fn empty() -> Self {
        Self {
            order: Vec::new(),
            characters: BTreeMap::new(),
            custom_groups: BTreeMap::new(),
        }
    }

    /// Register any [`CharacterPlugin`] (overwriting if an identical `id` already exists).
    pub fn register(&mut self, plugin: Arc<dyn CharacterPlugin>) {
        let id = plugin.id().trim().to_ascii_lowercase();
        if !self.characters.contains_key(&id) {
            self.order.push(id.clone());
        }
        self.characters.insert(id, plugin);
    }

    /// Look up a character by ID (case-insensitive; `"default"` resolves to `"human"`).
    pub fn get(&self, id: &str) -> Option<Arc<dyn CharacterPlugin>> {
        let key = match id.trim().to_ascii_lowercase().as_str() {
            "default" => "human".to_string(),
            "bot" => "robot".to_string(),
            other => other.to_string(),
        };
        self.characters.get(&key).cloned()
    }

    /// Total number of registered characters.
    pub fn len(&self) -> usize {
        self.characters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.characters.is_empty()
    }

    /// Return all registered characters in deterministic registration order.
    pub fn all(&self) -> Vec<Arc<dyn CharacterPlugin>> {
        self.order
            .iter()
            .filter_map(|id| self.characters.get(id).cloned())
            .collect()
    }

    /// Return serializable metadata for all registered characters (or filtered by optional group).
    pub fn list_metadata(&self, group: Option<&str>) -> Vec<CharacterMetadata> {
        let chars = match group {
            Some(g) if !g.eq_ignore_ascii_case("all") => self.characters_in_group(g),
            _ => self.all(),
        };
        chars
            .into_iter()
            .map(|c| CharacterMetadata {
                id: c.id().to_string(),
                display_name: c.display_name().to_string(),
                group: c.group().to_string(),
                tags: c.tags().iter().map(|s| s.to_string()).collect(),
                description: c.description().to_string(),
                default_palette: c.default_palette().name().to_string(),
            })
            .collect()
    }

    /// List all unique group names (primary groups, archetype style tags, and custom groups).
    pub fn groups(&self) -> Vec<String> {
        let mut names = Vec::new();
        let preferred = [
            "heads",
            "heads-female",
            "heads-male",
            "realistic",
            "realistic-female",
            "realistic-male",
            "professional",
            "anime",
            "anime-female",
            "anime-male",
            "warriors",
            "mages",
            "school",
            "glam",
            "scifi",
            "fantasy",
            "classic",
        ];
        for p in preferred {
            if !self.characters_in_group(p).is_empty() {
                names.push(p.to_string());
            }
        }
        for ch in self.all() {
            let g = ch.group().to_ascii_lowercase();
            if !names.contains(&g) {
                names.push(g);
            }
            for &tag in ch.tags() {
                let t = tag.to_ascii_lowercase();
                if !names.contains(&t) {
                    names.push(t);
                }
            }
        }
        for g in self.custom_groups.keys() {
            if !names.contains(g) {
                names.push(g.clone());
            }
        }
        names
    }

    /// Create or replace a named custom character group (e.g. `"favorites"`, `"team"`).
    pub fn create_group(&mut self, name: impl Into<String>, character_ids: &[&str]) {
        let key = name.into().trim().to_ascii_lowercase();
        let ids: Vec<String> = character_ids
            .iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|id| self.characters.contains_key(id))
            .collect();
        self.custom_groups.insert(key, ids);
    }

    /// Add an existing character ID to a custom group.
    pub fn add_to_group(&mut self, group: &str, character_id: &str) -> bool {
        let cid = character_id.trim().to_ascii_lowercase();
        if !self.characters.contains_key(&cid) {
            return false;
        }
        let g = group.trim().to_ascii_lowercase();
        let entry = self.custom_groups.entry(g).or_default();
        if !entry.contains(&cid) {
            entry.push(cid);
        }
        true
    }

    /// Retrieve all characters belonging to `group` (`"all"` returns every character).
    pub fn characters_in_group(&self, group: &str) -> Vec<Arc<dyn CharacterPlugin>> {
        let key = group.trim().to_ascii_lowercase();
        if key == "all" {
            return self.all();
        }
        if let Some(ids) = self.custom_groups.get(&key) {
            return ids
                .iter()
                .filter_map(|id| self.characters.get(id).cloned())
                .collect();
        }
        self.all()
            .into_iter()
            .filter(|c| {
                c.group().eq_ignore_ascii_case(&key)
                    || c.tags().iter().any(|t| t.eq_ignore_ascii_case(&key))
            })
            .collect()
    }

    /// Parse and register a single character (or JSON array of characters) from a JSON string.
    pub fn load_json_str(&mut self, json: &str) -> Result<Vec<String>> {
        let trimmed = json.trim();
        let specs: Vec<CharacterSpec> = if trimmed.starts_with('[') {
            serde_json::from_str(trimmed).context("failed parsing JSON character array plugin")?
        } else {
            vec![serde_json::from_str(trimmed).context("failed parsing JSON character plugin")?]
        };

        let mut loaded = Vec::with_capacity(specs.len());
        for spec in specs {
            let plugin = JsonCharacterPlugin::new(spec)?;
            let id = plugin.id().to_string();
            self.register(Arc::new(plugin));
            loaded.push(id);
        }
        Ok(loaded)
    }

    /// Load and register a JSON character plugin file from disk.
    pub fn load_json_file(&mut self, path: &Path) -> Result<Vec<String>> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("failed reading plugin file '{}'", path.display()))?;
        self.load_json_str(&text)
    }

    /// Load every `*.json` character plugin file found inside `dir`.
    pub fn load_plugin_dir(&mut self, dir: &Path) -> Result<Vec<String>> {
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .with_context(|| format!("failed reading plugin directory '{}'", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        paths.sort();

        let mut loaded = Vec::new();
        for p in paths {
            loaded.extend(self.load_json_file(&p)?);
        }
        Ok(loaded)
    }
}
