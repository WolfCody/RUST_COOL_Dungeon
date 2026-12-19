// SPDX-License-Identifier: GPL-3.0-or-later
//! GuNTest. Collision, walkways and walls use the same half-open rectangles.
use super::{append_quad, WorldMesh, WorldMeshError};
pub const WIDTH: usize = 27;
pub const HEIGHT: usize = 26;
pub const SPAWN: (usize, usize) = (13, 2);
const WALLS: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [10, 1, 11, 8],
    [16, 1, 17, 8],
    [12, 9, 15, 10],
    [3, 7, 8, 8],
    [19, 7, 24, 8],
    [4, 3, 6, 4],
    [21, 3, 23, 4],
    [8, 11, 10, 14],
    [17, 11, 19, 14],
    [3, 12, 5, 13],
    [22, 12, 24, 13],
    [1, 16, 4, 17],
    [23, 16, 26, 17],
    [12, 15, 15, 18],
    [6, 18, 9, 19],
    [18, 18, 21, 19],
    [10, 19, 11, 21],
    [16, 19, 17, 21],
    [2, 21, 5, 22],
    [22, 21, 25, 22],
    [7, 22, 8, 25],
    [19, 22, 20, 25],
    [12, 20, 15, 21],
];
pub fn collision_grid() -> Vec<bool> {
    let mut grid = vec![false; WIDTH * HEIGHT];
    for &[x, y, r, b] in WALLS {
        for j in y..b {
            grid[j * WIDTH + x..j * WIDTH + r].fill(true)
        }
    }
    grid
}
type V = [f32; 3];
type C = [f32; 4];
type MeshResult = std::result::Result<(), WorldMeshError>;
const METAL: C = [0.17, 0.19, 0.21, 0.635];
const CEMENT: C = [0.39, 0.38, 0.37, 0.635];
const TAR: C = [0.065, 0.073, 0.079, 0.635];
const RED: C = [0.97, 0.045, 0.018, 0.641];
const TUBE: C = [0.77, 0.91, 1., 0.641];
fn quad(v: &mut Vec<f32>, p: [V; 4], n: V, c: C) -> MeshResult {
    append_quad(v, p, n, c, [[0., 0.], [1., 0.], [1., 1.], [0., 1.]])
}
fn block(v: &mut Vec<f32>, lo: V, hi: V, col: C) -> MeshResult {
    let [x, y, z] = lo;
    let [a, b, c] = hi;
    for (p, n) in [
        ([[x, y, z], [a, y, z], [a, y, c], [x, y, c]], [0., -1., 0.]),
        ([[x, b, z], [a, b, z], [a, b, c], [x, b, c]], [0., 1., 0.]),
        ([[x, y, z], [x, b, z], [x, b, c], [x, y, c]], [-1., 0., 0.]),
        ([[a, y, z], [a, b, z], [a, b, c], [a, y, c]], [1., 0., 0.]),
        ([[x, y, c], [a, y, c], [a, b, c], [x, b, c]], [0., 0., 1.]),
        ([[x, y, z], [a, y, z], [a, b, z], [x, b, z]], [0., 0., -1.]),
    ] {
        quad(v, p, n, col)?
    }
    Ok(())
}
// Original stencil in the owner's profile style. The wolf, eye and three
// claw marks are shallow geometry, so the camera can pass within centimetres.
fn stencil(v: &mut Vec<f32>) -> MeshResult {
    let ash = [0.68, 0.67, 0.64, 0.635];
    let paint = [0.75, 0.045, 0.032, 0.635];
    let mut tri = |a: [f32; 2], b: [f32; 2], c: [f32; 2], ink: C| {
        let p = |[u, w]: [f32; 2]| {
            [
                if ink == paint {
                    15.947
                } else if ink == TAR {
                    15.95
                } else {
                    15.953
                },
                6.83 - u * 0.86,
                0.47 + w * 0.86,
            ]
        };
        quad(v, [p(a), p(b), p(c), p(c)], [-1., 0., 0.], ink)
    };
    for [a, b, c] in [
        [[0., 1.3], [0.91, 1.98], [1.95, 1.91]],
        [[0., 1.3], [1.73, 1.86], [0.31, 1.18]],
        [[0.49, 1.6], [1.51, 2.35], [1.19, 1.65]],
        [[1.04, 1.69], [1.82, 2.79], [1.72, 1.52]],
        [[1.51, 1.77], [2.44, 2.62], [2.05, 1.37]],
        [[1.81, 2.08], [2.63, 1.35], [1.46, 1.18]],
        [[1.14, 1.84], [2.23, 1.61], [0.97, 0.2]],
        [[1.75, 1.68], [2.48, 1.20], [1.44, 0.0]],
        [[2.04, 1.46], [2.64, 0.94], [1.96, 0.31]],
        [[0.34, 1.06], [1.37, 1.38], [0.74, 0.78]],
        [[0.66, 1.22], [1.17, 1.31], [0.98, 0.99]],
    ] {
        tri(a, b, c, ash)?;
    }
    tri([0.45, 1.46], [1.29, 1.89], [0.92, 1.53], TAR)?;
    tri([0.68, 1.53], [1.07, 1.72], [0.96, 1.55], paint)?;
    for i in 0..3 {
        let x = 2.47 + i as f32 * 0.29;
        tri([x, 1.18], [x + 0.35, 2.02], [x + 1., 2.69], paint)?;
    }
    for [x, y, u, w] in [
        [2.7, 0.2, 2.7, 1.06],
        [2.7, 1.06, 3.1, 0.71],
        [3.1, 0.71, 2.7, 0.2],
        [3.23, 1., 3.68, 1.],
        [3.68, 1., 3.22, 0.23],
        [3.22, 0.23, 3.7, 0.23],
        [3.9, 0.21, 3.94, 1.],
        [3.84, 1., 4.33, 1.],
        [3.82, 0.63, 4.19, 0.63],
        [3.87, 0.25, 4.29, 0.25],
        [4.47, 0.2, 4.48, 1.07],
        [4.48, 0.61, 4.96, 1.07],
        [4.46, 0.66, 4.92, 0.15],
    ] {
        let dx = (y - w) * 0.115;
        let dy = (u - x) * 0.115;
        tri([x, y], [u, w], [x + dx, y + dy], ash)?;
        tri([x + dx, y + dy], [u, w], [u + dx, w + dy], ash)?;
    }
    Ok(())
}

