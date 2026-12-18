// SPDX-License-Identifier: GPL-3.0-or-later
//! Static low-poly mountain scenery and a protected lookout. None of the
//! panorama participates in simulation: the original solid grid remains the
//! physical boundary, including when sprinting, driving or jumping.
use super::{
    append_quad, append_solid_box, append_vertex, cross, dot, subtract, WorldMeshError,
    PROP_MATERIAL,
};
use dungeon_core::surface_town::{HEIGHT, WIDTH};
type V = [f32; 3];
type Color = [f32; 4];
type Draw = Result<(), WorldMeshError>;
const UV: [[f32; 2]; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
pub(super) const SCENERY: f32 = 0.69;
const ROCK: Color = [0.29, 0.30, 0.31, PROP_MATERIAL];
const CAP: Color = [0.42, 0.40, 0.34, PROP_MATERIAL];

pub(super) fn is_parapet(x: usize, y: usize, dx: i32, dy: i32, height: usize) -> bool {
    (y >= 80 && y < height - 1 && ((x == 1 && dx == -1) || (x == WIDTH - 2 && dx == 1)))
        || (y == height - 2 && dy == 1 && (1..WIDTH - 1).contains(&x))
}

pub(super) fn parapet(v: &mut Vec<f32>, x: usize, y: usize, dx: i32, dy: i32, floor: f32) -> Draw {
    let (x, y) = (x as f32, y as f32);
    let (lo, hi) = match (dx, dy) {
        (-1, 0) => ([x - 0.42, y], [x, y + 1.]),
        (1, 0) => ([x + 1., y], [x + 1.42, y + 1.]),
        (0, 1) => ([x, y + 1.], [x + 1., y + 1.42]),
        _ => return Ok(()),
    };
    append_solid_box(
        v,
        [lo[0], lo[1], floor - 0.12],
        [hi[0], hi[1], floor + 0.84],
        ROCK,
    )?;
    append_solid_box(
        v,
        [lo[0], lo[1], floor + 0.84],
        [hi[0], hi[1], floor + 0.95],
        CAP,
    )
}

fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x85eb_ca6b) ^ (y as u32).wrapping_mul(0xc2b2_ae35) ^ salt;
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb_352d);
    n ^= n >> 15;
    (n & 65535) as f32 / 65535.
}

fn distance(x: f32, y: f32) -> f32 {
    let dx = (-x).max(x - WIDTH as f32).max(0.);
    let dy = (-y).max(y - HEIGHT as f32).max(0.);
    dx.hypot(dy)
}

fn elevation(x: f32, y: f32) -> f32 {
    let d = distance(x, y);
    let valley = (d * 1.36).min(28.);
    let rocky = (d / 17.).clamp(0., 1.)
        * (2.8 * (x * 0.17 + y * 0.09).sin() + 1.9 * (x * 0.31 - y * 0.18).cos());
    let ridge = (1. - ((d - 87.) / 32.).abs()).max(0.) * (20. + 8. * (y * 0.055 + x * 0.072).sin());
    -0.19 - valley + rocky + ridge
}

fn tri(v: &mut Vec<f32>, a: V, b: V, c: V, color: Color) -> Draw {
    let n = cross(subtract(b, a), subtract(c, a));
    let len = dot(n, n).sqrt().max(0.0001);
    let n = n.map(|f| f / len);
    for p in [a, b, c] {
        append_vertex(v, p, n, [0., 0.], color)?;
    }
    Ok(())
}

fn forest(v: &mut Vec<f32>, x: f32, y: f32, z: f32, seed: f32) -> Draw {
    let h = 2.4 + 2.4 * seed;
    let bark = [0.19, 0.12, 0.08, SCENERY];
    // The thin trunk is a pair of crossed planes. Pine crowns hide
    // their backs at almost all angles and reduce the static vertex budget.
    for (dx, dy) in [(0.11, 0.), (0., 0.11)] {
        let n = [-dy / 0.11, dx / 0.11, 0.];
        let p = [
            [x - dx, y - dy, z - 0.12],
            [x + dx, y + dy, z - 0.12],
            [x + dx, y + dy, z + h * 0.48],
            [x - dx, y - dy, z + h * 0.48],
        ];
        append_quad(v, p, n, bark, UV)?;
        append_quad(v, p, n.map(|e| -e), bark, UV)?;
    }
    for (bottom, top, radius, tint) in [
        (0.18, 0.78, 0.29, [0.12, 0.25, 0.17]),
        (0.43, 1., 0.23, [0.17, 0.33, 0.20]),
    ] {
        for i in 0..5 {
            let a = core::f32::consts::TAU * (i as f32 / 5. + seed);
            let b = a + core::f32::consts::TAU / 5.;
            let r = h * radius;
            let shade = 0.80 + 0.12 * (i % 3) as f32;
            tri(
                v,
                [x + r * a.cos(), y + r * a.sin(), z + h * bottom],
                [x + r * b.cos(), y + r * b.sin(), z + h * bottom],
                [x, y, z + h * top],
                [tint[0] * shade, tint[1] * shade, tint[2] * shade, SCENERY],
            )?;
        }
    }
    Ok(())
}

