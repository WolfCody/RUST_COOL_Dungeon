//! Immutable owner OBJ and MTL, plus a small dynamic trail/pulse batch.
use super::{append_solid_box, append_vertex, cross, dot, subtract, WorldMeshError};
use std::sync::OnceLock;
const OBJ: &str = include_str!("../../assets/models/f1_grenade/f1_grenade.obj");
const MTL: &str = include_str!("../../assets/models/f1_grenade/f1_grenade.mtl");

fn triple<'a>(mut fields: impl Iterator<Item = &'a str>) -> Option<[f32; 3]> {
    Some([
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
    ])
}

fn read_model() -> Option<Vec<f32>> {
    let mut points = Vec::new();
    let mut out = Vec::new();
    let mut color = [1.; 4];
    for line in OBJ.lines() {
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("v") => {
                let [x, y, z] = triple(fields)?;
                points.push([2. * x, -2. * z, 2. * y]);
            }
            Some("usemtl") => {
                let name = fields.next()?;
                let mut lines = MTL.lines();
                lines.find(|l| l.strip_prefix("newmtl ") == Some(name))?;
                color[..3].copy_from_slice(&triple(
                    lines.next()?.strip_prefix("Kd ")?.split_whitespace(),
                )?);
            }
            Some("f") => {
                let mut triangle = [[0.; 3]; 3];
                for p in &mut triangle {
                    *p = *points.get(fields.next()?.parse::<usize>().ok()?.checked_sub(1)?)?;
                }
                let [a, b, c] = triangle;
                let n = cross(subtract(b, a), subtract(c, a));
                let length = dot(n, n).sqrt();
                if length <= 1e-10 {
                    continue;
                }
                for p in triangle {
                    append_vertex(&mut out, p, n.map(|x| x / length), [0.; 2], color).ok()?;
                }
            }
            _ => {}
        }
    }
    Some(out)
}

pub fn model() -> &'static [f32] {
    static MESH: OnceLock<Vec<f32>> = OnceLock::new();
    MESH.get_or_init(|| read_model().unwrap_or_default())
}

pub fn spark(out: &mut Vec<f32>, p: [f32; 3], size: f32) -> Result<(), WorldMeshError> {
    append_solid_box(
        out,
        p.map(|x| x - size),
        p.map(|x| x + size),
        [1.8, 0.77, 0.16, 1.],
    )
}

pub fn pulse(out: &mut Vec<f32>, [x, y, z]: [f32; 3], t: f32) -> Result<(), WorldMeshError> {
    for i in 0..24 {
        let (s, c) = (i as f32 * 2.4).sin_cos();
        let radius = (0.15 + t) * (0.6 + (i % 3) as f32 * 0.22);
        spark(
            out,
            [
                x + s * radius,
                y + c * radius,
                z + 0.07 + t * (i % 6) as f32 * 0.20,
            ],
            0.052 * (1. - t),
        )?;
    }
    Ok(())
}

/// Original campaign label order, independent of the hidden potion identity.
const BOTTLE_COLORS: [[f32; 3]; 12] = [
    [0.72, 0.12, 0.18],
    [0.82, 0.45, 0.13],
    [0.88, 0.74, 0.18],
    [0.20, 0.60, 0.33],
    [0.18, 0.69, 0.66],
    [0.20, 0.44, 0.81],
    [0.32, 0.24, 0.64],
    [0.72, 0.28, 0.64],
    [0.39, 0.27, 0.17],
    [0.19, 0.20, 0.23],
    [0.67, 0.71, 0.75],
    [0.88, 0.84, 0.67],
];

pub fn potion_bottle(
    out: &mut Vec<f32>,
    [x, y, z]: [f32; 3],
    appearance: u8,
) -> Result<(), WorldMeshError> {
    let c = BOTTLE_COLORS[usize::from(appearance).min(11)];
    append_solid_box(
        out,
        [x - 0.075, y - 0.075, z - 0.095],
        [x + 0.075, y + 0.075, z + 0.045],
        [c[0], c[1], c[2], 1.],
    )?;
    append_solid_box(
        out,
        [x - 0.035, y - 0.035, z + 0.045],
        [x + 0.035, y + 0.035, z + 0.105],
        [c[0] * 0.7, c[1] * 0.7, c[2] * 0.7, 1.],
    )?;
    append_solid_box(
        out,
        [x - 0.045, y - 0.045, z + 0.105],
        [x + 0.045, y + 0.045, z + 0.14],
        [0.44, 0.28, 0.12, 1.],
    )
}