pub fn build() -> std::result::Result<WorldMesh, WorldMeshError> {
    let mut v = Vec::with_capacity(320000);
    block(
        &mut v,
        [0., 0., -0.1],
        [27., 26., 0.],
        [0.32, 0.33, 0.335, 0.635],
    )?;
    block(&mut v, [0., 0., 3.45], [27., 26., 3.55], METAL)?;
    for &[a, b, c, d] in WALLS {
        let (x, y, r, t) = (a as f32, b as f32, c as f32, d as f32);
        block(&mut v, [x, y, 0.], [r, t, 3.45], CEMENT)?;
        block(
            &mut v,
            [x - 0.018, y - 0.018, 0.],
            [r + 0.018, t + 0.018, 0.22],
            TAR,
        )?;
        block(
            &mut v,
            [x - 0.02, y - 0.02, 2.89],
            [r + 0.02, t + 0.02, 2.94],
            METAL,
        )?;
        for (u, w) in [(x, y), (r, t), (x, t), (r, y)] {
            block(
                &mut v,
                [u - 0.055, w - 0.055, 0.],
                [u + 0.055, w + 0.055, 3.44],
                METAL,
            )?;
            block(
                &mut v,
                [u - 0.057, w - 0.057, 0.59],
                [u + 0.057, w + 0.057, 0.68],
                [0.56, 0.29, 0.095, 0.635],
            )?;
        }
    }
    block(&mut v, [15.965, 2.16, 0.26], [16., 7.48, 2.92], TAR)?;
    stencil(&mut v)?;
    for x in [4.5, 13.5, 22.5] {
        for dx in [-1.47, -1.29, 1.53] {
            block(
                &mut v,
                [x + dx, 1., 3.145],
                [x + dx + 0.103, 25., 3.26],
                TAR,
            )?;
        }
        for y in [4., 8., 12., 16., 20., 24.] {
            block(
                &mut v,
                [x - 4.5, y - 0.08, 3.29],
                [x + 4.5, y + 0.08, 3.45],
                TAR,
            )?;
            block(
                &mut v,
                [x - 0.91, y - 0.22, 3.145],
                [x + 0.91, y + 0.22, 3.3],
                METAL,
            )?;
            let tube = if y % 8. == 0. { RED } else { TUBE };
            for dy in [-0.14, 0.054] {
                block(
                    &mut v,
                    [x - 0.78, y + dy, 3.105],
                    [x + 0.78, y + dy + 0.074, 3.145],
                    tube,
                )?;
            }
        }
        for y in [1.025, 24.975] {
            let front = if y < 2. { 1. } else { -1. };
            for dx in [-0.57, 0.57] {
                let u = x + dx;
                block(
                    &mut v,
                    [u - 0.55, y - 0.024, 0.],
                    [u + 0.55, y + 0.024, 2.47],
                    TAR,
                )?;
                let f = y + front * 0.048;
                block(
                    &mut v,
                    [u - 0.22, f - 0.02, 1.36],
                    [u + 0.22, f + 0.02, 1.99],
                    [0.31, 0.43, 0.49, 0.641],
                )?;
                for h in 0..4 {
                    let z = 1.4 + h as f32 * 0.163;
                    block(
                        &mut v,
                        [u - 0.24, f - 0.03, z],
                        [u + 0.24, f + 0.03, z + 0.021],
                        METAL,
                    )?;
                }
            }
            block(
                &mut v,
                [x - 0.4, y - 0.06, 2.57],
                [x + 0.4, y + 0.06, 2.69],
                RED,
            )?;
        }
    }
    let grid = collision_grid();
    for i in 0..370 {
        let x = (i * 197 % 2461) as f32 * 0.01 + 1.12;
        let y = (i * 443 % 2333) as f32 * 0.01 + 1.11;
        if grid[y as usize * WIDTH + x as usize] {
            continue;
        }
        let s = 0.024 + (i % 6) as f32 * 0.012;
        block(
            &mut v,
            [x, y, 0.],
            [x + s * 1.5, y + s, 0.012 + 0.4 * s],
            if i % 3 == 0 { METAL } else { CEMENT },
        )?;
    }
    Ok(WorldMesh {
        vertices: v,
        door_panels: Vec::new(),
    })
}