// The ground grid includes the exact city edge. No triangle crosses the
// playable plateau. Coarse cells and sparse faceted pines stay GPU-friendly.
fn knots(end: usize) -> Vec<i32> {
    let e = end as i32;
    (-100..0)
        .step_by(5)
        .chain([0, e])
        .chain((e + 5..=e + 100).step_by(5))
        .collect()
}

fn terrain(v: &mut Vec<f32>) -> Draw {
    let mut xs = knots(WIDTH);
    // Subdivide the in-town span too, so the north/south slopes are not strips.
    xs.extend((5..WIDTH as i32).step_by(5));
    xs.sort_unstable();
    let mut ys = knots(HEIGHT);
    ys.extend((5..HEIGHT as i32).step_by(5));
    ys.sort_unstable();
    for yy in ys.windows(2) {
        for xx in xs.windows(2) {
            let (x0, x1, y0, y1) = (xx[0], xx[1], yy[0], yy[1]);
            if x0 >= 0 && x1 <= WIDTH as i32 && y0 >= 0 && y1 <= HEIGHT as i32 {
                continue;
            }
            let p = |x: i32, y: i32| [x as f32, y as f32, elevation(x as f32, y as f32)];
            let a = p(x0, y0);
            let b = p(x1, y0);
            let c = p(x1, y1);
            let d = p(x0, y1);
            let q = hash(x0, y0, 23);
            let dist = distance((x0 + x1) as f32 * 0.5, (y0 + y1) as f32 * 0.5);
            let color = if dist < 13. {
                [0.25 + q * 0.055, 0.24 + q * 0.05, 0.21 + q * 0.04, SCENERY]
            } else {
                [
                    0.125 + 0.045 * q,
                    0.21 + 0.07 * q,
                    0.135 + 0.045 * q,
                    SCENERY,
                ]
            };
            tri(v, a, b, c, color)?;
            tri(
                v,
                a,
                c,
                d,
                [color[0] * 0.92, color[1] * 0.94, color[2] * 0.94, SCENERY],
            )?;
            if dist > 12. && dist < 92. && q > if dist < 48. { 0.38 } else { 0.66 } {
                // Match the triangulated surface exactly, not the analytic
                // height between samples, to avoid floating trees.
                let u = 0.16 + 0.68 * hash(x0, y0, 72);
                let w = 0.16 + 0.68 * hash(x0, y0, 91);
                let z = if w <= u {
                    a[2] * (1. - u) + b[2] * (u - w) + c[2] * w
                } else {
                    a[2] * (1. - w) + c[2] * u + d[2] * (w - u)
                };
                forest(
                    v,
                    x0 as f32 + (x1 - x0) as f32 * u,
                    y0 as f32 + (y1 - y0) as f32 * w,
                    z,
                    q,
                )?;
            }
        }
    }
    Ok(())
}

fn sky(v: &mut Vec<f32>) -> Draw {
    let (l, r, n, s, b, t) = (
        -116.,
        WIDTH as f32 + 116.,
        -116.,
        HEIGHT as f32 + 116.,
        -66.,
        72.,
    );
    let tint = [1., 1., 1., 0.62];
    for (p, normal) in [
        ([[l, n, t], [r, n, t], [r, s, t], [l, s, t]], [0., 0., -1.]),
        ([[l, n, b], [l, s, b], [l, s, t], [l, n, t]], [1., 0., 0.]),
        ([[r, n, b], [r, s, b], [r, s, t], [r, n, t]], [-1., 0., 0.]),
        ([[l, n, b], [r, n, b], [r, n, t], [l, n, t]], [0., 1., 0.]),
        ([[l, s, b], [r, s, b], [r, s, t], [l, s, t]], [0., -1., 0.]),
        ([[l, n, b], [r, n, b], [r, s, b], [l, s, b]], [0., 0., 1.]),
    ] {
        append_quad(v, p, normal, tint, UV)?;
    }
    Ok(())
}

