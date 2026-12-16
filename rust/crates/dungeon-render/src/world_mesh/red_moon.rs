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
    for p in [
        [[x, y, z], [a, y, z], [a, y, c], [x, y, c]],
        [[a, b, z], [x, b, z], [x, b, c], [a, b, c]],
        [[x, b, z], [x, y, z], [x, y, c], [x, b, c]],
        [[a, y, z], [a, b, z], [a, b, c], [a, y, c]],
        [[x, y, c], [a, y, c], [a, b, c], [x, b, c]],
    ] {
        quad(v, p, color)?;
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
    let mut v = Vec::with_capacity(2300 * WORLD_VERTEX_STRIDE);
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
    for (i, x, y) in [
        (0, 2., h - 1.),
        (1, 6., h - 1.),
        (2, 12., h - 1.),
        (3, 21., h - 1.),
        (4, 25., h - 1.),
        (5, 29., h - 1.),
        (6, 0., 5.),
        (7, 0., 16.),
        (8, w - 1., 7.),
        (9, w - 1., 20.),
        (10, 9., 0.),
        (11, 23., 0.),
    ] {
        let top = 2.15 + ((i * 7) % 5) as f32 * 0.40;
        let stone = [0.060 + (i % 3) as f32 * 0.010, 0.044, 0.052, RUIN];
        block(&mut v, [x, y, 0.], [x + 1., y + 1., top], stone)?;
        block(
            &mut v,
            [x + 0.12, y + 0.03, top],
            [x + 0.39, y + 0.90, top + 0.28],
            stone,
        )?;
        block(
            &mut v,
            [x + 0.65, y + 0.19, top],
            [x + 0.88, y + 0.96, top + 0.16],
            stone,
        )?;
    }
    // Offset the distant ruins so the horizon reads as staggered walls
    // and broken towers rather than a row of identical silhouettes.
    for (x, y, width, top) in [
        (-2.4, 39.5, 2.1, 3.3),
        (3.0, 42.0, 1.2, 2.5),
        (8.4, 44.0, 1.8, 3.1),
        (17.8, 47.0, 1.3, 1.8),
        (22.8, 45.0, 0.8, 2.6),
        (33.0, 41.5, 1.9, 3.5),
        (37.2, 38.8, 1.4, 2.4),
    ] {
        let shade = [0.049, 0.033, 0.041, RUIN];
        block(&mut v, [x, y, 0.], [x + width, y + 0.75, top], shade)?;
        block(
            &mut v,
            [x + width * 0.2, y, top],
            [x + width * 0.55, y + 0.6, top + 0.22],
            shade,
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
