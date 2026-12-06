//! Parallel Rayon 3D SDF raymarcher, studio lighting, and terminal encoders.

pub mod canvas;
#[cfg(feature = "terminal")]
pub mod terminal;

#[cfg(feature = "cli")]
use clap::ValueEnum;
use glam::Vec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::sdf::material::PaletteKind;
use crate::sdf::scene::Scene;

/// Terminal output rendering mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "cli", derive(ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum RenderMode {
    /// Classic shaded ASCII density characters with truecolor ANSI.
    Ascii,
    /// HD 2x vertical pixel resolution using Unicode upper half-blocks (`▀`).
    #[default]
    HalfBlock,
    /// High-density 2x4 sub-pixel Unicode Braille (`⣿`) contour rendering.
    Braille,
}

impl RenderMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ascii => "ascii",
            Self::HalfBlock => "half-block",
            Self::Braille => "braille",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Ascii => Self::HalfBlock,
            Self::HalfBlock => Self::Braille,
            Self::Braille => Self::Ascii,
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ascii" => Some(Self::Ascii),
            "half-block" | "halfblock" | "hd" | "block" => Some(Self::HalfBlock),
            "braille" => Some(Self::Braille),
            _ => None,
        }
    }

    /// Sub-pixel framebuffer dimensions `(width, height)` for a terminal of `(cols, rows)`.
    pub fn pixel_dims(self, cols: usize, rows: usize) -> (usize, usize) {
        let c = cols.max(4);
        let r = rows.max(4);
        match self {
            Self::Ascii => (c, r),
            Self::HalfBlock => (c, r * 2),
            Self::Braille => (c * 2, r * 4),
        }
    }

    /// Effective pixel aspect ratio `(pixel_width / pixel_height)`.
    /// Terminal cells are roughly twice as tall as they are wide (`cell_aspect ≈ 0.5`).
    pub fn pixel_aspect(self) -> f32 {
        match self {
            Self::Ascii => 0.50,
            // Half-block splits a cell into 2 vertically -> each sub-pixel is ~square (1:1).
            Self::HalfBlock => 1.00,
            // Braille splits a cell into 2x4 -> each dot is ~square (1:1).
            Self::Braille => 1.00,
        }
    }
}

/// Perspective camera for 3D SDF rendering.
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub pos: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_deg: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pos: Vec3::new(0.0, 0.0, 3.8),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_deg: 46.0,
        }
    }
}

/// Raymarcher quality and shading settings.
#[derive(Debug, Clone, Copy)]
pub struct RaymarchConfig {
    pub max_steps: u32,
    pub max_dist: f32,
    pub epsilon: f32,
    pub ao: bool,
    pub cel_bands: Option<u8>,
}

impl Default for RaymarchConfig {
    fn default() -> Self {
        Self {
            max_steps: 56,
            max_dist: 12.0,
            epsilon: 0.0022,
            ao: true,
            cel_bands: None,
        }
    }
}

/// Single shaded pixel in the raymarched framebuffer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pixel {
    pub rgb: [u8; 3],
    pub luma: f32,
    pub hit: bool,
}

/// Raymarched RGBA/luma framebuffer ready for terminal encoding.
#[derive(Debug, Clone)]
pub struct FrameBuffer {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Pixel>,
}

impl FrameBuffer {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![Pixel::default(); width * height],
        }
    }

    #[inline(always)]
    pub fn get(&self, x: usize, y: usize) -> Pixel {
        self.pixels[y * self.width + x]
    }
}

#[inline(always)]
fn intersect_sphere(ro: Vec3, rd: Vec3, center: Vec3, radius: f32) -> Option<(f32, f32)> {
    let oc = ro - center;
    let b = oc.dot(rd);
    let c = oc.length_squared() - radius * radius;
    let h = b * b - c;
    if h < 0.0 {
        return None;
    }
    let sqrt_h = h.sqrt();
    let t_near = (-b - sqrt_h).max(0.0);
    let t_far = -b + sqrt_h;
    if t_far < 0.0 {
        None
    } else {
        Some((t_near, t_far))
    }
}

