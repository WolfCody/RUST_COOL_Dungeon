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

/// Each keep is on or beyond the existing solid perimeter; the larger
/// silhouettes do not take any walkable space from the court.
#[derive(Clone, Copy)]
struct Keep {
    x: f32,
    y: f32,
    width: f32,
    depth: f32,
    height: f32,
}

const KEEPS: [Keep; 5] = [
    Keep {
        x: -1.5,
        y: 29.,
        width: 4.8,
        depth: 4.2,
        height: 5.8,
    },
    Keep {
        x: 5.0,
        y: 31.,
        width: 4.1,
        depth: 3.1,
        height: 4.5,
    },
    Keep {
        x: 10.4,
        y: 29.,
        width: 4.3,
        depth: 3.8,
        height: 5.9,
    },
    Keep {
        x: 26.05,
        y: 29.,
        width: 4.4,
        depth: 4.0,
        height: 6.4,
    },
    Keep {
        x: 32.0,
        y: 30.,
        width: 4.8,
        depth: 4.6,
        height: 5.5,
    },
];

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

fn keep(v: &mut Vec<f32>, k: Keep, damaged_right: bool) -> Result<(), WorldMeshError> {
    let Keep {
        x,
        y,
        width: w,
        depth: d,
        height: top,
    } = k;
    let stone = [0.089, 0.056, 0.067, RUIN];
    let coping = [0.115, 0.073, 0.084, RUIN];
    let buttress = [0.071, 0.048, 0.057, RUIN];
    // Wide masonry foot, slightly recessed shaft and an overhanging crown.
    block(v, [x, y, 0.], [x + w, y + d, 0.96], buttress)?;
    block(
        v,
        [x + 0.18, y + 0.23, 0.96],
        [x + w - 0.15, y + d - 0.17, top],
        stone,
    )?;
    block(
        v,
        [x + 0.05, y + 0.12, top - 0.28],
        [x + w - 0.04, y + d - 0.08, top],
        coping,
    )?;
    for (offset, reach) in [(0.25, 0.60), (w - 0.88, 0.53)] {
        block(
            v,
            [x + offset, y + 0.02, 0.96],
            [x + offset + reach, y + 0.66, top * 0.73],
            buttress,
        )?;
    }
    // Uneven merlons, with one end more heavily collapsed.
    for (i, (offset, span, rise)) in [
        (0.20, 0.76, 0.66),
        (1.38, 0.66, 0.42),
        (w - 1.24, 0.96, 0.56),
    ]
    .into_iter()
    .enumerate()
    {
        let rise = if (i == 0 && !damaged_right) || (i == 2 && damaged_right) {
            rise * 0.34
        } else {
            rise
        };
        block(
            v,
            [x + offset, y + 0.21, top],
            [x + offset + span, y + 0.99, top + rise],
            stone,
        )?;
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
    let mut v = Vec::with_capacity(4200 * WORLD_VERTEX_STRIDE);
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
    // Lower curtain walls tie the nearer keeps together without closing
    // the broad dip in the skyline that frames the moon from the spawn.
    for (x, end, top) in [(2.8, 11.2, 2.3), (14.2, 26.8, 1.6), (29.8, 34.0, 2.2)] {
        block(&mut v, [x, h + 0.35, 0.], [end, h + 1.45, top], wall)?;
    }
    for (i, tower) in KEEPS.into_iter().enumerate() {
        keep(&mut v, tower, i % 2 == 0)?;
    }
    for (x, y, z) in [
        (0., 6., 3.2),
        (0., 17., 3.7),
        (w - 1., 9., 3.4),
        (w - 1., 21., 3.9),
    ] {
        let start = if x == 0. { -1.65 } else { x };
        block(&mut v, [start, y, 0.], [start + 2.65, y + 2.95, z], wall)?;
    }
    // Far silhouettes are broad, lower and offset behind the nearer wall.
    for (x, y, width, top) in [
        (-4.0, 41.0, 5.2, 5.8),
        (4.1, 43.0, 4.7, 5.2),
        (13.5, 46.0, 3.7, 4.3),
        (19.0, 48.0, 3.0, 2.5),
        (31.9, 44.0, 5.1, 5.6),
        (37.7, 41.5, 4.5, 4.1),
    ] {
        let shade = [0.050, 0.036, 0.045, RUIN];
        block(&mut v, [x, y, 0.], [x + width, y + 2.0, top], shade)?;
        block(
            &mut v,
            [x + width * 0.17, y + 0.07, top],
            [x + width * 0.58, y + 1.53, top + 0.45],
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
    fn keeps_frame_the_skyline_without_shrinking_the_court() {
        let front = (HEIGHT - 1) as f32;
        let mut interval = None;
        for tower in KEEPS {
            assert!(tower.y >= front);
            assert!(tower.width >= 4. && tower.depth >= 3. && tower.height >= 4.5);
            let mut vertices = Vec::new();
            keep(&mut vertices, tower, true).unwrap();
            assert!(vertices
                .chunks_exact(WORLD_VERTEX_STRIDE)
                .all(|v| v[1] >= front));
            assert!(vertices
                .chunks_exact(WORLD_VERTEX_STRIDE)
                .any(|v| v[2] > tower.height + 0.4));
            if let Some(previous_right) = interval {
                assert!(tower.x >= previous_right);
            }
            interval = Some(tower.x + tower.width);
        }
        // The one wide opening in the high skyline is just right of spawn.
        assert!(KEEPS[2].x + KEEPS[2].width < SPAWN.0 as f32);
        assert!(KEEPS[3].x - (KEEPS[2].x + KEEPS[2].width) > 8.);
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
