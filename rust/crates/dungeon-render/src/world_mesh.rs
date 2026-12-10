// SPDX-License-Identifier: GPL-3.0-or-later
//! Static low-poly 3D geometry generated from a tile-grid floor.
//!
//! Coordinates use X/Y for the dungeon plane and +Z for height. The output is
//! a triangle list ready for a GLES vertex buffer: position(3), normal(3),
//! tiled UV(2), and linear RGBA(4). Gameplay collision remains in dungeon-fps;
//! this module only converts an immutable level snapshot into render geometry.

pub const WORLD_VERTEX_STRIDE: usize = 12;
pub const MAX_WORLD_VERTICES: usize = 500_000;

const DEFAULT_STONE: [f32; 4] = [0.24, 0.25, 0.26, 1.0];
const FLOOR_STONE: [f32; 4] = [0.105, 0.112, 0.12, 1.0];
const CEILING_STONE: [f32; 4] = [0.075, 0.080, 0.087, 1.0];

#[derive(Debug, Clone, PartialEq)]
pub struct WorldMesh {
    /// Interleaved triangle-list vertices using WORLD_VERTEX_STRIDE floats.
    pub vertices: Vec<f32>,
}

impl WorldMesh {
    pub fn vertex_count(&self) -> usize {
        self.vertices.len() / WORLD_VERTEX_STRIDE
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldMeshError {
    EmptyMap,
    DimensionsTooLarge,
    CellCountMismatch,
    NonFiniteHeight,
    InvalidHeightRange,
    VertexLimitExceeded,
}

impl core::fmt::Display for WorldMeshError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyMap => f.write_str("world mesh map dimensions must be non-zero"),
            Self::DimensionsTooLarge => f.write_str("world mesh dimensions overflow"),
            Self::CellCountMismatch => f.write_str("world mesh cell arrays have different lengths"),
            Self::NonFiniteHeight => f.write_str("world mesh contains a non-finite height"),
            Self::InvalidHeightRange => {
                f.write_str("every open tile needs ceiling height above floor height")
            }
            Self::VertexLimitExceeded => {
                f.write_str("world mesh exceeds the configured vertex budget")
            }
        }
    }
}

impl std::error::Error for WorldMeshError {}