/// Bounded pixel-style motes, not an extra world light or grenade blast.
pub fn potion_cloud(
    out: &mut Vec<f32>,
    [x, y, z]: [f32; 3],
    t: f32,
    radius: f32,
    tint: [f32; 3],
) -> Result<(), WorldMeshError> {
    for i in 0..16 {
        let (s, c) = (i as f32 * 2.4 + t * 1.5).sin_cos();
        let r = radius * (0.18 + 0.68 * (i % 5) as f32 / 4.0) * (0.3 + 0.7 * t);
        let p = [x + s * r, y + c * r, z + 0.12 + (i % 4) as f32 * 0.12];
        let size = 0.055 * (1.0 - t).max(0.1);
        append_solid_box(
            out,
            p.map(|v| v - size),
            p.map(|v| v + size),
            [tint[0], tint[1], tint[2], 1.],
        )?;
    }
    Ok(())
}

pub fn corrosion_motes(
    out: &mut Vec<f32>,
    [x, y, z]: [f32; 3],
    density: f32,
) -> Result<(), WorldMeshError> {
    let size = (0.035 + density * 0.06).min(0.12);
    for [dx, dy, dz] in [[-0.18, 0.12, 0.21], [0.19, -0.12, 0.43]] {
        let p = [x + dx, y + dy, z + dz];
        append_solid_box(
            out,
            p.map(|v| v - size),
            p.map(|v| v + size),
            [0.91, 0.50, 0.17, 1.],
        )?;
    }
    Ok(())
}

/// Compact world dart: four tapered shaft sides and two cross-fletch planes.
pub fn tavern_dart(
    out: &mut Vec<f32>,
    tip: [f32; 3],
    direction: [f32; 3],
    roll: f32,
) -> Result<(), WorldMeshError> {
    let axis = if direction[2].abs() < 0.95 {
        [0., 0., 1.]
    } else {
        [1., 0., 0.]
    };
    let mut u = cross(direction, axis);
    let n = dot(u, u).sqrt().max(0.001);
    u = u.map(|v| v / n);
    let v = cross(direction, u);
    let (s, c) = roll.sin_cos();
    let at = |back: f32, x: f32, y: f32| {
        std::array::from_fn(|i| {
            tip[i] - direction[i] * back + u[i] * (c * x - s * y) + v[i] * (s * x + c * y)
        })
    };
    let metal = [0.63, 0.63, 0.58, 1.];
    let fin = [0.87, 0.18, 0.068, 1.];
    let sides = [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]];
    for (i, [x, y]) in sides.into_iter().enumerate() {
        let [xx, yy] = sides[(i + 1) % 4];
        let a = at(0.065, x * 0.012, y * 0.012);
        let b = at(0.065, xx * 0.012, yy * 0.012);
        let c = at(0.238, x * 0.009, y * 0.009);
        let d = at(0.238, xx * 0.009, yy * 0.009);
        let normal = cross(subtract(b, a), subtract(c, a));
        let length = dot(normal, normal).sqrt().max(1e-7);
        let normal = normal.map(|v| v / length);
        for pos in [tip, b, a, a, b, c, c, b, d] {
            append_vertex(out, pos, normal, [0.; 2], metal)?;
        }
    }
    for [x, y] in [[0.05, 0.], [0., 0.05]] {
        let a = at(0.15, 0., 0.);
        let b = at(0.25, x, y);
        let c = at(0.25, -x, -y);
        let normal = cross(subtract(b, a), subtract(c, a));
        let length = dot(normal, normal).sqrt().max(1e-7);
        let normal = normal.map(|v| v / length);
        for pos in [a, b, c, c, b, a] {
            append_vertex(out, pos, normal, [0.; 2], fin)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn potion_meshes_fit_the_existing_dynamic_upload() {
        let mut out = Vec::new();
        for appearance in 0..12 {
            out.clear();
            potion_bottle(&mut out, [0., 0., 0.], appearance).unwrap();
            assert_eq!(out.len(), 3 * 36 * 12);
            assert!(out.iter().all(|v| v.is_finite()));
        }
        out.clear();
        potion_cloud(&mut out, [0., 0., 0.], 0.5, 2.3, [0.4, 0.7, 0.2]).unwrap();
        assert_eq!(out.len(), 16 * 36 * 12);
        assert!(out.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn owner_mesh_is_finite_and_within_the_static_upload_budget() {
        assert_eq!(model().len(), 1140 * 36);
        assert!(model().iter().all(|v| v.is_finite()));
        assert!(model().len() <= 4096 * 12);
    }
}