/// 4-tap tetrahedral normal estimation (faster and symmetric compared to 6-tap central diff).
#[inline(always)]
fn calc_normal<S: Scene>(scene: &S, p: Vec3) -> Vec3 {
    const E: f32 = 0.0018;
    let k0 = Vec3::new(1.0, -1.0, -1.0);
    let k1 = Vec3::new(-1.0, -1.0, 1.0);
    let k2 = Vec3::new(-1.0, 1.0, -1.0);
    let k3 = Vec3::new(1.0, 1.0, 1.0);
    (k0 * scene.eval(p + k0 * E).dist
        + k1 * scene.eval(p + k1 * E).dist
        + k2 * scene.eval(p + k2 * E).dist
        + k3 * scene.eval(p + k3 * E).dist)
        .normalize_or_zero()
}

/// Fast 3-tap SDF ambient occlusion for recessed eye sockets, lips, and ears.
#[inline(always)]
fn calc_ao<S: Scene>(scene: &S, p: Vec3, n: Vec3) -> f32 {
    let mut occ = 0.0_f32;
    let mut weight = 0.52_f32;
    for h in [0.045_f32, 0.12_f32, 0.24_f32] {
        let d = scene.eval(p + n * h).dist;
        occ += (h - d).max(0.0) * weight;
        weight *= 0.55;
    }
    (1.0 - 2.4 * occ).clamp(0.22, 1.0)
}

#[inline(always)]
fn linear_to_srgb_u8(c: f32) -> u8 {
    // Soft filmic roll-off + gamma ~2.0 for vibrant terminal colors.
    let mapped = (c / (1.0 + 0.25 * c)).clamp(0.0, 1.0);
    (mapped.sqrt() * 255.0 + 0.5).clamp(0.0, 255.0) as u8
}

/// Render a 3D SDF [`Scene`] in parallel across all CPU cores using Rayon.
pub fn render_scene<S: Scene>(
    scene: &S,
    cols: usize,
    rows: usize,
    mode: RenderMode,
    camera: &Camera,
    palette: PaletteKind,
    config: &RaymarchConfig,
) -> FrameBuffer {
    let (width, height) = mode.pixel_dims(cols, rows);
    let mut fb = FrameBuffer::new(width, height);
    render_scene_into(scene, &mut fb, mode, camera, palette, config);
    fb
}