/// Build floors, ceilings, boundary walls and vertical step/ceiling transitions.
///
/// Heights are world-space units per cell; callers may supply non-uniform
/// values for pits, stairs and rooms with different ceiling levels. The
/// current Android bridge seeds them with floor=0 and ceiling=2.8 until the
/// level format exposes explicit elevation metadata.
pub fn build_grid_mesh(
    width: usize,
    height: usize,
    solid: &[bool],
    tile_types: &[i32],
    floor_heights: &[f32],
    ceiling_heights: &[f32],
) -> Result<WorldMesh, WorldMeshError> {
    if width == 0 || height == 0 {
        return Err(WorldMeshError::EmptyMap);
    }
    let area = width
        .checked_mul(height)
        .ok_or(WorldMeshError::DimensionsTooLarge)?;
    if width > i32::MAX as usize || height > i32::MAX as usize {
        return Err(WorldMeshError::DimensionsTooLarge);
    }
    if solid.len() != area
        || tile_types.len() != area
        || floor_heights.len() != area
        || ceiling_heights.len() != area
    {
        return Err(WorldMeshError::CellCountMismatch);
    }

    for index in 0..area {
        if !floor_heights[index].is_finite() || !ceiling_heights[index].is_finite() {
            return Err(WorldMeshError::NonFiniteHeight);
        }
        if !solid[index] && ceiling_heights[index] <= floor_heights[index] + 0.05 {
            return Err(WorldMeshError::InvalidHeightRange);
        }
    }

    // Door cells are apertures with their own frame/leaf geometry, not
    // opaque masonry. Their gameplay collision remains controlled separately
    // by the original solid[] snapshot.
    let full_walls = (0..area)
        .map(|index| {
            solid[index]
                && is_full_height_wall(tile_types[index])
                && !is_door_tile(tile_types[index])
        })
        .collect::<Vec<_>>();
    let pits = tile_types.iter().map(|tile| *tile == 0).collect::<Vec<_>>();
    let mut vertices = Vec::with_capacity(area.min(8_192) * 24 * WORLD_VERTEX_STRIDE);
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            if full_walls[index] {
                continue;
            }

            let tile = tile_types[index];
            let floor = floor_heights[index];
            let ceiling = ceiling_heights[index];
            let ceiling_tint = ceiling_color(tile);
            let surface_tint = floor_color(tile);

            // A chasm retains the room ceiling but has no walkable floor.
            // Its dark lower basin and vertical sides make the opening visible.
            if pits[index] {
                append_ceiling(&mut vertices, x, y, ceiling, ceiling_tint)?;
                append_pit_volume(&mut vertices, x, y, floor, tile)?;
                continue;
            }

            append_floor(&mut vertices, x, y, floor, surface_tint)?;
            append_floor_detail(&mut vertices, x, y, floor, tile)?;
            append_ceiling(&mut vertices, x, y, ceiling, ceiling_tint)?;

            if is_door_tile(tile) {
                let span_along_x = door_span_along_x(
                    width,
                    height,
                    &full_walls,
                    x,
                    y,
                );
                append_door_geometry(
                    &mut vertices,
                    x,
                    y,
                    floor,
                    ceiling,
                    tile,
                    span_along_x,
                )?;
            }

            // Legacy Level.solid includes furniture and obstacles. Doors have
            // their own aperture/frame assembly above and must not become a
            // second solid prop that hides their visible leaf.
            if (solid[index] && !is_door_tile(tile)) || matches!(tile, 11 | 24) {
                append_obstacle_box(&mut vertices, x, y, floor, prop_height(tile), tile)?;
            }

            let material = wall_color(tile);
            append_edge(
                &mut vertices,
                width,
                height,
                &full_walls,
                x,
                y,
                floor,
                ceiling,
                -1,
                0,
                material,
            )?;
            append_edge(
                &mut vertices,
                width,
                height,
                &full_walls,
                x,
                y,
                floor,
                ceiling,
                1,
                0,
                material,
            )?;
            append_edge(
                &mut vertices,
                width,
                height,
                &full_walls,
                x,
                y,
                floor,
                ceiling,
                0,
                -1,
                material,
            )?;
            append_edge(
                &mut vertices,
                width,
                height,
                &full_walls,
                x,
                y,
                floor,
                ceiling,
                0,
                1,
                material,
            )?;

            // Emit height transitions only between open floor cells. Solid
            // props and pits own their geometry and must not gain full walls.
            for (dx, dy) in [(-1_i32, 0_i32), (1, 0), (0, -1), (0, 1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                    continue;
                }
                let neighbour = ny as usize * width + nx as usize;
                if full_walls[neighbour] || solid[neighbour] || pits[neighbour] {
                    continue;
                }

                let neighbour_floor = floor_heights[neighbour];
                let neighbour_ceiling = ceiling_heights[neighbour];
                let face_normal = [-(dx as f32), -(dy as f32), 0.0];
                if neighbour_floor > floor + 0.001 {
                    append_wall_segment(
                        &mut vertices,
                        x,
                        y,
                        dx,
                        dy,
                        floor,
                        neighbour_floor,
                        face_normal,
                        material,
                    )?;
                }
                if neighbour_ceiling < ceiling - 0.001 {
                    append_wall_segment(
                        &mut vertices,
                        x,
                        y,
                        dx,
                        dy,
                        neighbour_ceiling,
                        ceiling,
                        face_normal,
                        ceiling_tint,
                    )?;
                }
            }
        }
    }

    Ok(WorldMesh { vertices })
}

fn is_door_tile(tile: i32) -> bool {
    // Shattered Pixel Dungeon Terrain IDs. Secret doors (16) deliberately
    // remain indistinguishable from masonry until their original discovery
    // callback changes the terrain ID.
    matches!(tile, 5 | 6 | 10 | 21 | 31 | 38)
}

fn is_full_height_wall(tile: i32) -> bool {
    // The secret door (16) and locked exit (21) are still wall-like at the
    // collision layer; the locked exit receives a visible door assembly.
    matches!(tile, 4 | 12 | 16)
}

fn door_neighbour_is_wall(
    width: usize,
    height: usize,
    full_walls: &[bool],
    x: usize,
    y: usize,
    dx: isize,
    dy: isize,
) -> bool {
    let nx = x as isize + dx;
    let ny = y as isize + dy;
    if nx < 0 || ny < 0 || nx >= width as isize || ny >= height as isize {
        return true;
    }
    full_walls[ny as usize * width + nx as usize]
}

