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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owner_mesh_is_finite_and_within_the_static_upload_budget() {
        assert_eq!(model().len(), 1140 * 36);
        assert!(model().iter().all(|v| v.is_finite()));
        assert!(model().len() <= 4096 * 12);
    }
}