/// Render directly into a reusable [`FrameBuffer`] (zero per-frame heap allocation).
pub fn render_scene_into<S: Scene>(
    scene: &S,
    fb: &mut FrameBuffer,
    mode: RenderMode,
    camera: &Camera,
    palette: PaletteKind,
    config: &RaymarchConfig,
) {
    let width = fb.width;
    let height = fb.height;
    let forward = (camera.target - camera.pos).normalize_or_zero();
    let right = forward.cross(camera.up).normalize_or_zero();
    let up = right.cross(forward).normalize_or_zero();

    let half_h = (camera.fov_deg.to_radians() * 0.5).tan();
    let aspect = (width as f32 / height as f32) * mode.pixel_aspect();
    let half_w = half_h * aspect;

    let (bound_center, bound_radius) = scene.bounding_sphere();
    let bg_base = palette.background();
    let rim_tint = scene.rim_override().unwrap_or_else(|| palette.rim_color());

    // Studio 3-point lighting directions (world space, face looks along +Z).
    let key_dir = Vec3::new(0.45, 0.72, 0.85).normalize();
    let fill_dir = Vec3::new(-0.75, -0.20, 0.55).normalize();
    let rim_dir = Vec3::new(-0.65, 0.48, -0.58).normalize();

    let inv_w = 2.0 / width.max(1) as f32;
    let inv_h = 2.0 / height.max(1) as f32;

    fb.pixels
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, row)| {
            let ndc_y = 1.0 - (y as f32 + 0.5) * inv_h;
            let row_bg_grad = 1.0 + 0.25 * (1.0 - ndc_y.abs());

            for (x, pixel) in row.iter_mut().enumerate() {
                let ndc_x = (x as f32 + 0.5) * inv_w - 1.0;
                let rd = (forward + right * (ndc_x * half_w) + up * (ndc_y * half_h)).normalize();

                // Fast analytical bounding-sphere reject.
                let Some((t_start, t_end)) =
                    intersect_sphere(camera.pos, rd, bound_center, bound_radius)
                else {
                    let bg = bg_base * row_bg_grad;
                    *pixel = Pixel {
                        rgb: [
                            linear_to_srgb_u8(bg.x),
                            linear_to_srgb_u8(bg.y),
                            linear_to_srgb_u8(bg.z),
                        ],
                        luma: 0.0,
                        hit: false,
                    };
                    continue;
                };

                let mut t = t_start;
                let max_t = t_end.min(config.max_dist);
                let mut hit_mat = None;

                for _ in 0..config.max_steps {
                    let p = camera.pos + rd * t;
                    let h = scene.eval(p);
                    if h.dist < config.epsilon {
                        hit_mat = Some((p, h.mat));
                        break;
                    }
                    t += h.dist * 0.96;
                    if t > max_t {
                        break;
                    }
                }

                let Some((hit_pos, mat_id)) = hit_mat else {
                    let bg = bg_base * row_bg_grad;
                    *pixel = Pixel {
                        rgb: [
                            linear_to_srgb_u8(bg.x),
                            linear_to_srgb_u8(bg.y),
                            linear_to_srgb_u8(bg.z),
                        ],
                        luma: 0.0,
                        hit: false,
                    };
                    continue;
                };

                let n = calc_normal(scene, hit_pos);
                let v = -rd;
                let ao = if config.ao {
                    calc_ao(scene, hit_pos, n)
                } else {
                    1.0
                };

                let props = scene
                    .material_override(mat_id)
                    .unwrap_or_else(|| palette.material(mat_id));

                // Key diffuse + optional toon/cel quantization.
                let mut key_diff = n.dot(key_dir).max(0.0);
                if let Some(bands) = config.cel_bands {
                    let b = bands.max(2) as f32;
                    key_diff = (key_diff * b).floor() / (b - 1.0);
                }

                // Soft sky/fill wrap light.
                let fill_diff = (n.dot(fill_dir) * 0.5 + 0.5).max(0.0) * 0.28;
                let ambient = 0.16 * ao;

                // Blinn-Phong key specular.
                let half_vec = (key_dir + v).normalize_or_zero();
                let spec = n.dot(half_vec).max(0.0).powf(props.shininess) * props.spec;

                // Fresnel silhouette rim light for 3D pop on dark terminals.
                let fresnel = (1.0 - n.dot(v).max(0.0)).powf(2.4);
                let rim_mask = (n.dot(rim_dir) * 0.5 + 0.5).max(0.15);
                let rim = rim_tint * (fresnel * rim_mask * 0.62);

                let diffuse_light = Vec3::new(1.04, 0.98, 0.94) * (key_diff * 0.88 * ao)
                    + Vec3::new(0.68, 0.80, 1.0) * (fill_diff * ao)
                    + Vec3::splat(ambient);

                let color = props.base * diffuse_light
                    + Vec3::splat(spec)
                    + rim
                    + props.base * props.emissive;

                let luma = (0.299 * color.x + 0.587 * color.y + 0.114 * color.z).clamp(0.0, 1.0);

                *pixel = Pixel {
                    rgb: [
                        linear_to_srgb_u8(color.x),
                        linear_to_srgb_u8(color.y),
                        linear_to_srgb_u8(color.z),
                    ],
                    luma: luma.max(0.08),
                    hit: true,
                };
            }
        });
}
