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

    let mut vertices = Vec::with_capacity(area.min(8_192) * 24 * WORLD_VERTEX_STRIDE);
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            if solid[index] {
                continue;
            }

            let floor = floor_heights[index];
            let ceiling = ceiling_heights[index];
            let floor_color = floor_color(tile_types[index]);
            let ceiling_color = ceiling_color(tile_types[index]);
            let wall_color = wall_color(tile_types[index]);

            // Floor faces up (+Z); ceiling faces down (-Z).
            append_quad(
                &mut vertices,
                [
                    [x as f32, y as f32, floor],
                    [x as f32 + 1.0, y as f32, floor],
                    [x as f32 + 1.0, y as f32 + 1.0, floor],
                    [x as f32, y as f32 + 1.0, floor],
                ],
                [0.0, 0.0, 1.0],
                floor_color,
                [
                    [x as f32, y as f32],
                    [x as f32 + 1.0, y as f32],
                    [x as f32 + 1.0, y as f32 + 1.0],
                    [x as f32, y as f32 + 1.0],
                ],
            )?;
            append_quad(
                &mut vertices,
                [
                    [x as f32, y as f32, ceiling],
                    [x as f32 + 1.0, y as f32, ceiling],
                    [x as f32 + 1.0, y as f32 + 1.0, ceiling],
                    [x as f32, y as f32 + 1.0, ceiling],
                ],
                [0.0, 0.0, -1.0],
                ceiling_color,
                [
                    [x as f32, y as f32],
                    [x as f32 + 1.0, y as f32],
                    [x as f32 + 1.0, y as f32 + 1.0],
                    [x as f32, y as f32 + 1.0],
                ],
            )?;

            append_edge(
                &mut vertices,
                width,
                height,
                solid,
                x,
                y,
                floor,
                ceiling,
                -1,
                0,
                wall_color,
            )?;
            append_edge(
                &mut vertices,
                width,
                height,
                solid,
                x,
                y,
                floor,
                ceiling,
                1,
                0,
                wall_color,
            )?;
            append_edge(
                &mut vertices,
                width,
                height,
                solid,
                x,
                y,
                floor,
                ceiling,
                0,
                -1,
                wall_color,
            )?;
            append_edge(
                &mut vertices,
                width,
                height,
                solid,
                x,
                y,
                floor,
                ceiling,
                0,
                1,
                wall_color,
            )?;

            // Emit step faces only from the lower-floor/lower-ceiling side.
            for (dx, dy) in [(-1_i32, 0_i32), (1, 0), (0, -1), (0, 1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                    continue;
                }
                let neighbour = ny as usize * width + nx as usize;
                if solid[neighbour] {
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
                        wall_color,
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
                        ceiling_color,
                    )?;
                }
            }
        }
    }

    Ok(WorldMesh { vertices })
}

#[allow(clippy::too_many_arguments)]
fn append_edge(
    vertices: &mut Vec<f32>,
    width: usize,
    height: usize,
    solid: &[bool],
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
    let blocked = outside || solid[ny.max(0) as usize * width + nx.max(0) as usize];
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
    if matches!(tile, 5 | 6 | 10 | 21 | 22 | 31 | 38) {
        [0.13, 0.105, 0.085, 1.0]
    } else {
        FLOOR_STONE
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
        let tiles = vec![1; width * height];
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
        let tiles = vec![1; width * height];
        let floors = vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.75, 0.0, 0.0, 0.0];
        let ceilings = vec![2.8; width * height];
        let mesh = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();

        // Two floor/ceiling pairs, six outer walls and one unique step face.
        assert_eq!(mesh.vertex_count(), 11 * 6);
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
}
