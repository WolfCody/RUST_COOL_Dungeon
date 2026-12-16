// SPDX-License-Identifier: GPL-3.0-or-later
//! One static draw for the isolated Red Moon courtyard. X/Y are ground axes.
use super::{append_quad, cross, subtract, WorldMesh, WorldMeshError, WORLD_VERTEX_STRIDE};

pub const WIDTH: usize = 32;
pub const HEIGHT: usize = 30;
pub const SPAWN: (usize, usize) = (15, 10);
const SKY: f32 = 0.66;
const EARTH: f32 = 0.67;
const RUIN: f32 = 0.68;
type Point = [f32; 3];

/// Angular black stone, never in walkable space. Coordinates describe the
/// widest foot; the broken shafts taper upward into the sky shell.
#[derive(Clone, Copy)]
struct Monolith {
    x: f32,
    y: f32,
    width: f32,
    depth: f32,
    height: f32,
}

const SENTINELS: [Monolith; 7] = [
    Monolith {
        x: -2.4,
        y: 31.,
        width: 6.3,
        depth: 5.0,
        height: 18.8,
    },
    Monolith {
        x: 4.6,
        y: 38.,
        width: 5.0,
        depth: 4.7,
        height: 14.5,
    },
    Monolith {
        x: 9.0,
        y: 29.,
        width: 6.7,
        depth: 5.7,
        height: 26.6,
    },
    Monolith {
        x: 28.9,
        y: 29.,
        width: 6.6,
        depth: 5.6,
        height: 28.0,
    },
    Monolith {
        x: 39.0,
        y: 41.,
        width: 6.8,
        depth: 6.4,
        height: 22.0,
    },
    Monolith {
        x: -6.7,
        y: 16.8,
        width: 7.0,
        depth: 5.8,
        height: 24.0,
    },
    Monolith {
        x: 31.2,
        y: 18.7,
        width: 7.2,
        depth: 5.3,
        height: 25.5,
    },
];
const BASALT: [f32; 4] = [0.025, 0.019, 0.023, RUIN];

pub fn collision_grid() -> Vec<bool> {
    (0..WIDTH * HEIGHT)
        .map(|i| {
            i % WIDTH == 0 || i % WIDTH == WIDTH - 1 || i / WIDTH == 0 || i / WIDTH == HEIGHT - 1
        })
        .collect()
}