fn cottage(v: &mut Vec<f32>) -> Draw {
    // The playable room and door are authored by the shared Rust town layout.
    // Roof, chimney, porch and windows are facade details only.
    let roof = [0.21, 0.18, 0.16, PROP_MATERIAL];
    for (a, b, c, d, n) in [
        (
            [4.7, 164.7, 2.76],
            [11.3, 164.7, 2.76],
            [8., 164.7, 4.35],
            [8., 164.7, 4.35],
            [0., -1., 0.],
        ),
        (
            [4.7, 171.3, 2.76],
            [11.3, 171.3, 2.76],
            [8., 171.3, 4.35],
            [8., 171.3, 4.35],
            [0., 1., 0.],
        ),
        (
            [4.7, 164.7, 2.76],
            [4.7, 171.3, 2.76],
            [8., 171.3, 4.35],
            [8., 164.7, 4.35],
            [-0.44, 0., 0.9],
        ),
        (
            [11.3, 164.7, 2.76],
            [11.3, 171.3, 2.76],
            [8., 171.3, 4.35],
            [8., 164.7, 4.35],
            [0.44, 0., 0.9],
        ),
    ] {
        if c == d {
            let sign = dot(cross(subtract(b, a), subtract(c, a)), n);
            if sign > 0. {
                tri(v, a, b, c, roof)?;
            } else {
                tri(v, a, c, b, roof)?;
            }
        } else {
            append_quad(v, [a, b, c, d], n, roof, UV)?;
        }
    }
    append_solid_box(v, [6.2, 169.7, 2.65], [6.85, 170.35, 4.63], ROCK)?;
    append_solid_box(v, [6.12, 169.62, 4.63], [6.93, 170.43, 4.76], CAP)?;
    for y in [166.45, 169.45] {
        let glow = [0.77, 0.47, 0.21, 0.76];
        append_solid_box(
            v,
            [4.94, y, 1.12],
            [4.985, y + 0.86, 1.99],
            [0.21, 0.125, 0.07, PROP_MATERIAL],
        )?;
        append_solid_box(v, [4.935, y + 0.075, 1.2], [4.94, y + 0.785, 1.91], glow)?;
        append_solid_box(v, [4.92, y + 0.40, 1.12], [4.945, y + 0.46, 1.99], ROCK)?;
        append_solid_box(v, [4.92, y, 1.53], [4.945, y + 0.86, 1.59], ROCK)?;
    }
    Ok(())
}

pub(super) fn append(v: &mut Vec<f32>, has_cottage: bool) -> Draw {
    sky(v)?;
    if has_cottage {
        cottage(v)?;
    }
    terrain(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_mesh::WORLD_VERTEX_STRIDE;
    #[test]
    fn panorama_is_finite_deterministic_and_bounded() {
        let mut a = vec![];
        let mut b = vec![];
        append(&mut a, true).unwrap();
        append(&mut b, true).unwrap();
        assert_eq!(a, b);
        assert!(a.iter().all(|f| f.is_finite()));
        assert!(a.len() / WORLD_VERTEX_STRIDE < 145_000);
        let landscape = a
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|v| v[11] == SCENERY);
        assert!(landscape.clone().any(|v| v[2] < -27.));
        assert!(landscape.clone().any(|v| v[0] < -50.));
        assert!(landscape
            .clone()
            .all(|v| v[0] <= 0. || v[0] >= WIDTH as f32 || v[1] <= 0. || v[1] >= HEIGHT as f32));
        assert!(is_parapet(1, 174, -1, 0, HEIGHT));
        assert!(!is_parapet(5, 168, 1, 0, HEIGHT));
    }

    #[test]
    fn live_city_has_panorama_and_old_town_does_not() {
        use crate::world_mesh::build_campaign_grid_mesh_with_roof;
        use dungeon_core::surface_town::{new_town, TownTiles, COTTAGE_DOOR, PREVIOUS_HEIGHT};
        let t = TownTiles {
            wall: 4,
            ground: 1,
            grass: 2,
            paving: 20,
            indoors: 14,
            door: 5,
            statue: 25,
            shelf: 27,
            barricade: 13,
            water: 29,
            exit: 8,
        };
        let tiles = new_town(t);
        for height in [PREVIOUS_HEIGHT, HEIGHT] {
            let n = WIDTH * height;
            let mut tiles = tiles[..n].to_vec();
            if height == PREVIOUS_HEIGHT {
                tiles[n - WIDTH..].fill(4);
            }
            let solid: Vec<_> = tiles
                .iter()
                .map(|&t| matches!(t, 4 | 5 | 13 | 25 | 27))
                .collect();
            let mesh = build_campaign_grid_mesh_with_roof(
                WIDTH,
                height,
                &solid,
                &tiles,
                &vec![0.; n],
                &vec![2.8; n],
                &vec![None; n],
                0,
                true,
            )
            .unwrap();
            let landscape = mesh
                .vertices
                .chunks_exact(WORLD_VERTEX_STRIDE)
                .filter(|v| v[11] == SCENERY)
                .count();
            assert_eq!(landscape > 0, height == HEIGHT);
            assert!(mesh.vertex_count() < 230_000);
            if height == HEIGHT {
                assert!(mesh.door_panels.iter().any(|d| d.cell == COTTAGE_DOOR));
                assert!(solid[174 * WIDTH] && !solid[174 * WIDTH + 1]);
                assert!(mesh
                    .vertices
                    .chunks_exact(WORLD_VERTEX_STRIDE)
                    .filter(|v| v[0] == 1.
                        && (174.0..=175.0).contains(&v[1])
                        && v[5].abs() < 0.01
                        && v[3] > 0.9)
                    .all(|v| v[2] <= 0.96));
            }
        }
    }
}