/// Infer the doorway plane from its neighbouring masonry. A horizontal
/// corridor (open east/west, walls north/south) uses a Y-directed leaf; a
/// vertical corridor uses an X-directed leaf. Ambiguous intersections use
/// the east/west wall pair as the stable tie-breaker.
fn door_span_along_x(
    width: usize,
    height: usize,
    full_walls: &[bool],
    x: usize,
    y: usize,
) -> bool {
    let west = door_neighbour_is_wall(width, height, full_walls, x, y, -1, 0);
    let east = door_neighbour_is_wall(width, height, full_walls, x, y, 1, 0);
    let north = door_neighbour_is_wall(width, height, full_walls, x, y, 0, -1);
    let south = door_neighbour_is_wall(width, height, full_walls, x, y, 0, 1);
    let horizontal_corridor = !west && !east;
    let vertical_corridor = !north && !south;

    if horizontal_corridor && !vertical_corridor {
        false
    } else if vertical_corridor && !horizontal_corridor {
        true
    } else {
        west && east
    }
}

fn append_box_prism(
    vertices: &mut Vec<f32>,
    min: [f32; 3],
    max: [f32; 3],
    color: [f32; 4],
) -> Result<(), WorldMeshError> {
    if (0..3).any(|axis| !min[axis].is_finite() || !max[axis].is_finite()
        || max[axis] <= min[axis]) {
        return Ok(());
    }
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    append_quad(
        vertices,
        [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        [0.0, 0.0, 1.0],
        color,
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    )?;
    append_quad(
        vertices,
        [[x0, y1, z0], [x1, y1, z0], [x1, y0, z0], [x0, y0, z0]],
        [0.0, 0.0, -1.0],
        color,
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    )?;
    append_quad(
        vertices,
        [[x0, y0, z0], [x0, y0, z1], [x1, y0, z1], [x1, y0, z0]],
        [0.0, -1.0, 0.0],
        color,
        [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
    )?;
    append_quad(
        vertices,
        [[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]],
        [1.0, 0.0, 0.0],
        color,
        [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
    )?;
    append_quad(
        vertices,
        [[x1, y1, z0], [x1, y1, z1], [x0, y1, z1], [x0, y1, z0]],
        [0.0, 1.0, 0.0],
        color,
        [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
    )?;
    append_quad(
        vertices,
        [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]],
        [-1.0, 0.0, 0.0],
        color,
        [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
    )
}

/// Add a visible doorway assembly while preserving the source terrain ID.
/// The original solid/collision mask remains authoritative for whether the
/// player can pass through the opening.
fn append_door_geometry(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    ceiling: f32,
    tile: i32,
    span_along_x: bool,
) -> Result<(), WorldMeshError> {
    let x0 = x as f32;
    let y0 = y as f32;
    let opening_bottom = floor + 0.055;
    let opening_top = ceiling - 0.11;
    let frame = [0.115, 0.080, 0.052, 1.0];
    let wood = [0.245, 0.125, 0.068, 1.0];
    let dark_wood = [0.105, 0.064, 0.041, 1.0];
    let brass = [0.46, 0.32, 0.12, 1.0];
    let locked = matches!(tile, 10 | 21 | 31 | 38);
    let leaf = match tile {
        31 => [0.075, 0.24, 0.29, 1.0],
        10 | 21 | 38 => [0.12, 0.13, 0.14, 1.0],
        _ => wood,
    };
    let frame_color = if tile == 31 {
        [0.105, 0.19, 0.22, 1.0]
    } else {
        frame
    };

    if span_along_x {
        // The closed leaf spans the X axis. Its hinge is on the low-X jamb.
        append_box_prism(
            vertices,
            [x0 + 0.105, y0 + 0.425, floor],
            [x0 + 0.185, y0 + 0.575, opening_top + 0.055],
            frame_color,
        )?;
        append_box_prism(
            vertices,
            [x0 + 0.815, y0 + 0.425, floor],
            [x0 + 0.895, y0 + 0.575, opening_top + 0.055],
            frame_color,
        )?;
        append_box_prism(
            vertices,
            [x0 + 0.185, y0 + 0.425, opening_top],
            [x0 + 0.815, y0 + 0.575, ceiling - 0.025],
            frame_color,
        )?;

        if tile == 6 {
            // Open leaf rotated 90 degrees against the low-X jamb.
            append_box_prism(
                vertices,
                [x0 + 0.135, y0 + 0.495, opening_bottom],
                [x0 + 0.205, y0 + 0.865, opening_top],
                leaf,
            )?;
            append_box_prism(
                vertices,
                [x0 + 0.185, y0 + 0.515, opening_bottom + 0.10],
                [x0 + 0.212, y0 + 0.535, opening_top - 0.10],
                dark_wood,
            )?;
        } else {
            append_box_prism(
                vertices,
                [x0 + 0.185, y0 + 0.462, opening_bottom],
                [x0 + 0.815, y0 + 0.538, opening_top],
                leaf,
            )?;
            if locked {
                append_box_prism(
                    vertices,
                    [x0 + 0.24, y0 + 0.448, floor + 0.72],
                    [x0 + 0.76, y0 + 0.552, floor + 0.82],
                    dark_wood,
                )?;
            } else {
                append_box_prism(
                    vertices,
                    [x0 + 0.69, y0 + 0.435, floor + 0.90],
                    [x0 + 0.735, y0 + 0.565, floor + 1.02],
                    brass,
                )?;
            }
        }
    } else {
        // The closed leaf spans the Y axis; the opening plane is X = center.
        append_box_prism(
            vertices,
            [x0 + 0.425, y0 + 0.105, floor],
            [x0 + 0.575, y0 + 0.185, opening_top + 0.055],
            frame_color,
        )?;
        append_box_prism(
            vertices,
            [x0 + 0.425, y0 + 0.815, floor],
            [x0 + 0.575, y0 + 0.895, opening_top + 0.055],
            frame_color,
        )?;
        append_box_prism(
            vertices,
            [x0 + 0.425, y0 + 0.185, opening_top],
            [x0 + 0.575, y0 + 0.815, ceiling - 0.025],
            frame_color,
        )?;

        if tile == 6 {
            // Open leaf folded back along the positive-X side of the frame.
            append_box_prism(
                vertices,
                [x0 + 0.495, y0 + 0.135, opening_bottom],
                [x0 + 0.865, y0 + 0.205, opening_top],
                leaf,
            )?;
            append_box_prism(
                vertices,
                [x0 + 0.515, y0 + 0.185, opening_bottom + 0.10],
                [x0 + 0.535, y0 + 0.212, opening_top - 0.10],
                dark_wood,
            )?;
        } else {
            append_box_prism(
                vertices,
                [x0 + 0.462, y0 + 0.185, opening_bottom],
                [x0 + 0.538, y0 + 0.815, opening_top],
                leaf,
            )?;
            if locked {
                append_box_prism(
                    vertices,
                    [x0 + 0.448, y0 + 0.24, floor + 0.72],
                    [x0 + 0.552, y0 + 0.76, floor + 0.82],
                    dark_wood,
                )?;
            } else {
                append_box_prism(
                    vertices,
                    [x0 + 0.435, y0 + 0.69, floor + 0.90],
                    [x0 + 0.565, y0 + 0.735, floor + 1.02],
                    brass,
                )?;
            }
        }
    }
    Ok(())
}

fn prop_height(tile: i32) -> f32 {
    match tile {
        11 => 0.52,                // pedestal
        13 => 0.88,                // barricade
        24 => 0.62,                // well
        27 => 1.82,                // bookshelf
        23 | 39 => 0.95,           // custom solid decoration
        25 | 26 | 33 | 34 => 1.35, // statues and region decorations
        28 => 0.92,                // alchemy station
        35 => 1.22,                // mine crystal
        36 => 0.78,                // mine boulder
        _ => 0.72,
    }
}

/// Add small, static terrain details without changing the source tile grid.
/// These are deliberately low-poly overlays: the original tile ID remains the
/// authoritative source for collision, traps and gameplay interactions.
fn append_floor_detail(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    tile: i32,
) -> Result<(), WorldMeshError> {
    let x0 = x as f32;
    let y0 = y as f32;
    let center_x = x0 + 0.5;
    let center_y = y0 + 0.5;
    let decal_z = floor + 0.012;
    let color = match tile {
        2 | 15 | 30 => [0.12, 0.20, 0.095, 1.0], // grass / tall / furrowed grass
        9 => [0.34, 0.12, 0.035, 1.0],           // embers
        17 | 18 => [0.30, 0.075, 0.045, 1.0],    // hidden / active trap
        19 => [0.16, 0.12, 0.085, 1.0],          // inactive trap
        29 => [0.055, 0.15, 0.19, 1.0],          // water
        7 | 37 => [0.20, 0.25, 0.17, 1.0],       // entrance
        8 | 22 => [0.24, 0.20, 0.12, 1.0],       // exit
        11 => [0.23, 0.20, 0.15, 1.0],           // pedestal
        24 => [0.025, 0.035, 0.04, 1.0],         // well opening
        _ => return Ok(()),
    };

    let half = match tile {
        9 | 17..=19 => 0.22,
        29 | 24 => 0.38,
        7 | 8 | 11 | 22 | 37 => 0.30,
        _ => 0.42,
    };
    append_quad(
        vertices,
        [
            [center_x - half, center_y - half, decal_z],
            [center_x + half, center_y - half, decal_z],
            [center_x + half, center_y + half, decal_z],
            [center_x - half, center_y + half, decal_z],
        ],
        [0.0, 0.0, 1.0],
        color,
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    )
}

fn append_floor(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    height: f32,
    color: [f32; 4],
) -> Result<(), WorldMeshError> {
    let x0 = x as f32;
    let y0 = y as f32;
    append_quad(
        vertices,
        [
            [x0, y0, height],
            [x0 + 1.0, y0, height],
            [x0 + 1.0, y0 + 1.0, height],
            [x0, y0 + 1.0, height],
        ],
        [0.0, 0.0, 1.0],
        color,
        [
            [x0, y0],
            [x0 + 1.0, y0],
            [x0 + 1.0, y0 + 1.0],
            [x0, y0 + 1.0],
        ],
    )
}

fn append_ceiling(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    height: f32,
    color: [f32; 4],
) -> Result<(), WorldMeshError> {
    let x0 = x as f32;
    let y0 = y as f32;
    append_quad(
        vertices,
        [
            [x0, y0, height],
            [x0 + 1.0, y0, height],
            [x0 + 1.0, y0 + 1.0, height],
            [x0, y0 + 1.0, height],
        ],
        [0.0, 0.0, -1.0],
        color,
        [
            [x0, y0],
            [x0 + 1.0, y0],
            [x0 + 1.0, y0 + 1.0],
            [x0, y0 + 1.0],
        ],
    )
}

fn append_pit_volume(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    rim: f32,
    tile: i32,
) -> Result<(), WorldMeshError> {
    const PIT_DEPTH: f32 = 3.5;
    let bottom = rim - PIT_DEPTH;
    let x0 = x as f32;
    let y0 = y as f32;
    let dark = if tile == 0 {
        [0.010, 0.015, 0.018, 1.0]
    } else {
        [0.016, 0.020, 0.022, 1.0]
    };
    append_quad(
        vertices,
        [
            [x0, y0, bottom],
            [x0 + 1.0, y0, bottom],
            [x0 + 1.0, y0 + 1.0, bottom],
            [x0, y0 + 1.0, bottom],
        ],
        [0.0, 0.0, 1.0],
        dark,
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    )?;
    for (dx, dy) in [(-1_i32, 0_i32), (1, 0), (0, -1), (0, 1)] {
        append_wall_segment(
            vertices,
            x,
            y,
            dx,
            dy,
            bottom,
            rim,
            [-(dx as f32), -(dy as f32), 0.0],
            [0.028, 0.032, 0.034, 1.0],
        )?;
    }
    Ok(())
}

fn append_obstacle_box(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    height: f32,
    tile: i32,
) -> Result<(), WorldMeshError> {
    let inset = match tile {
        27 => 0.12,
        13 => 0.08,
        35 | 36 => 0.20,
        _ => 0.18,
    };
    let x0 = x as f32 + inset;
    let x1 = x as f32 + 1.0 - inset;
    let y0 = y as f32 + inset;
    let y1 = y as f32 + 1.0 - inset;
    let top = floor + height;
    let color = prop_color(tile);
    let top_color = [
        (color[0] * 1.14).min(1.0),
        (color[1] * 1.14).min(1.0),
        (color[2] * 1.14).min(1.0),
        1.0,
    ];

    append_quad(
        vertices,
        [[x0, y0, top], [x1, y0, top], [x1, y1, top], [x0, y1, top]],
        [0.0, 0.0, 1.0],
        top_color,
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    )?;
    append_quad(
        vertices,
        [
            [x0, y0, floor],
            [x0, y0, top],
            [x1, y0, top],
            [x1, y0, floor],
        ],
        [0.0, -1.0, 0.0],
        color,
        [[0.0, 0.0], [0.0, height], [1.0, height], [1.0, 0.0]],
    )?;
    append_quad(
        vertices,
        [
            [x1, y0, floor],
            [x1, y0, top],
            [x1, y1, top],
            [x1, y1, floor],
        ],
        [1.0, 0.0, 0.0],
        color,
        [[0.0, 0.0], [0.0, height], [1.0, height], [1.0, 0.0]],
    )?;
    append_quad(
        vertices,
        [
            [x1, y1, floor],
            [x1, y1, top],
            [x0, y1, top],
            [x0, y1, floor],
        ],
        [0.0, 1.0, 0.0],
        color,
        [[0.0, 0.0], [0.0, height], [1.0, height], [1.0, 0.0]],
    )?;
    append_quad(
        vertices,
        [
            [x0, y1, floor],
            [x0, y1, top],
            [x0, y0, top],
            [x0, y0, floor],
        ],
        [-1.0, 0.0, 0.0],
        color,
        [[0.0, 0.0], [0.0, height], [1.0, height], [1.0, 0.0]],
    )
}

fn prop_color(tile: i32) -> [f32; 4] {
    match tile {
        13 => [0.24, 0.12, 0.075, 1.0],
        27 => [0.19, 0.12, 0.075, 1.0],
        25 | 26 => [0.26, 0.25, 0.22, 1.0],
        33 | 34 => [0.17, 0.18, 0.19, 1.0],
        28 => [0.20, 0.17, 0.10, 1.0],
        35 => [0.18, 0.30, 0.33, 1.0],
        36 => [0.30, 0.27, 0.22, 1.0],
        _ => [0.21, 0.20, 0.18, 1.0],
    }
}

#[allow(clippy::too_many_arguments)]
fn append_edge(
    vertices: &mut Vec<f32>,
    width: usize,
    height: usize,
    full_walls: &[bool],
    x: usize,
    y: usize,
    floor: f32,
    ceiling: f32,
    dx: i32,
    dy: i32,
    color: [f32; 4],
) -> Result<(), WorldMeshError> {
    let nx = x as i32 + dx;
    let ny = y as i32 + dy;
    let outside = nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32;
    let blocked = outside || full_walls[ny.max(0) as usize * width + nx.max(0) as usize];
    if blocked {
        append_wall_segment(
            vertices,
            x,
            y,
            dx,
            dy,
            floor,
            ceiling,
            [-(dx as f32), -(dy as f32), 0.0],
            color,
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn append_wall_segment(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    dx: i32,
    dy: i32,
    bottom: f32,
    top: f32,
    normal: [f32; 3],
    color: [f32; 4],
) -> Result<(), WorldMeshError> {
    if top <= bottom + 0.001 {
        return Ok(());
    }
    let fx = x as f32;
    let fy = y as f32;
    let points = if dx < 0 {
        [
            [fx, fy, bottom],
            [fx, fy + 1.0, bottom],
            [fx, fy + 1.0, top],
            [fx, fy, top],
        ]
    } else if dx > 0 {
        [
            [fx + 1.0, fy, bottom],
            [fx + 1.0, fy + 1.0, bottom],
            [fx + 1.0, fy + 1.0, top],
            [fx + 1.0, fy, top],
        ]
    } else if dy < 0 {
        [
            [fx, fy, bottom],
            [fx + 1.0, fy, bottom],
            [fx + 1.0, fy, top],
            [fx, fy, top],
        ]
    } else {
        [
            [fx, fy + 1.0, bottom],
            [fx + 1.0, fy + 1.0, bottom],
            [fx + 1.0, fy + 1.0, top],
            [fx, fy + 1.0, top],
        ]
    };
    append_quad(
        vertices,
        points,
        normal,
        color,
        [[0.0, bottom], [1.0, bottom], [1.0, top], [0.0, top]],
    )
}

fn append_quad(
    vertices: &mut Vec<f32>,
    mut points: [[f32; 3]; 4],
    normal: [f32; 3],
    color: [f32; 4],
    mut uv: [[f32; 2]; 4],
) -> Result<(), WorldMeshError> {
    let edge_a = subtract(points[1], points[0]);
    let edge_b = subtract(points[2], points[0]);
    if dot(cross(edge_a, edge_b), normal) < 0.0 {
        points.swap(1, 3);
        uv.swap(1, 3);
    }
    append_vertex(vertices, points[0], normal, uv[0], color)?;
    append_vertex(vertices, points[1], normal, uv[1], color)?;
    append_vertex(vertices, points[2], normal, uv[2], color)?;
    append_vertex(vertices, points[0], normal, uv[0], color)?;
    append_vertex(vertices, points[2], normal, uv[2], color)?;
    append_vertex(vertices, points[3], normal, uv[3], color)
}

fn append_vertex(
    vertices: &mut Vec<f32>,
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
) -> Result<(), WorldMeshError> {
    let next_count = vertices.len() / WORLD_VERTEX_STRIDE + 1;
    if next_count > MAX_WORLD_VERTICES {
        return Err(WorldMeshError::VertexLimitExceeded);
    }
    vertices.extend_from_slice(&[
        position[0],
        position[1],
        position[2],
        normal[0],
        normal[1],
        normal[2],
        uv[0],
        uv[1],
        color[0],
        color[1],
        color[2],
        color[3],
    ]);
    Ok(())
}

fn subtract(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn wall_color(tile: i32) -> [f32; 4] {
    match tile {
        5 | 6 | 10 | 21 | 22 | 31 | 38 => [0.20, 0.13, 0.095, 1.0],
        12 | 13 | 27 | 33 | 34 | 35 | 36 => [0.17, 0.18, 0.18, 1.0],
        _ => DEFAULT_STONE,
    }
}

fn floor_color(tile: i32) -> [f32; 4] {
    match tile {
        5 | 6 | 10 | 21 | 31 | 38 => [0.13, 0.105, 0.085, 1.0],
        7 | 8 | 22 | 37 => [0.16, 0.135, 0.095, 1.0],
        11 | 24 => [0.12, 0.105, 0.085, 1.0],
        2 | 15 | 30 => [0.085, 0.105, 0.072, 1.0],
        29 => [0.075, 0.105, 0.12, 1.0],
        9 => [0.15, 0.095, 0.065, 1.0],
        17..=19 => [0.12, 0.095, 0.075, 1.0],
        _ => FLOOR_STONE,
    }
}

fn ceiling_color(_tile: i32) -> [f32; 4] {
    CEILING_STONE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_room(width: usize, height: usize) -> Vec<bool> {
        let mut solid = vec![false; width * height];
        for x in 0..width {
            solid[x] = true;
            solid[(height - 1) * width + x] = true;
        }
        for y in 0..height {
            solid[y * width] = true;
            solid[y * width + width - 1] = true;
        }
        solid
    }

    #[test]
    fn builds_floor_ceiling_and_boundary_walls_with_complete_vertex_layout() {
        let width = 5;
        let height = 5;
        let solid = open_room(width, height);
        let mut tiles = vec![1; width * height];
        for cell in 0..tiles.len() {
            if solid[cell] {
                tiles[cell] = 4;
            }
        }
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];
        let mesh = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();

        // Nine open tiles produce two surface quads each; the room boundary is twelve wall quads.
        assert_eq!(mesh.vertex_count(), 9 * 12 + 12 * 6);
        assert_eq!(mesh.vertices.len() % WORLD_VERTEX_STRIDE, 0);
        assert!(mesh.vertices.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn emits_step_faces_only_on_the_lower_side_of_a_height_transition() {
        let width = 3;
        let height = 3;
        let mut solid = vec![true; width * height];
        solid[4] = false;
        solid[5] = false;
        let mut tiles = vec![1; width * height];
        for cell in 0..tiles.len() {
            if solid[cell] {
                tiles[cell] = 4;
            }
        }
        let floors = vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.75, 0.0, 0.0, 0.0];
        let ceilings = vec![2.8; width * height];
        let mesh = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();

        // Two floor/ceiling pairs, six outer walls and one unique step face.
        assert_eq!(mesh.vertex_count(), 11 * 6);
    }

    #[test]
    fn chasm_tiles_have_a_dark_pit_basin_instead_of_a_walkable_surface() {
        let width = 3;
        let height = 3;
        let mut solid = vec![true; width * height];
        solid[4] = true;
        let mut tiles = vec![4; width * height];
        tiles[4] = 0;
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];
        let mesh = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();

        assert!(!mesh
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|vertex| {
                (vertex[0] - 1.5).abs() < 0.001
                    && (vertex[1] - 1.5).abs() < 0.001
                    && vertex[2].abs() < 0.001
                    && vertex[5] > 0.9
            }));
        assert!(mesh.vertices.iter().any(|value| *value < -3.0));
    }

    #[test]
    fn solid_barricades_are_low_props_not_full_height_room_walls() {
        let width = 3;
        let height = 3;
        let solid = vec![true; width * height];
        let mut tiles = vec![4; width * height];
        tiles[4] = 13;
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];
        let mesh = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();

        assert!(mesh
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|vertex| {
                (vertex[2] - 0.88).abs() < 0.001
                    && vertex[0] > 1.0
                    && vertex[0] < 2.0
                    && vertex[1] > 1.0
                    && vertex[1] < 2.0
            }));
        assert!(!mesh
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|vertex| {
                (vertex[2] - 2.8).abs() < 0.001
                    && vertex[0] > 1.0
                    && vertex[0] < 2.0
                    && vertex[1] > 1.0
                    && vertex[1] < 2.0
            }));
    }

    #[test]
    fn legacy_floor_tiles_keep_distinct_grass_water_trap_and_exit_materials() {
        assert_ne!(floor_color(2), floor_color(1));
        assert_ne!(floor_color(15), floor_color(1));
        assert_ne!(floor_color(29), floor_color(1));
        assert_ne!(floor_color(18), floor_color(1));
        assert_ne!(floor_color(8), floor_color(1));

        let mut vertices = Vec::new();
        append_floor_detail(&mut vertices, 2, 3, 0.0, 18).unwrap();
        assert_eq!(vertices.len(), 6 * WORLD_VERTEX_STRIDE);
        assert!(vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .all(|vertex| vertex[2] > 0.0 && vertex[8] > 0.0));
    }

    #[test]
    fn passable_pedestals_and_wells_receive_visible_low_poly_geometry() {
        let width = 3;
        let height = 3;
        let solid = vec![true; width * height];
        let mut tiles = vec![4; width * height];
        tiles[4] = 11;
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];
        let pedestal = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();
        assert!(pedestal
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|vertex| {
                (vertex[2] - 0.52).abs() < 0.001
                    && vertex[0] > 1.0
                    && vertex[0] < 2.0
                    && vertex[1] > 1.0
                    && vertex[1] < 2.0
            }));

        tiles[4] = 24;
        let well = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();
        assert!(well
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|vertex| {
                (vertex[2] - 0.62).abs() < 0.001
                    && vertex[0] > 1.0
                    && vertex[0] < 2.0
                    && vertex[1] > 1.0
                    && vertex[1] < 2.0
            }));
    }

    #[test]
    fn rejects_mismatched_arrays_and_invalid_open_tile_heights() {
        let solid = vec![false; 4];
        let tiles = vec![1; 4];
        let floors = vec![0.0; 4];
        let ceilings = vec![2.8; 4];
        assert_eq!(
            build_grid_mesh(2, 2, &solid, &tiles, &floors[..3], &ceilings),
            Err(WorldMeshError::CellCountMismatch)
        );
        let invalid = [0.0, 2.8, 2.8, 2.8];
        assert_eq!(
            build_grid_mesh(2, 2, &solid, &tiles, &floors, &invalid),
            Err(WorldMeshError::InvalidHeightRange)
        );
    }

    #[test]
    fn closed_campaign_door_has_a_distinct_leaf_and_is_not_meshed_as_masonry() {
        let width = 5;
        let height = 5;
        let mut solid = vec![true; width * height];
        let mut tiles = vec![4; width * height];
        let door = 2 * width + 2;
        solid[door] = true;
        tiles[door] = 5;
        for x in [1, 3] {
            solid[2 * width + x] = false;
            tiles[2 * width + x] = 1;
        }
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];

        let mesh = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();
        assert!(!is_full_height_wall(5));
        assert!(mesh.vertices.chunks_exact(WORLD_VERTEX_STRIDE).any(|vertex| {
            (vertex[8] - 0.245).abs() < 0.001
                && vertex[0] > 2.46
                && vertex[0] < 2.54
                && vertex[1] > 2.18
                && vertex[1] < 2.82
                && vertex[2] > 0.05
                && vertex[2] < 2.7
        }));
    }

    #[test]
    fn open_campaign_door_keeps_a_visible_leaf_folded_against_the_jamb() {
        let width = 5;
        let height = 5;
        let mut solid = vec![true; width * height];
        let mut tiles = vec![4; width * height];
        let door = 2 * width + 2;
        solid[door] = false;
        tiles[door] = 6;
        for x in [1, 3] {
            solid[2 * width + x] = false;
            tiles[2 * width + x] = 1;
        }
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];

        let mesh = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();
        assert!(mesh.vertices.chunks_exact(WORLD_VERTEX_STRIDE).any(|vertex| {
            (vertex[8] - 0.245).abs() < 0.001
                && vertex[0] > 2.49
                && vertex[0] < 2.87
                && vertex[1] > 2.12
                && vertex[1] < 2.22
                && vertex[2] > 0.05
                && vertex[2] < 2.7
        }));
    }

}
