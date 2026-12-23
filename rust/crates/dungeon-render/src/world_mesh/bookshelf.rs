// SPDX-License-Identifier: GPL-3.0-or-later
//! Original low-poly campaign bookshelves. Terrain 27 and its collision
//! remain untouched; only the old opaque proxy box is replaced.
use super::{append_solid_box, WorldMeshError, PROP_MATERIAL};

// Front directions in clockwise order, starting with local +Y.
const DIRECTIONS: [(i32, i32); 4] = [(0, 1), (-1, 0), (0, -1), (1, 0)];

/// Prefer facing an accessible room, with a wall behind the shelf if possible.
/// Door states are equivalent so simply opening a nearby door cannot rotate it.
pub(super) fn front(
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    solid: &[bool],
    tiles: &[i32],
) -> usize {
    let open = |dx: i32, dy: i32| {
        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
        if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
            return false;
        }
        let i = ny as usize * width + nx as usize;
        matches!(tiles[i], 5 | 6) || (!solid[i] && tiles[i] != 0)
    };
    let mut best = 0;
    let mut score = 0;
    for (i, (dx, dy)) in DIRECTIONS.into_iter().enumerate() {
        // A walkable front matters more than the rear wall.
        let candidate = 2 * u8::from(open(dx, dy)) + u8::from(!open(-dx, -dy));
        if candidate > score {
            best = i;
            score = candidate;
        }
    }
    best
}

pub(super) fn append(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    front: usize,
) -> Result<(), WorldMeshError> {
    let timber = [0.27, 0.145, 0.070, PROP_MATERIAL];
    let dark = [0.13, 0.075, 0.038, PROP_MATERIAL];
    let books = [
        [0.36, 0.13, 0.08, PROP_MATERIAL],
        [0.14, 0.25, 0.19, PROP_MATERIAL],
        [0.34, 0.28, 0.15, PROP_MATERIAL],
        [0.19, 0.21, 0.31, PROP_MATERIAL],
    ];
    let rotate = |[u, v]: [f32; 2]| match front {
        1 => [1.0 - v, u],
        2 => [1.0 - u, 1.0 - v],
        3 => [v, 1.0 - u],
        _ => [u, v],
    };
    let mut part = |min: [f32; 3], max: [f32; 3], color| {
        let a = rotate([min[0], min[1]]);
        let b = rotate([max[0], max[1]]);
        append_solid_box(
            vertices,
            [
                x as f32 + a[0].min(b[0]),
                y as f32 + a[1].min(b[1]),
                floor + min[2],
            ],
            [
                x as f32 + a[0].max(b[0]),
                y as f32 + a[1].max(b[1]),
                floor + max[2],
            ],
            color,
        )
    };
    // Keep the previous proxy's .12 inset and 1.82 height in every direction.
    part([0.12, 0.12, 0.0], [0.20, 0.88, 1.82], timber)?;
    part([0.80, 0.12, 0.0], [0.88, 0.88, 1.82], timber)?;
    part([0.20, 0.12, 0.0], [0.80, 0.20, 1.82], dark)?;
    for z in [0.07, 0.91, 1.74] {
        part([0.20, 0.20, z], [0.80, 0.88, z + 0.08], timber)?;
    }
    // Six volumes, in deterministic variations independent of the game's RNG.
    let palette = (x.wrapping_mul(3) ^ y) & 3;
    for (row, z) in [0.15, 0.99].into_iter().enumerate() {
        for (i, (left, width, height)) in
            [(0.25, 0.16, 0.54), (0.425, 0.11, 0.63), (0.56, 0.18, 0.43)]
                .into_iter()
                .enumerate()
        {
            part(
                [left, 0.28, z],
                [left + width, 0.82, z + height],
                books[(palette + row + i) & 3],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_mesh::{cross, dot, subtract, WORLD_VERTEX_STRIDE as S};

    #[test]
    fn shelf_faces_accessible_cell_and_does_not_turn_when_door_opens() {
        for (i, (dx, dy)) in DIRECTIONS.into_iter().enumerate() {
            let mut solid = [true; 9];
            let mut tiles = [4; 9];
            tiles[4] = 27;
            let cell = ((1 + dy) * 3 + 1 + dx) as usize;
            tiles[cell] = 5;
            assert_eq!(front(3, 3, 1, 1, &solid, &tiles), i);
            solid[cell] = false;
            tiles[cell] = 6;
            assert_eq!(front(3, 3, 1, 1, &solid, &tiles), i);
        }
        assert_eq!(front(1, 1, 0, 0, &[true], &[27]), 0);
    }

    #[test]
    fn shelf_is_bounded_opaque_and_outward_facing_at_every_rotation() {
        for direction in 0..4 {
            let mut vertices = Vec::new();
            append(&mut vertices, 2, 3, 0.75, direction).unwrap();
            assert_eq!(vertices.len() / S, 12 * 36);
            for v in vertices.chunks_exact(S) {
                assert!((2.119..=2.881).contains(&v[0]));
                assert!((3.119..=3.881).contains(&v[1]));
                assert!((0.75..=2.571).contains(&v[2]));
                assert_eq!(v[11], PROP_MATERIAL);
            }
            for tri in vertices.chunks_exact(3 * S) {
                let p = |i| [tri[i * S], tri[i * S + 1], tri[i * S + 2]];
                let n = [tri[3], tri[4], tri[5]];
                assert!(dot(cross(subtract(p(1), p(0)), subtract(p(2), p(0))), n) > 0.0);
            }
        }
    }
}
