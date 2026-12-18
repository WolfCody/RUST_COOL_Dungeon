// SPDX-License-Identifier: GPL-3.0-or-later
//! Framed prints from the owner's gallery. One texture, one world mesh.
use super::{append_quad, append_solid_box, WorldMeshError, PROP_MATERIAL};
use dungeon_core::surface_town::WIDTH;

const PRINT: f32 = 0.71;
const ASPECT: [f32; 8] = [
    495. / 554.,
    2048. / 1780.,
    1.,
    546. / 593.,
    1.,
    1037. / 1280.,
    1200. / 675.,
    1311. / 1219.,
];

pub(super) fn hang(
    vertices: &mut Vec<f32>,
    floors: &[f32],
    solid: &[bool],
    walls: &[bool],
) -> Result<(), WorldMeshError> {
    // Cell, wall direction, print and long edge in metres.
    for (x, y, dx, dy, print, scale) in [
        (5, 3, 0, -1, 1, 1.24),   // outfitter
        (21, 4, 1, 0, 3, 0.94),   // library
        (4, 15, 0, 1, 7, 0.92),   // clinic
        (18, 12, 0, -1, 0, 1.02), // bar
        (16, 53, 0, -1, 4, 1.10), // guest room
        (20, 53, 0, -1, 3, 1.08),
        (16, 60, 0, 1, 6, 1.50), // landing
        (20, 60, 0, 1, 0, 1.18),
        (12, 78, 0, 1, 5, 1.43), // grocery
        (13, 76, 1, 0, 2, 0.91),
    ] {
        let cell = y as usize * WIDTH + x as usize;
        let wall = (y + dy) as usize * WIDTH + (x + dx) as usize;
        if solid.get(cell) != Some(&false)
            || walls.get(cell) != Some(&false)
            || walls.get(wall) != Some(&true)
        {
            continue;
        }
        let (dx, dy) = (dx as f32, dy as f32);
        let ratio = ASPECT[print];
        let w = 0.5 * scale * ratio.min(1.0);
        let h = 0.5 * scale / ratio.max(1.0);
        let point = |s: f32, t: f32, d: f32| {
            [
                x as f32 + 0.5 + dx * (0.5 - d) + dy * s,
                y as f32 + 0.5 + dy * (0.5 - d) - dx * s,
                floors[cell] + 1.57 + t,
            ]
        };
        for (margin, depth, color) in [
            (0.052, 0.039, [0.28, 0.135, 0.062, PROP_MATERIAL]),
            (0.016, 0.046, [0.73, 0.52, 0.24, PROP_MATERIAL]),
        ] {
            let a = point(-w - margin, -h - margin, 0.006);
            let b = point(w + margin, h + margin, depth);
            append_solid_box(
                vertices,
                std::array::from_fn(|i| a[i].min(b[i])),
                std::array::from_fn(|i| a[i].max(b[i])),
                color,
            )?;
        }
        // Sample texel centres. An observer facing the wall has right=(dy,-dx).
        let uv = |u: f32, v: f32| {
            [
                ((print % 4) as f32 * 256. + 0.5 + 255. * u) / 1024.,
                ((print / 4) as f32 * 256. + 0.5 + 255. * v) / 512.,
            ]
        };
        append_quad(
            vertices,
            [
                point(-w, h, 0.05),
                point(w, h, 0.05),
                point(w, -h, 0.05),
                point(-w, -h, 0.05),
            ],
            [-dx, -dy, 0.],
            [1., 1., 1., PRINT],
            [uv(0., 0.), uv(1., 0.), uv(1., 1.), uv(0., 1.)],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_mesh::{build_campaign_grid_mesh, WORLD_VERTEX_STRIDE};
    use dungeon_core::surface_town::{new_town, TownTiles, HEIGHT};

    #[test]
    fn all_prints_are_wall_mounted_and_surface_only() {
        let tiles = new_town(TownTiles {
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
        });
        let solid: Vec<_> = tiles
            .iter()
            .map(|t| matches!(t, 4 | 5 | 25 | 27 | 13))
            .collect();
        let area = tiles.len();
        let mut floors = vec![0.; area];
        for y in 52..=61 {
            floors[y * WIDTH + 13..=y * WIDTH + 23].fill(3.);
        }
        let ceilings: Vec<_> = floors.iter().map(|z| z + 2.8).collect();
        for depth in [0, 1] {
            let mesh = build_campaign_grid_mesh(
                WIDTH,
                HEIGHT,
                &solid,
                &tiles,
                &floors,
                &ceilings,
                &vec![None; area],
                depth,
            )
            .unwrap();
            let mut counts = [0; 8];
            for v in mesh
                .vertices
                .chunks_exact(WORLD_VERTEX_STRIDE)
                .filter(|v| v[11] == PRINT)
            {
                let col = (v[6] * 4.).floor() as usize;
                let row = (v[7] * 2.).floor() as usize;
                counts[row * 4 + col] += 1;
                assert!(v[6] > 0. && v[6] < 1. && v[7] > 0. && v[7] < 1.);
                let wall = (v[1] - v[4] * 0.1).floor() as usize * WIDTH
                    + (v[0] - v[3] * 0.1).floor() as usize;
                assert_eq!(tiles[wall], 4);
            }
            if depth == 0 {
                assert_eq!(counts, [12, 6, 6, 12, 6, 6, 6, 6]);
            } else {
                assert_eq!(counts, [0; 8]);
            }
        }
    }
}