fn quad(v: &mut Vec<f32>, p: [Point; 4], color: [f32; 4]) -> Result<(), WorldMeshError> {
    let n = cross(subtract(p[1], p[0]), subtract(p[3], p[0]));
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    append_quad(
        v,
        p,
        n.map(|x| x / len),
        color,
        [[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
    )
}

fn block(v: &mut Vec<f32>, lo: Point, hi: Point, color: [f32; 4]) -> Result<(), WorldMeshError> {
    let [x, y, z] = lo;
    let [a, b, c] = hi;
    let faces = [
        [[x, y, z], [a, y, z], [a, y, c], [x, y, c]],
        [[a, b, z], [x, b, z], [x, b, c], [a, b, c]],
        [[x, b, z], [x, y, z], [x, y, c], [x, b, c]],
        [[a, y, z], [a, b, z], [a, b, c], [a, y, c]],
        [[x, y, c], [a, y, c], [a, b, c], [x, b, c]],
    ];
    // The ruin material is unlit in GLES; bake subtle differences between
    // faces so depth and buttresses read even in the dark.
    for (p, shade) in faces.into_iter().zip([0.94, 0.74, 0.72, 1.10, 1.18]) {
        let [r, g, b, material] = color;
        quad(v, p, [r * shade, g * shade, b * shade, material])?;
    }
    Ok(())
}

/// One counterclockwise section of a beveled shaft, with its front set back
/// as it rises. At the crown each corner has a different fracture height.
fn shaft_section(p: Monolith, inset: f32, z: f32, crown: bool, shear: f32) -> [Point; 8] {
    let x = p.x + inset + shear;
    let y = p.y + inset;
    let a = p.x + p.width - inset + shear;
    let b = p.y + p.depth - inset;
    let bevel = 0.88;
    let xy = [
        [x + bevel, y],
        [a - bevel, y],
        [a, y + bevel],
        [a, b - bevel],
        [a - bevel, b],
        [x + bevel, b],
        [x, b - bevel],
        [x, y + bevel],
    ];
    std::array::from_fn(|i| {
        let [x, y] = xy[i];
        let chip = if crown {
            [0.9, 2.2, 0.5, 0., 0.8, 1.7, 0.6, 1.4][i]
        } else {
            0.
        };
        [x, y, z - chip]
    })
}

fn monolith(v: &mut Vec<f32>, p: Monolith, lean: f32) -> Result<(), WorldMeshError> {
    let base = shaft_section(p, 0., 0., false, 0.);
    let foot = shaft_section(p, 0.10, 1.25, false, 0.);
    let shaft = shaft_section(p, 0.31, 1.47, false, 0.);
    let top = shaft_section(p, 0.70, p.height, true, lean);
    for (lo, hi, band) in [
        (&base, &foot, 0.82),
        (&foot, &shaft, 1.2),
        (&shaft, &top, 1.),
    ] {
        for (i, face_shade) in [0.81, 1.36, 0.71, 1.09, 0.61, 0.85, 0.70, 1.20]
            .into_iter()
            .enumerate()
        {
            let j = (i + 1) % 8;
            let [r, g, b, a] = BASALT;
            let shade = face_shade * band;
            quad(
                v,
                [lo[i], lo[j], hi[j], hi[i]],
                [r * shade, g * shade, b * shade, a],
            )?;
        }
    }
    for [a, b, c, d] in [[0, 1, 2, 3], [0, 3, 4, 5], [0, 5, 6, 7]] {
        quad(
            v,
            [top[a], top[b], top[c], top[d]],
            [0.038, 0.027, 0.032, RUIN],
        )?;
    }
    Ok(())
}

fn arena_trace(v: &mut Vec<f32>) -> Result<(), WorldMeshError> {
    // Broken concentric seams are underfoot, not obstacles. The northern
    // opening and the empty center stay legible without adding a boss or UI.
    for (ring, radius, width) in [(0, 5.4, 0.10), (1, 6.4, 0.16)] {
        let sector = std::f32::consts::TAU / 24.;
        for i in 0..24 {
            if (i + ring * 3) % 7 < 2 {
                continue;
            }
            let a = (i as f32 + 0.16 * ring as f32) * sector;
            let b = a + sector * (if i % 5 == 0 { 0.36 } else { 0.92 });
            let point =
                |r: f32, angle: f32| [15.9 + r * angle.cos(), 18.9 + r * angle.sin(), 0.012];
            quad(
                v,
                [
                    point(radius, a),
                    point(radius + width, a),
                    point(radius + width, b),
                    point(radius, b),
                ],
                [0.081, 0.061, 0.068, EARTH],
            )?;
        }
    }
    Ok(())
}

fn branch(v: &mut Vec<f32>, a: Point, b: Point, at: f32, bt: f32) -> Result<(), WorldMeshError> {
    // Two crossed ribbons give the thin branches a silhouette from all sides.
    let c = [0.031, 0.021, 0.025, RUIN];
    for axis in 0..2 {
        let (mut l, mut r, mut s, mut t) = (a, a, b, b);
        l[axis] -= at;
        r[axis] += at;
        s[axis] += bt;
        t[axis] -= bt;
        quad(v, [l, r, s, t], c)?;
        quad(v, [r, l, t, s], c)?;
    }
    Ok(())
}

fn tree(v: &mut Vec<f32>, x: f32, y: f32, k: f32, sign: f32) -> Result<(), WorldMeshError> {
    let a = [x, y, 0.];
    let b = [x + 0.25 * k * sign, y, 2.0 * k];
    let c = [x + 0.62 * k * sign, y + 0.20 * k, 4.1 * k];
    branch(v, a, b, 0.18 * k, 0.12 * k)?;
    branch(v, b, c, 0.12 * k, 0.032 * k)?;
    for (root, dx, dy, dz) in [
        (b, -1.7, 0.4, 1.4),
        (b, 1.35, -0.8, 0.9),
        (c, -0.8, -0.28, 1.5),
        (c, 1.6, 0.3, 0.78),
    ] {
        let joint = [root[0] + dx * k * sign, root[1] + dy * k, root[2] + dz * k];
        branch(v, root, joint, 0.075 * k, 0.021 * k)?;
        for (fork, rev) in [(0.48, -1.), (0.75, 1.)] {
            let limb = std::array::from_fn(|i| root[i] + (joint[i] - root[i]) * fork);
            let end = [
                limb[0] + rev * k * sign * 0.83,
                limb[1] + (0.33 + rev * 0.12) * k,
                limb[2] + 0.91 * k,
            ];
            branch(v, limb, end, 0.028 * k, 0.009 * k)?;
            branch(
                v,
                end,
                [
                    end[0] + rev * 0.49 * k * sign,
                    end[1] - 0.4 * k,
                    end[2] + 0.48 * k,
                ],
                0.010 * k,
                0.010 * k,
            )?;
        }
    }
    Ok(())
}

pub fn build() -> Result<WorldMesh, WorldMeshError> {
    let mut v = Vec::with_capacity(4800 * WORLD_VERTEX_STRIDE);
    // Ground covers the entire visible horizon; the perimeter leads the eye
    // to real geometry at exactly the same cells that stop the controller.
    let (a, b, z) = (-22., 54., 39.);
    quad(
        &mut v,
        [[a, a, 0.], [b, a, 0.], [b, b, 0.], [a, b, 0.]],
        [0.15, 0.137, 0.151, EARTH],
    )?;
    for p in [
        [[b, b, 0.], [b, a, 0.], [b, a, z], [b, b, z]],
        [[a, a, 0.], [a, b, 0.], [a, b, z], [a, a, z]],
        [[b, a, 0.], [a, a, 0.], [a, a, z], [b, a, z]],
        [[a, b, 0.], [b, b, 0.], [b, b, z], [a, b, z]],
        [[a, b, z], [b, b, z], [b, a, z], [a, a, z]],
    ] {
        quad(&mut v, p, [0., 0., 0., SKY])?;
    }
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let wall = [0.096, 0.069, 0.076, RUIN];
    block(&mut v, [0., 0., 0.], [w, 1., 0.62], wall)?;
    block(&mut v, [0., h - 1., 0.], [w, h, 0.69], wall)?;
    block(&mut v, [0., 1., 0.], [1., h - 1., 0.60], wall)?;
    block(&mut v, [w - 1., 1., 0.], [w, h - 1., 0.60], wall)?;
    arena_trace(&mut v)?;
    for (i, pillar) in SENTINELS.into_iter().enumerate() {
        monolith(&mut v, pillar, if i % 2 == 0 { -0.38 } else { 0.42 })?;
    }
    // Ground-level ruins suggest depth without returning to a castle outline.
    for (x, y, width, top) in [
        (-4.0, 41.0, 4.9, 2.6),
        (9.5, 40.0, 4.1, 2.0),
        (15.7, 38.0, 3.5, 1.9),
        (22.8, 43.0, 3.6, 1.1),
        (33.8, 42.0, 4.1, 2.8),
    ] {
        block(
            &mut v,
            [x, y, 0.],
            [x + width, y + 1.85, top],
            [0.054, 0.035, 0.043, RUIN],
        )?;
    }
    for (x, y, k, s) in [
        (4., 33., 1.0, 1.),
        (10., 36., 1.13, -1.),
        (24., 34., 1.27, 1.),
        (29., 38., 1.22, -1.),
        (-3., 13., 0.9, 1.),
        (36., 18., 1.15, -1.),
        (21., -4., 1.0, 1.),
    ] {
        tree(&mut v, x, y, k, s)?;
    }
    Ok(WorldMesh {
        vertices: v,
        door_panels: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn monoliths_are_black_towering_and_outside_the_playable_court() {
        let front = (HEIGHT - 1) as f32;
        let right = (WIDTH - 1) as f32;
        for (i, p) in SENTINELS.into_iter().enumerate() {
            assert!((14. ..=28.).contains(&p.height));
            assert!(p.width >= 5. && p.depth >= 4.7);
            let mut vertices = Vec::new();
            monolith(&mut vertices, p, if i % 2 == 0 { -0.38 } else { 0.42 }).unwrap();
            let verts = vertices.chunks_exact(WORLD_VERTEX_STRIDE);
            assert!(verts
                .clone()
                .all(|v| v[0] <= 1. || v[0] >= right || v[1] >= front));
            assert!(verts
                .clone()
                .all(|v| v[8..11].iter().all(|&value| value < 0.05)));
            assert!(verts.clone().any(|v| v[2] == p.height));
            assert_eq!(verts.len(), 162);
        }
        // The moon direction in the court world shader is (+0.52, +1);
        // give the whole middle of its disc room between the nearest pair.
        let moon_x = SPAWN.0 as f32 + 0.5 + (front - SPAWN.1 as f32 - 0.5) * 0.52;
        assert!(moon_x - (SENTINELS[2].x + SENTINELS[2].width) > 8.);
        assert!(SENTINELS[3].x - moon_x > 3.5);
    }

    #[test]
    fn court_mesh_is_small_deterministic_and_sky_faces_inward() {
        let mesh = build().unwrap();
        assert_eq!(mesh, build().unwrap());
        assert!(mesh.vertex_count() < 6000 && mesh.door_panels.is_empty());
        assert_eq!(mesh.vertex_count() % 3, 0);
        assert!(mesh.vertices.iter().all(|v| v.is_finite()));
        let mut sky = 0;
        for v in mesh.vertices.chunks_exact(WORLD_VERTEX_STRIDE) {
            if v[11] == SKY {
                sky += 1;
                assert!((16. - v[0]) * v[3] + (15. - v[1]) * v[4] + (1. - v[2]) * v[5] > 0.);
            }
        }
        assert_eq!(sky, 30);
        let g = collision_grid();
        assert!(!g[SPAWN.1 * WIDTH + SPAWN.0]);
        assert_eq!(g.iter().filter(|&&s| s).count(), 2 * (WIDTH + HEIGHT) - 4);
    }
}
