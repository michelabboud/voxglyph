//! High-performance SIMD Signed Distance Function primitives & boolean ops.

pub mod anime;
pub mod characters;
pub mod heads;
pub mod material;
pub mod plugin;
pub mod realistic;
pub mod scene;

use glam::Vec3;
use material::{MaterialId, SdfHit};

/// Sphere SDF.
#[inline(always)]
pub fn sd_sphere(p: Vec3, center: Vec3, radius: f32) -> f32 {
    (p - center).length() - radius
}

/// Ellipsoid SDF (Inigo Quilez approximation).
#[inline(always)]
pub fn sd_ellipsoid(p: Vec3, center: Vec3, radii: Vec3) -> f32 {
    let r = radii.max(Vec3::splat(1e-5));
    let q = (p - center) / r;
    let k0 = q.length();
    if k0 < 1e-6 {
        return -r.min_element();
    }
    let k1 = (q / r).length();
    if k1 < 1e-6 {
        return -r.min_element();
    }
    k0 * (k0 - 1.0) / k1
}

/// Axis-aligned rounded box SDF (`half_size` = outer half-extents, `radius` = fillet).
#[inline(always)]
pub fn sd_rounded_box(p: Vec3, center: Vec3, half_size: Vec3, radius: f32) -> f32 {
    let s = (half_size - Vec3::splat(radius)).max(Vec3::splat(1e-5));
    let q = (p - center).abs() - s;
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - radius
}

/// Line-segment capsule SDF.
#[inline(always)]
pub fn sd_capsule(p: Vec3, a: Vec3, b: Vec3, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let denom = ba.dot(ba).max(1e-8);
    let h = (pa.dot(ba) / denom).clamp(0.0, 1.0);
    (pa - ba * h).length() - r
}

/// Exact tapered capsule / round cone SDF from `a` (radius `r1`) to `b` (radius `r2`).
#[inline(always)]
pub fn sd_round_cone(p: Vec3, a: Vec3, b: Vec3, r1: f32, r2: f32) -> f32 {
    let ba = b - a;
    let l2 = ba.dot(ba);
    if l2 < 1e-8 {
        return (p - a).length() - r1.max(r2);
    }
    let rr = r1 - r2;
    let a2 = l2 - rr * rr;
    if a2 <= 1e-8 {
        return ((p - a).length() - r1).min((p - b).length() - r2);
    }
    let il2 = 1.0 / l2;

    let pa = p - a;
    let y = pa.dot(ba);
    let z = y - l2;
    let x2 = (pa * l2 - ba * y).length_squared();
    let y2 = y * y * l2;
    let z2 = z * z * l2;

    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        (x2 + z2).sqrt() * il2 - r2
    } else if y.signum() * a2 * y2 < k {
        (x2 + y2).sqrt() * il2 - r1
    } else {
        ((x2 * a2 * il2).max(0.0).sqrt() + y * rr) * il2 - r1
    }
}

/// Torus SDF facing along the Z axis (great for fish lips / rings).
#[inline(always)]
pub fn sd_torus_z(p: Vec3, center: Vec3, major_r: f32, minor_r: f32) -> f32 {
    let q = p - center;
    let ring = (q.x * q.x + q.y * q.y).sqrt() - major_r;
    (ring * ring + q.z * q.z).sqrt() - minor_r
}

/// Polynomial smooth union (`k` = blend radius).
#[inline(always)]
pub fn smin(d1: f32, d2: f32, k: f32) -> f32 {
    if k <= 1e-6 {
        return d1.min(d2);
    }
    let h = (k - (d1 - d2).abs()).max(0.0) / k;
    d1.min(d2) - h * h * k * 0.25
}

/// Polynomial smooth subtraction: carve `d_sub` out of `d_base`.
#[inline(always)]
pub fn ssub(d_sub: f32, d_base: f32, k: f32) -> f32 {
    if k <= 1e-6 {
        return (-d_sub).max(d_base);
    }
    let h = (k - (-d_sub - d_base).abs()).max(0.0) / k;
    (-d_sub).max(d_base) + h * h * k * 0.25
}

/// Material-aware smooth union: blends distance and selects the closer material.
#[inline(always)]
pub fn hit_smin(base: SdfHit, add_dist: f32, add_mat: MaterialId, k: f32) -> SdfHit {
    let dist = smin(base.dist, add_dist, k);
    let mat = if add_dist < base.dist {
        add_mat
    } else {
        base.mat
    };
    SdfHit::new(dist, mat)
}

/// Material-aware smooth subtraction: carves `sub_dist` out of `base`, painting cavity with `cavity_mat`.
#[inline(always)]
pub fn hit_ssub(base: SdfHit, sub_dist: f32, cavity_mat: MaterialId, k: f32) -> SdfHit {
    let dist = ssub(sub_dist, base.dist, k);
    let mat = if -sub_dist > base.dist - k * 0.35 {
        cavity_mat
    } else {
        base.mat
    };
    SdfHit::new(dist, mat)
}

/// Compute front (+Z) surface coordinate on an ellipsoid at `(x, y)`.
#[inline(always)]
pub fn ellipsoid_surface_z(x: f32, y: f32, radii: Vec3) -> f32 {
    let ux = x / radii.x.max(1e-4);
    let uy = y / radii.y.max(1e-4);
    let u = ux * ux + uy * uy;
    let inside = (1.0 - u.min(0.92)).max(0.08);
    radii.z * inside.sqrt()
}

/// Smoothstep helper (0..1).
#[inline(always)]
pub fn smootherstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
