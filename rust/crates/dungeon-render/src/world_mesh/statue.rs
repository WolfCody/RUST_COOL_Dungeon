// SPDX-License-Identifier: GPL-3.0-or-later
//! Palace terrain statues. These are static scenery, never actor meshes.

use super::{append_profile, append_solid_box, ring, WorldMeshError, PROP_MATERIAL};

pub(super) fn append_dwarf(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
) -> Result<(), WorldMeshError> {
    let stone = [0.57, 0.51, 0.46, PROP_MATERIAL];
    let edge = [0.67, 0.61, 0.54, PROP_MATERIAL];
    let shadow = [0.45, 0.40, 0.36, PROP_MATERIAL];

    let mut part = |min: [f32; 3], max: [f32; 3], color| {
        let world = |p: [f32; 3]| [x as f32 + p[0], y as f32 + p[1], floor + p[2]];
        append_solid_box(vertices, world(min), world(max), color)
    };

    // Low plinth and broad-set boots, with space between the legs.
    part([0.16, 0.17, 0.0], [0.84, 0.83, 0.09], shadow)?;
    part([0.20, 0.21, 0.083], [0.80, 0.79, 0.15], edge)?;
    for left in [0.27, 0.54] {
        part([left, 0.37, 0.144], [left + 0.19, 0.69, 0.30], shadow)?;
        part([left + 0.017, 0.40, 0.29], [left + 0.17, 0.59, 0.58], stone)?;
    }

    // Cuirass, belt and folded arms. The pose reads from either side, not
    // just when viewed head-on like the original overhead tile graphic.
    part([0.28, 0.34, 0.54], [0.72, 0.635, 0.91], stone)?;
    part([0.275, 0.331, 0.56], [0.725, 0.651, 0.63], shadow)?;
    for left in [0.145, 0.681] {
        part([left, 0.382, 0.67], [left + 0.174, 0.615, 0.89], stone)?;
        part([left, 0.364, 0.815], [left + 0.174, 0.628, 0.93], edge)?;
    }
    part([0.215, 0.606, 0.69], [0.60, 0.718, 0.799], edge)?;
    part([0.422, 0.698, 0.725], [0.775, 0.789, 0.838], stone)?;

    // Face, carved beard and a separate angular helmet band.
    part([0.369, 0.42, 0.895], [0.631, 0.65, 1.115], stone)?;
    part([0.392, 0.59, 0.887], [0.608, 0.692, 0.968], edge)?;
    part([0.426, 0.601, 0.837], [0.574, 0.681, 0.893], edge)?;
    part([0.472, 0.629, 0.96], [0.528, 0.693, 1.044], stone)?;
    append_profile(
        vertices,
        x,
        y,
        floor,
        &[
            ring(1.045, 0.0, [0.45, 0.40, 0.36]),
            ring(1.045, 0.185, [0.48, 0.43, 0.38]),
            ring(1.11, 0.185, [0.62, 0.56, 0.50]),
            ring(1.225, 0.145, [0.68, 0.62, 0.56]),
            ring(1.265, 0.088, [0.72, 0.66, 0.59]),
            ring(1.265, 0.0, [0.72, 0.66, 0.59]),
        ],
        8,
    )
}

#[cfg(test)]
mod tests {
    use super::super::{
        build_campaign_grid_mesh, WorldMesh, PROP_MATERIAL, WORLD_VERTEX_STRIDE as S,
    };

    fn room(tile: i32, depth: i32, blocked: bool) -> WorldMesh {
        let mut tiles = [1; 9];
        let mut solid = [false; 9];
        tiles[4] = tile;
        solid[4] = blocked;
        build_campaign_grid_mesh(
            3, 3, &solid, &tiles, &[0.25; 9], &[3.0; 9], &[None; 9], depth,
        )
        .unwrap()
    }

    #[test]
    fn both_city_statue_tiles_have_a_sculpted_opaque_mesh() {
        for tile in [25, 26] {
            for depth in [16, 17, 20] {
                let mesh = room(tile, depth, true);
                let prop = |v: &&[f32]| v[11] == PROP_MATERIAL;
                let count = mesh.vertices.chunks_exact(S).filter(prop).count();
                assert!(count > 100 && count < 900);
                assert!(mesh.vertices.chunks_exact(S).filter(prop).all(|v| {
                    (1.0..2.0).contains(&v[0])
                        && (1.0..2.0).contains(&v[1])
                        && (0.25..=1.52).contains(&v[2])
                }));
                // Real Android upload path: valid atlas IDs must not replace
                // the statue's sculpted color with a wall/floor tile.
                let mut opaque_prop_count = 0;
                assert_eq!(
                    mesh.write_upload(3, &[2; 9], &[5; 9], |offset, packed| {
                        for (i, vertex) in packed.chunks_exact(S).enumerate() {
                            let raw = &mesh.vertices[offset + i * S..][..S];
                            if raw[11] == PROP_MATERIAL {
                                assert_eq!(&vertex[..11], &raw[..11]);
                                assert_eq!(vertex[11], 1.0);
                                opaque_prop_count += 1;
                            }
                        }
                        true
                    }),
                    Some(0)
                );
                assert_eq!(count, opaque_prop_count);
            }
        }
    }

    #[test]
    fn unblocked_tiles_and_other_regions_do_not_get_palace_statues() {
        assert_eq!(room(25, 17, false).vertices, room(1, 17, false).vertices);
        assert_eq!(room(25, 15, true).vertices, room(25, 21, true).vertices);
        assert_ne!(room(25, 17, true).vertices, room(25, 21, true).vertices);
    }
}
