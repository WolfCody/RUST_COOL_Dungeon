// SPDX-License-Identifier: GPL-3.0-or-later
//! Static low-poly 3D geometry generated from a tile-grid floor.
//!
//! Coordinates use X/Y for the dungeon plane and +Z for height. The output is
//! a triangle list ready for a GLES vertex buffer: position(3), normal(3),
//! tiled UV(2), and linear RGBA(4). Gameplay collision remains in dungeon-fps;
//! this module only converts an immutable level snapshot into render geometry.

use dungeon_core::terrain_height::StairProfile;

#[cfg(test)]
use dungeon_core::terrain_height::StairDirection;

use dungeon_core::surface_town::{is_upper_inn_cell, surface_car_row};

mod bookshelf;
mod chunks;
pub mod throwable;
pub mod transit;
pub use chunks::DRAW_BOUNDS_FLOATS;
mod gallery;
pub mod holiday;
mod highlands;
mod owner_art;
pub mod red_moon;
mod regional_props;
mod rooftop;
mod stairs;
mod statue;
mod surface_car;
mod surface_inn;
mod town;
mod upload;
use surface_car::append_surface_car;
pub use town::town_lights;

#[cfg(test)]
use surface_car::{CAR_GLASS, CAR_WHITE};

pub const WORLD_VERTEX_STRIDE: usize = 12;
pub const MAX_WORLD_VERTICES: usize = 500_000;

const DEFAULT_STONE: [f32; 4] = [0.24, 0.25, 0.26, 1.0];
const FLOOR_STONE: [f32; 4] = [0.105, 0.112, 0.12, 1.0];
const CEILING_STONE: [f32; 4] = [0.075, 0.080, 0.087, 1.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DoorPanel {
    /// Stable index into the original tile map.
    pub cell: usize,
    pub x: f32,
    pub y: f32,
    pub floor: f32,
    pub top: f32,
    /// The panel's width axis follows world Y when true, otherwise world X.
    pub along_y: bool,
    pub initially_open: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorldMesh {
    /// Static interleaved world vertices; animated door leaves are not baked here.
    pub vertices: Vec<f32>,
    /// Per-door transform metadata consumed by the separate GLES panel pass.
    pub door_panels: Vec<DoorPanel>,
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
    InvalidStairProfile,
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
            Self::InvalidStairProfile => {
                f.write_str("world mesh contains an invalid stair profile")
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
    let area = width
        .checked_mul(height)
        .ok_or(WorldMeshError::DimensionsTooLarge)?;
    let stair_profiles = vec![None; area];
    build_grid_mesh_with_stairs(
        width,
        height,
        solid,
        tile_types,
        floor_heights,
        ceiling_heights,
        &stair_profiles,
    )
}

/// Build the world mesh with optional sub-cell stair profiles.
///
/// Stair profiles share the same direction and tread sampling contract as
/// dungeon-core::terrain_height::HeightField, so gameplay and geometry can use
/// the same floor function.
pub fn build_grid_mesh_with_stairs(
    width: usize,
    height: usize,
    solid: &[bool],
    tile_types: &[i32],
    floor_heights: &[f32],
    ceiling_heights: &[f32],
    stair_profiles: &[Option<StairProfile>],
) -> Result<WorldMesh, WorldMeshError> {
    build_campaign_grid_mesh(
        width,
        height,
        solid,
        tile_types,
        floor_heights,
        ceiling_heights,
        stair_profiles,
        0,
    )
}

/// Region-specific visual props; depth does not change collision or tile IDs.
#[allow(clippy::too_many_arguments)]
pub fn build_campaign_grid_mesh(
    width: usize,
    height: usize,
    solid: &[bool],
    tile_types: &[i32],
    floor_heights: &[f32],
    ceiling_heights: &[f32],
    stair_profiles: &[Option<StairProfile>],
    depth: i32,
) -> Result<WorldMesh, WorldMeshError> {
    build_campaign_grid_mesh_with_roof(
        width,
        height,
        solid,
        tile_types,
        floor_heights,
        ceiling_heights,
        stair_profiles,
        depth,
        false,
    )
}

/// Only live Surface sessions use the higher sky canopy and moving platform.
#[allow(clippy::too_many_arguments)]
pub fn build_campaign_grid_mesh_with_roof(
    width: usize,
    height: usize,
    solid: &[bool],
    tile_types: &[i32],
    floor_heights: &[f32],
    ceiling_heights: &[f32],
    stair_profiles: &[Option<StairProfile>],
    depth: i32,
    rooftop_enabled: bool,
) -> Result<WorldMesh, WorldMeshError> {
    build_campaign_grid_mesh_for_storey(
        width,
        height,
        solid,
        tile_types,
        floor_heights,
        ceiling_heights,
        stair_profiles,
        depth,
        rooftop_enabled,
        true,
    )
}

/// Ground sessions omit the hidden hotel room slice at build time. Keep
/// movement and save arrays unchanged; a staircase arrival builds its own view.
#[allow(clippy::too_many_arguments)]
pub fn build_campaign_grid_mesh_for_storey(
    width: usize,
    height: usize,
    solid: &[bool],
    tile_types: &[i32],
    floor_heights: &[f32],
    ceiling_heights: &[f32],
    stair_profiles: &[Option<StairProfile>],
    depth: i32,
    rooftop_enabled: bool,
    show_upper_inn: bool,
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
        || stair_profiles.len() != area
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
        if let Some(profile) = stair_profiles[index] {
            if !(1..=16).contains(&profile.step_count)
                || !profile.rise_per_step.is_finite()
                || profile.rise_per_step <= 0.0
            {
                return Err(WorldMeshError::InvalidStairProfile);
            }
            if floor_heights[index] + profile.total_rise() >= ceiling_heights[index] {
                return Err(WorldMeshError::InvalidHeightRange);
            }
        }
    }

    let surface_town = depth == 0 && surface_car_row(width, height).is_some();
    let surface_inn = surface_town && height >= dungeon_core::surface_town::LEGACY_INN_HEIGHT;
    let hide_upper_inn = surface_inn && !show_upper_inn;

    // A door cell is always a real opening in wall topology. Whether it blocks
    // the player is collision state; the reusable panel alone represents the leaf.
    let full_walls = (0..area)
        .map(|index| {
            (hide_upper_inn && is_upper_inn_cell(index))
                || (solid[index]
                    && tile_types[index] != 5
                    && is_full_height_wall(tile_types[index]))
        })
        .collect::<Vec<_>>();
    let pits = tile_types.iter().map(|tile| *tile == 0).collect::<Vec<_>>();
    // A flat dungeon's base geometry is two quads per non-wall cell and
    // one per exposed edge. Estimate from the real layout, not the entire
    // rectangular map. Extra decorations and height transitions can grow
    // the vector normally. Keep the existing city estimate for global props.
    let initial_vertices = if surface_town {
        area.min(8_192) * 24
    } else {
        estimate_dungeon_vertices(width, height, &full_walls)
    };
    let mut vertices = Vec::with_capacity(initial_vertices * WORLD_VERTEX_STRIDE);
    let mut door_panels = Vec::with_capacity(area.min(64));
    let car_row = surface_car_row(width, height).filter(|&row| {
        depth == 0
            && (row..row + 2).all(|y| {
                (10..14).all(|x| {
                    let cell = y * width + x;
                    solid[cell] && tile_types[cell] == 23
                })
            })
    });
    let modern_town =
        rooftop_enabled && surface_town && dungeon_core::surface_town::modern_height(height);
    let highland = modern_town && height == dungeon_core::surface_town::HEIGHT;
    // A legacy save can retain its garden if the plot was occupied.
    let dice_house = surface_town
        && height == dungeon_core::surface_town::HEIGHT
        && full_walls[156 * width + 17]
        && full_walls[162 * width + 23];
    for y in 0..height {
        let mut ceiling_end = 0;
        for x in 0..width {
            let index = y * width + x;
            if full_walls[index] {
                continue;
            }

            let tile = tile_types[index];
            let floor = floor_heights[index];
            let ceiling = ceiling_heights[index];
            let render_tile = if tile == 5 { 6 } else { tile };
            let ceiling_tint = ceiling_color(render_tile);
            let surface_tint = floor_color(render_tile);

            // A chasm retains the room ceiling but has no walkable floor.
            // Its dark lower basin and vertical sides make the opening visible.
            if pits[index] {
                append_ceiling(&mut vertices, x..x + 1, y, ceiling, ceiling_tint)?;
                append_pit_volume(
                    &mut vertices,
                    width,
                    height,
                    &pits,
                    floor_heights,
                    stair_profiles,
                    x,
                    y,
                    floor,
                )?;
                // The pit shaft ends at the floor rim, not the ceiling. A full
                // wall adjacent to a pit still needs its above-rim face, or the
                // player sees straight through the solid cell into other rooms.
                for (dx, dy) in [(-1_i32, 0_i32), (1, 0), (0, -1), (0, 1)] {
                    append_edge(
                        &mut vertices,
                        width,
                        height,
                        &full_walls,
                        x,
                        y,
                        floor,
                        ceiling,
                        dx,
                        dy,
                        wall_color(4),
                    )?;
                }
                continue;
            }

            let floor_start = vertices.len();
            if rooftop_enabled && dungeon_core::lift_lab::campaign_stop(depth, tile).is_some() {
                transit::landing(
                    &mut vertices,
                    x,
                    y,
                    floor + stair_profiles[index].map_or(0., |p| p.total_rise()),
                )?;
            }
            if let Some(profile) = stair_profiles[index] {
                stairs::append_treads(&mut vertices, x, y, floor, profile)?;
            } else {
                append_floor(&mut vertices, x, y, floor, surface_tint)?;
                append_floor_detail(&mut vertices, x, y, floor, tile)?;
            }
            // The sky shader uses only world-space direction. A single quad
            // can span contiguous outdoor cells at exactly the same height.
            // Indoor finishes and pit ceilings keep their per-cell geometry.
            // The rooftop needs continuous sky over walls and indoor ceilings.
            // The modern map emits one high canopy after the grid pass.
            if x >= ceiling_end
                && !(modern_town && crate::surface_lighting::has_open_sky(x, y, dice_house))
            {
                ceiling_end = x + 1;
                if surface_town && crate::surface_lighting::has_open_sky(x, y, dice_house) {
                    while ceiling_end < width {
                        let next = y * width + ceiling_end;
                        if full_walls[next]
                            || pits[next]
                            || ceiling_heights[next] != ceiling
                            || !crate::surface_lighting::has_open_sky(ceiling_end, y, dice_house)
                        {
                            break;
                        }
                        ceiling_end += 1;
                    }
                }
                append_ceiling(&mut vertices, x..ceiling_end, y, ceiling, ceiling_tint)?;
            }
            if surface_town {
                crate::surface_lighting::paint_cell(
                    &mut vertices[floor_start..],
                    x,
                    y,
                    tile,
                    dice_house,
                );
            }
            if tile == 5 || tile == 6 {
                let along_y = door_runs_along_y(&full_walls, solid, width, height, x, y);
                let top = (floor + 2.54).min(ceiling - 0.06);
                append_door_frame(&mut vertices, x, y, floor, top, along_y)?;
                door_panels.push(DoorPanel {
                    cell: index,
                    x: x as f32,
                    y: y as f32,
                    floor,
                    top,
                    along_y,
                    initially_open: tile == 6,
                });
            }

            // Legacy Level.solid includes furniture and obstacles. Render
            // those as low props while keeping their collision cells blocked.
            let car_cell =
                (10..14).contains(&x) && car_row.is_some_and(|row| (row..row + 2).contains(&y));
            let prop_candidate =
                !car_cell && ((solid[index] && tile != 5) || matches!(tile, 11 | 24));
            let town_furniture = prop_candidate
                && surface_town
                && solid[index]
                && ((modern_town && tile == 27 && town::lab_stock(&mut vertices, x, y, floor)?)
                    || town::append_furniture(&mut vertices, x, y, floor, tile)?
                    || append_town_furniture(&mut vertices, x, y, floor, tile)?
                    || (surface_inn
                        && surface_inn::append_furniture(&mut vertices, x, y, floor, tile)?));
            if prop_candidate && !town_furniture {
                if tile == 27 && depth > 0 {
                    let front = bookshelf::front(width, height, x, y, solid, tile_types);
                    bookshelf::append(&mut vertices, x, y, floor, front)?;
                } else {
                    append_environment_prop(&mut vertices, x, y, floor, tile, depth)?;
                }
            }

            if surface_inn && !solid[index] {
                surface_inn::append_details(
                    &mut vertices,
                    x,
                    y,
                    floor,
                    stair_profiles[index],
                    &full_walls,
                )?;
            }

            // Wall-mounted decor does not add a gameplay obstacle. Use the
            // actual south wall, so both old and expanded taverns work.
            if surface_town
                && !solid[index]
                && stair_profiles[index].is_none()
                && ceiling - floor >= 2.4
                && matches!(x, 18 | 19)
                && matches!(y, 15 | 16)
                && full_walls[(y + 1) * width + x]
            {
                append_tavern_wall_art(&mut vertices, x, y, floor)?;
            }
            if surface_town
                && !solid[index]
                && stair_profiles[index].is_none()
                && ceiling - floor >= 2.4
                && x == 21
                && matches!(y, 13 | 15)
                && full_walls[y * width + x + 1]
            {
                append_side_poster(&mut vertices, x, y, floor)?;
            }
            let wall_start = vertices.len();
            let material = wall_color(render_tile);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if highland && highlands::is_parapet(x, y, dx, dy, height) {
                    // The original solid perimeter stays in the collision grid:
                    // only its visible height is lowered at the panorama.
                    highlands::parapet(&mut vertices, x, y, dx, dy, floor)?;
                } else {
                    append_edge(
                        &mut vertices,
                        width,
                        height,
                        &full_walls,
                        x,
                        y,
                        floor,
                        ceiling,
                        dx,
                        dy,
                        material,
                    )?;
                }
            }

            // A stair boundary follows the visible tread heights on both sides,
            // not just the room's base height. Pits own their own rim geometry.
            for (dx, dy) in [(-1_i32, 0_i32), (1, 0), (0, -1), (0, 1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                    continue;
                }
                let neighbour = ny as usize * width + nx as usize;
                if full_walls[neighbour] || pits[neighbour] {
                    continue;
                }

                let neighbour_floor = floor_heights[neighbour];
                let neighbour_ceiling = ceiling_heights[neighbour];
                let step_edge =
                    stair_profiles[index].is_some() || stair_profiles[neighbour].is_some();
                let face_normal = [-(dx as f32), -(dy as f32), 0.0];
                if step_edge {
                    if dx > 0 || dy > 0 {
                        stairs::Edge {
                            cell: (x, y),
                            offset: (dx, dy),
                        }
                        .append_stair_join(
                            &mut vertices,
                            (floor, stair_profiles[index]),
                            (neighbour_floor, stair_profiles[neighbour]),
                            stairs::RISER_STONE,
                        )?;
                    }
                } else if !solid[neighbour] && neighbour_floor > floor + 0.001 {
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
                if !solid[neighbour] && neighbour_ceiling < ceiling - 0.001 {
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
            if surface_town {
                crate::surface_lighting::paint_cell(
                    &mut vertices[wall_start..],
                    x,
                    y,
                    tile,
                    dice_house,
                );
            }
        }
    }

    if surface_town {
        if modern_town {
            rooftop::append(&mut vertices, height)?;
            if highland {
                let door = dungeon_core::surface_town::COTTAGE_DOOR;
                let cottage = matches!(tile_types[door], 5 | 6)
                    && full_walls[door - width]
                    && full_walls[door + width];
                highlands::append(&mut vertices, cottage)?;
            }
        }
        town::append_details(
            &mut vertices,
            height,
            tile_types,
            floor_heights,
            &full_walls,
            !hide_upper_inn,
        )?;
        gallery::hang(&mut vertices, floor_heights, solid, &full_walls)?;
    }
    if let Some(car_row) = car_row {
        let start = vertices.len();
        append_surface_car(&mut vertices, floor_heights[car_row * width + 10])?;
        // Keep this suffix last. write_upload restores opaque alpha for its VBO.
        for vertex in vertices[start..].chunks_exact_mut(WORLD_VERTEX_STRIDE) {
            vertex[1] += car_row as f32 - 4.0;
            vertex[11] = chunks::CAR;
        }
    }

    // The active session keeps this immutable mesh alongside the GLES VBO
    // for context restoration. Release substantial spare capacity once, not
    // while appending geometry and not every frame. Small maps avoid a resize.
    const MIN_RECLAIM_FLOATS: usize = 128 * 1024 / core::mem::size_of::<f32>();
    if vertices.capacity() - vertices.len() >= MIN_RECLAIM_FLOATS {
        vertices.shrink_to_fit();
    }

    Ok(WorldMesh {
        vertices,
        door_panels,
    })
}

/// Estimate only the common floor, ceiling and exposed wall geometry.
/// Stop at the former initial-reserve ceiling; this is not a vertex limit.
fn estimate_dungeon_vertices(width: usize, height: usize, walls: &[bool]) -> usize {
    const RESERVE_LIMIT: usize = 8_192 * 24;
    let mut vertices = 0;
    for (y, row) in walls.chunks_exact(width).enumerate() {
        for (x, &wall) in row.iter().enumerate() {
            if wall {
                continue;
            }
            let i = y * width + x;
            let edges = usize::from(x == 0 || walls[i - 1])
                + usize::from(x + 1 == width || walls[i + 1])
                + usize::from(y == 0 || walls[i - width])
                + usize::from(y + 1 == height || walls[i + width]);
            vertices += (2 + edges) * 6;
            if vertices >= RESERVE_LIMIT {
                return RESERVE_LIMIT;
            }
        }
    }
    vertices
}

fn door_runs_along_y(
    full_walls: &[bool],
    solid: &[bool],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
) -> bool {
    let west_index = (x > 0).then_some(y * width + x.saturating_sub(1));
    let east_index = (x + 1 < width).then_some(y * width + x + 1);
    let north_index = (y > 0).then_some(y.saturating_sub(1) * width + x);
    let south_index = (y + 1 < height).then_some((y + 1) * width + x);

    let west_wall = west_index.is_some_and(|i| full_walls[i]);
    let east_wall = east_index.is_some_and(|i| full_walls[i]);
    let north_wall = north_index.is_some_and(|i| full_walls[i]);
    let south_wall = south_index.is_some_and(|i| full_walls[i]);

    // Infer the passage from actual walkable neighbours first. This avoids
    // depending on every wall decoration being classified as a full-height
    // wall (the old rule could default to the wrong axis on decorated rooms).
    let open_x = [west_index, east_index]
        .into_iter()
        .flatten()
        .filter(|&i| !solid[i])
        .count();
    let open_y = [north_index, south_index]
        .into_iter()
        .flatten()
        .filter(|&i| !solid[i])
        .count();

    // A corridor along X needs a leaf along Y; a corridor along Y needs
    // a leaf along X. These are perpendicular axes by construction.
    if open_x != open_y {
        return open_x > open_y;
    }

    // Junctions/blocked door neighbours are ambiguous: fall back to the
    // stronger pair of opposing wall boundaries, then retain deterministic
    // legacy behaviour for fully open/edge cells.
    let walls_x = west_wall as u8 + east_wall as u8;
    let walls_y = north_wall as u8 + south_wall as u8;
    if walls_x != walls_y {
        return walls_y > walls_x;
    }
    walls_y > 0 || walls_x == 0
}

/// Separate static fixture VBO: no campaign mesh revision or tile UV changes.
pub fn dungeon_torch_vertices(
    fixtures: &[crate::dungeon_lighting::Torch],
) -> Result<Vec<f32>, WorldMeshError> {
    let mut vertices = Vec::new();
    for fixture in fixtures {
        let [x, y, z] = fixture.position;
        let [dx, dy] = fixture.wall.map(|v| v as f32);
        let iron = [0.24, 0.17, 0.10, 1.0];
        let wood = [0.34, 0.19, 0.09, 1.0];
        let mount_x = x + dx * 0.14;
        let mount_y = y + dy * 0.14;
        append_solid_box(
            &mut vertices,
            [mount_x - 0.07, mount_y - 0.07, z - 0.30],
            [mount_x + 0.07, mount_y + 0.07, z - 0.16],
            iron,
        )?;
        append_solid_box(
            &mut vertices,
            [x - 0.045, y - 0.045, z - 0.38],
            [x + 0.045, y + 0.045, z - 0.04],
            wood,
        )?;
        append_solid_box(
            &mut vertices,
            [x - 0.095, y - 0.095, z - 0.10],
            [x + 0.095, y + 0.095, z + 0.015],
            iron,
        )?;
        // Faceted flame: an amber lower skirt, bright waist and tapered tip.
        // UV.x carries deformation weight, UV.y a stable per-fixture phase.
        let phase = x * 0.71 + y * 0.43;
        let ring = |i: usize, radius: f32, height: f32| {
            let angle = i as f32 * core::f32::consts::TAU / 6.0;
            [
                x + radius * angle.cos(),
                y + radius * angle.sin(),
                z + height,
            ]
        };
        let bottom = [0.95, 0.24, 0.025, 0.77];
        let middle = [1.0, 0.69, 0.14, 0.77];
        let tip = [1.0, 0.88, 0.42, 0.77];
        for i in 0..6 {
            let a = ring(i, 0.045, 0.005);
            let b = ring(i + 1, 0.045, 0.005);
            let c = ring(i + 1, 0.083, 0.10);
            let d = ring(i, 0.083, 0.10);
            let top = [x + 0.018, y, z + 0.29];
            for triangle in [
                [(a, 0.0, bottom), (b, 0.0, bottom), (c, 0.35, middle)],
                [(a, 0.0, bottom), (c, 0.35, middle), (d, 0.35, middle)],
                [(d, 0.35, middle), (c, 0.35, middle), (top, 1.0, tip)],
            ] {
                let normal = cross(
                    subtract(triangle[1].0, triangle[0].0),
                    subtract(triangle[2].0, triangle[0].0),
                );
                for (position, weight, color) in triangle {
                    append_vertex(&mut vertices, position, normal, [weight, phase], color)?;
                }
            }
        }
    }
    Ok(vertices)
}

#[cfg(test)]
#[test]
fn dungeon_flame_has_bounded_geometry_and_fixed_base() {
    let fixture = crate::dungeon_lighting::Torch {
        cell: 5,
        wall: [1, 0],
        position: [1.8, 1.5, 1.65],
    };
    let mesh = dungeon_torch_vertices(&[fixture]).unwrap();
    assert_eq!(mesh.len() / WORLD_VERTEX_STRIDE, 162);
    let flame: Vec<_> = mesh
        .chunks_exact(WORLD_VERTEX_STRIDE)
        .filter(|v| v[11] == 0.77)
        .collect();
    assert_eq!(flame.len(), 54);
    assert!(flame.iter().all(|v| v.iter().all(|f| f.is_finite())));
    assert!(flame.iter().any(|v| v[6] == 0.0));
    assert!(flame.iter().any(|v| v[6] == 1.0));
}

fn append_solid_box(
    vertices: &mut Vec<f32>,
    min: [f32; 3],
    max: [f32; 3],
    color: [f32; 4],
) -> Result<(), WorldMeshError> {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    if x1 <= x0 || y1 <= y0 || z1 <= z0 {
        return Ok(());
    }
    let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    append_quad(
        vertices,
        [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        [0.0, 0.0, 1.0],
        color,
        uv,
    )?;
    append_quad(
        vertices,
        [[x0, y1, z0], [x1, y1, z0], [x1, y0, z0], [x0, y0, z0]],
        [0.0, 0.0, -1.0],
        color,
        uv,
    )?;
    append_quad(
        vertices,
        [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
        [0.0, -1.0, 0.0],
        color,
        uv,
    )?;
    append_quad(
        vertices,
        [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
        [1.0, 0.0, 0.0],
        color,
        uv,
    )?;
    append_quad(
        vertices,
        [[x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]],
        [0.0, 1.0, 0.0],
        color,
        uv,
    )?;
    append_quad(
        vertices,
        [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
        [-1.0, 0.0, 0.0],
        color,
        uv,
    )
}

const DOOR_FRAME_WOOD: [f32; 4] = [0.16, 0.085, 0.045, 1.0];

/// Static jambs and lintel. The movable wooden leaf is a single shared model
/// rendered from DoorPanel transform metadata, never appended to this mesh.
fn append_door_frame(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    top: f32,
    along_y: bool,
) -> Result<(), WorldMeshError> {
    for (min, max) in door_frame_boxes(x as f32, y as f32, floor, top, along_y) {
        append_solid_box(vertices, min, max, DOOR_FRAME_WOOD)?;
    }
    Ok(())
}

/// The rendered jambs and lintel share their bounds with fracture contact.
pub(crate) fn door_frame_boxes(
    x: f32,
    y: f32,
    floor: f32,
    top: f32,
    along_y: bool,
) -> [([f32; 3], [f32; 3]); 3] {
    let bottom = floor + 0.035;
    let post_top = top + 0.025;
    let mut boxes = [
        ([0.035, 0.36, bottom], [0.135, 0.64, post_top]),
        ([0.865, 0.36, bottom], [0.965, 0.64, post_top]),
        ([0.035, 0.34, top - 0.075], [0.965, 0.66, post_top]),
    ];
    for (min, max) in &mut boxes {
        if along_y {
            min.swap(0, 1);
            max.swap(0, 1);
        }
        min[0] += x;
        max[0] += x;
        min[1] += y;
        max[1] += y;
    }
    boxes
}

fn is_full_height_wall(tile: i32) -> bool {
    // Shattered Pixel Dungeon Terrain IDs: wall, doors, wall-decoration,
    // secret door, locked exit, crystal door and skeleton-key door.
    matches!(tile, 4 | 5 | 10 | 12 | 16 | 21 | 31 | 38)
}

fn prop_height(tile: i32) -> f32 {
    match tile {
        11 => 0.52,                                // pedestal
        13 => crate::wood_props::BARRICADE_HEIGHT, // barricade
        24 => 0.62,                                // well
        27 => 1.82,                                // bookshelf
        23 | 39 => 0.95,                           // custom solid decoration
        25 | 26 | 33 | 34 => 1.35,                 // statues and region decorations
        28 => 0.92,                                // alchemy station
        35 => 1.22,                                // mine crystal
        36 => 0.78,                                // mine boulder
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
        7 | 37 => [0.20, 0.25, 0.17, 1.0],       // entrance
        8 | 22 => [0.24, 0.20, 0.12, 1.0],       // exit
        _ => return Ok(()),
    };

    let half = match tile {
        9 | 17..=19 => 0.22,
        7 | 8 | 22 | 37 => 0.30,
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
    columns: core::ops::Range<usize>,
    y: usize,
    height: f32,
    color: [f32; 4],
) -> Result<(), WorldMeshError> {
    let x0 = columns.start as f32;
    let x1 = columns.end as f32;
    let y0 = y as f32;
    append_quad(
        vertices,
        [
            [x0, y0, height],
            [x1, y0, height],
            [x1, y0 + 1.0, height],
            [x0, y0 + 1.0, height],
        ],
        [0.0, 0.0, -1.0],
        color,
        [[x0, y0], [x1, y0], [x1, y0 + 1.0], [x0, y0 + 1.0]],
    )
}

#[allow(clippy::too_many_arguments)]
fn append_pit_volume(
    vertices: &mut Vec<f32>,
    width: usize,
    height: usize,
    pits: &[bool],
    floor_heights: &[f32],
    stair_profiles: &[Option<StairProfile>],
    x: usize,
    y: usize,
    rim: f32,
) -> Result<(), WorldMeshError> {
    const PIT_DEPTH: f32 = 3.5;
    let bottom = rim - PIT_DEPTH;
    let x0 = x as f32;
    let y0 = y as f32;
    append_quad(
        vertices,
        [
            [x0, y0, bottom],
            [x0 + 1.0, y0, bottom],
            [x0 + 1.0, y0 + 1.0, bottom],
            [x0, y0 + 1.0, bottom],
        ],
        [0.0, 0.0, 1.0],
        [0.010, 0.015, 0.018, 1.0],
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    )?;
    for (dx, dy) in [(-1_i32, 0_i32), (1, 0), (0, -1), (0, 1)] {
        let nx = x as i32 + dx;
        let ny = y as i32 + dy;
        if nx >= 0 && ny >= 0 && nx < width as i32 && ny < height as i32 {
            let neighbour = ny as usize * width + nx as usize;
            // Adjacent chasm cells form one continuous opening. Emitting both
            // coplanar side walls creates z-fighting seams and dark texture
            // stripes inside large pits, so only expose the outer rim.
            if pits[neighbour] {
                continue;
            }
            if let Some(profile) = stair_profiles[neighbour] {
                // The rim stops at the real stair treads, not at the pit's
                // nominal floor. A flat higher rim would hide sunken treads.
                stairs::Edge {
                    cell: (x, y),
                    offset: (dx, dy),
                }
                .append_stair_join(
                    vertices,
                    (bottom, None),
                    (floor_heights[neighbour], Some(profile)),
                    stairs::PIT_STONE,
                )?;
                continue;
            }
        }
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

// Alpha 0.75 is a transport-only marker: the GLES atlas adapter converts
// it back to opaque alpha and leaves the sculpted prop's material untouched.
// It is never used for translucent geometry.
const PROP_MATERIAL: f32 = 0.75;
const WOOD: [f32; 3] = [0.34, 0.20, 0.095];
const IRON: [f32; 3] = [0.095, 0.10, 0.105];
const STONE: [f32; 3] = [0.29, 0.28, 0.25];
const CRYSTAL: [f32; 3] = [0.19, 0.42, 0.53];

#[derive(Clone, Copy)]
struct PropRing {
    z: f32,
    radius: f32,
    /// Material of the band from this ring to the next one.
    color: [f32; 3],
}

const fn ring(z: f32, radius: f32, color: [f32; 3]) -> PropRing {
    PropRing { z, radius, color }
}

/// Generate a closed low-poly profile, including inset rims and inner walls.
/// A radius-zero final ring forms a lid or the bottom of a hollow vessel.
fn append_profile(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    rings: &[PropRing],
    sides: usize,
) -> Result<(), WorldMeshError> {
    let center = [x as f32 + 0.5, y as f32 + 0.5];
    let point = |ring: PropRing, index: usize| {
        let angle = index as f32 * core::f32::consts::TAU / sides as f32;
        [
            center[0] + ring.radius * angle.cos(),
            center[1] + ring.radius * angle.sin(),
            floor + ring.z,
        ]
    };
    for band in rings.windows(2) {
        for side in 0..sides {
            let a = point(band[0], side);
            let b = point(band[0], (side + 1) % sides);
            let c = point(band[1], (side + 1) % sides);
            let d = point(band[1], side);
            let edge = if band[0].radius == 0.0 {
                cross(subtract(c, a), subtract(d, a))
            } else {
                cross(subtract(b, a), subtract(d, a))
            };
            let length = dot(edge, edge).sqrt();
            if length <= 0.000001 {
                continue;
            }
            let normal = [edge[0] / length, edge[1] / length, edge[2] / length];
            let shade = if side % 2 == 0 { 1.0 } else { 0.86 };
            let color = [
                band[0].color[0] * shade,
                band[0].color[1] * shade,
                band[0].color[2] * shade,
                PROP_MATERIAL,
            ];
            if band[1].radius == 0.0 {
                for (position, uv) in [(a, [0.0, 0.0]), (b, [1.0, 0.0]), (c, [0.5, 1.0])] {
                    append_vertex(vertices, position, normal, uv, color)?;
                }
            } else if band[0].radius == 0.0 {
                for (position, uv) in [(a, [0.5, 0.0]), (c, [1.0, 1.0]), (d, [0.0, 1.0])] {
                    append_vertex(vertices, position, normal, uv, color)?;
                }
            } else {
                append_quad(
                    vertices,
                    [a, b, c, d],
                    normal,
                    color,
                    [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                )?;
            }
        }
    }
    Ok(())
}

// Replace only existing blocked furniture cells. The map and collision remain
// authoritative, including on old saves; no new obstacles enter the driving lanes.
fn append_town_furniture(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    tile: i32,
) -> Result<bool, WorldMeshError> {
    let wood = [0.34, 0.20, 0.095, PROP_MATERIAL];
    let trim = [0.19, 0.105, 0.055, PROP_MATERIAL];
    let cloth = [0.45, 0.48, 0.40, PROP_MATERIAL];
    let mut part = |min: [f32; 3], max: [f32; 3], color| {
        append_solid_box(
            vertices,
            [x as f32 + min[0], y as f32 + min[1], floor + min[2]],
            [x as f32 + max[0], y as f32 + max[1], floor + max[2]],
            color,
        )
    };
    match (x, y, tile) {
        // Archive: open-front bookcase with individual books and shelf boards.
        (17..=21, 3, 27) | (17 | 21, 5, 27) => {
            part([0.10, 0.12, 0.0], [0.18, 0.88, 1.80], trim)?;
            part([0.82, 0.12, 0.0], [0.90, 0.88, 1.80], trim)?;
            part([0.18, 0.12, 0.0], [0.82, 0.20, 1.80], trim)?;
            for z in [0.08, 0.62, 1.16, 1.72] {
                part([0.18, 0.20, z], [0.82, 0.88, z + 0.08], wood)?;
            }
            for z in [0.16, 0.70, 1.24] {
                for (i, color) in [
                    [0.31, 0.13, 0.10, PROP_MATERIAL],
                    [0.16, 0.28, 0.20, PROP_MATERIAL],
                    [0.36, 0.29, 0.14, PROP_MATERIAL],
                ]
                .into_iter()
                .enumerate()
                {
                    let left = 0.23 + i as f32 * 0.18;
                    part([left, 0.24, z], [left + 0.13, 0.70, z + 0.37], color)?;
                }
            }
        }
        // Clinic: short examination cot with mattress and pillow.
        (3, 14, 13) => {
            part([0.10, 0.06, 0.24], [0.90, 0.94, 0.36], trim)?;
            part([0.12, 0.08, 0.36], [0.88, 0.92, 0.49], cloth)?;
            part(
                [0.20, 0.12, 0.49],
                [0.80, 0.33, 0.58],
                [0.67, 0.65, 0.55, PROP_MATERIAL],
            )?;
            for a in [0.13, 0.77] {
                for b in [0.10, 0.78] {
                    part([a, b, 0.0], [a + 0.10, b + 0.10, 0.24], trim)?;
                }
            }
        }
        // Counter segments occupy only blocked cells. The old tavern also
        // gets a compact counter without modifying its saved layout.
        (17, 12, 13) | (20..=21, 16, 13) => {
            let edge = if y == 16 { 0.0 } else { 0.08 };
            part([edge + 0.02, 0.18, 0.0], [0.98 - edge, 0.82, 0.96], trim)?;
            part([edge, 0.08, 0.96], [1.0 - edge, 0.92, 1.08], wood)?;
            for a in [0.18, 0.48, 0.78] {
                part([a, 0.14, 0.08], [a + 0.04, 0.18, 0.90], wood)?;
            }
            // A mug and a fallen mug: original visual joke, no item entity.
            let green = [0.13, 0.42, 0.19, PROP_MATERIAL];
            part([0.24, 0.42, 1.08], [0.39, 0.57, 1.32], green)?;
            part([0.39, 0.46, 1.14], [0.46, 0.53, 1.25], trim)?;
            if x != 20 {
                part([0.66, 0.36, 1.08], [0.86, 0.48, 1.20], green)?;
                part([0.69, 0.49, 1.08], [0.80, 0.68, 1.09], cloth)?;
            }
        }
        // Warehouse: boarded supply crate.
        (7, 14, 13) => {
            part([0.14, 0.14, 0.0], [0.86, 0.86, 0.66], wood)?;
            for a in [0.12, 0.76] {
                part([a, 0.12, 0.0], [a + 0.12, 0.88, 0.69], trim)?;
            }
            part([0.12, 0.12, 0.54], [0.88, 0.88, 0.62], trim)?;
        }
        // Tavern: freestanding table and backed chair in existing statue cells.
        (17, 14, 25) | (21, 14, 25) => {
            let table = x == 17;
            let top = if table { 0.82 } else { 0.46 };
            part([0.12, 0.12, top], [0.88, 0.88, top + 0.10], wood)?;
            for a in [0.16, 0.74] {
                for b in [0.16, 0.74] {
                    part([a, b, 0.0], [a + 0.10, b + 0.10, top], trim)?;
                }
            }
            if !table {
                part([0.16, 0.76, 0.56], [0.84, 0.86, 1.04], trim)?;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

// Original wall art, built into the same opaque static Rust mesh.
fn append_tavern_wall_art(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
) -> Result<(), WorldMeshError> {
    let cx = x as f32 + 0.5;
    let wall = y as f32 + 1.0;
    let cz = floor + 1.65;
    let dark = [0.075, 0.065, 0.055, PROP_MATERIAL];
    let wood = [0.35, 0.22, 0.10, PROP_MATERIAL];
    append_solid_box(
        vertices,
        [cx - 0.42, wall - 0.07, cz - 0.43],
        [cx + 0.42, wall - 0.01, cz + 0.43],
        wood,
    )?;
    let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let normal = [0.0, -1.0, 0.0];
    if x == 18 {
        // Twenty alternating sectors, double/triple rings and bullseye.
        let rings = [0.025, 0.055, 0.17, 0.20, 0.32, 0.35, 0.38];
        let cream = [0.65, 0.60, 0.43, PROP_MATERIAL];
        let red = [0.48, 0.09, 0.07, PROP_MATERIAL];
        let green = [0.08, 0.35, 0.16, PROP_MATERIAL];
        let point = |r: f32, a: f32| [cx + r * a.cos(), wall - 0.081, cz + r * a.sin()];
        for s in 0..20 {
            let a = s as f32 * core::f32::consts::TAU / 20.0;
            let b = (s + 1) as f32 * core::f32::consts::TAU / 20.0;
            append_vertex(vertices, point(0.0, a), normal, uv[0], red)?;
            append_vertex(vertices, point(rings[0], a), normal, uv[1], red)?;
            append_vertex(vertices, point(rings[0], b), normal, uv[2], red)?;
            for (i, r) in rings.windows(2).enumerate() {
                let color = match i {
                    0 => green,
                    2 | 4 => {
                        if s % 2 == 0 {
                            red
                        } else {
                            green
                        }
                    }
                    5 => dark,
                    _ => {
                        if s % 2 == 0 {
                            dark
                        } else {
                            cream
                        }
                    }
                };
                append_quad(
                    vertices,
                    [
                        point(r[0], a),
                        point(r[1], a),
                        point(r[1], b),
                        point(r[0], b),
                    ],
                    normal,
                    color,
                    uv,
                )?;
            }
        }
    } else {
        append_owner_poster(
            vertices,
            [cx, wall - 0.082, cz],
            false,
            &owner_art::DZEK_PALETTE,
            &owner_art::DZEK_ROWS,
        )?;
    }
    Ok(())
}

// Indexed pixel panels share the static opaque mesh. Merge adjacent pixels
// of the same color along each row to keep the vertex count small.
fn append_owner_poster(
    vertices: &mut Vec<f32>,
    center: [f32; 3],
    east: bool,
    palette: &[[u8; 3]; 16],
    rows: &[&str; 40],
) -> Result<(), WorldMeshError> {
    let [x, y, z] = center;
    let normal = if east {
        [-1.0, 0.0, 0.0]
    } else {
        [0.0, -1.0, 0.0]
    };
    let point = |u: f32, v: f32| {
        if east {
            [x, y - u, z + v]
        } else {
            [x + u, y, z + v]
        }
    };
    let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    for (row, line) in rows.iter().enumerate() {
        let pixels = line.as_bytes();
        let mut start = 0;
        while start < pixels.len() {
            let mut end = start + 1;
            while end < pixels.len() && pixels[end] == pixels[start] {
                end += 1;
            }
            let index = (pixels[start] as char).to_digit(16).unwrap_or(0) as usize;
            let [r, g, b] = palette[index];
            let color = [
                r as f32 / 255.0,
                g as f32 / 255.0,
                b as f32 / 255.0,
                PROP_MATERIAL,
            ];
            let left = -0.36 + start as f32 * 0.018;
            let right = -0.36 + end as f32 * 0.018;
            let top = 0.36 - row as f32 * 0.018;
            append_quad(
                vertices,
                [
                    point(left, top - 0.018),
                    point(right, top - 0.018),
                    point(right, top),
                    point(left, top),
                ],
                normal,
                color,
                uv,
            )?;
            start = end;
        }
    }
    Ok(())
}

fn append_side_poster(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
) -> Result<(), WorldMeshError> {
    let wall = x as f32 + 1.0;
    let cy = y as f32 + 0.5;
    let cz = floor + 1.65;
    append_solid_box(
        vertices,
        [wall - 0.07, cy - 0.42, cz - 0.43],
        [wall - 0.01, cy + 0.42, cz + 0.43],
        [0.35, 0.22, 0.10, PROP_MATERIAL],
    )?;
    let (palette, rows) = if y == 13 {
        (&owner_art::WINTER_PALETTE, &owner_art::WINTER_ROWS)
    } else {
        (&owner_art::MOON_PALETTE, &owner_art::MOON_ROWS)
    };
    append_owner_poster(vertices, [wall - 0.082, cy, cz], true, palette, rows)
}

fn append_tavern_lantern(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
) -> Result<(), WorldMeshError> {
    let x = x as f32;
    let y = y as f32 + 0.5;
    let iron = [0.12, 0.09, 0.06, PROP_MATERIAL];
    let amber = [0.92, 0.56, 0.18, town::GLOW];
    append_solid_box(
        vertices,
        [x + 0.02, y - 0.08, floor + 1.88],
        [x + 0.25, y + 0.08, floor + 1.94],
        iron,
    )?;
    append_solid_box(
        vertices,
        [x + 0.12, y - 0.12, floor + 1.60],
        [x + 0.34, y + 0.12, floor + 1.87],
        amber,
    )?;
    for z in [1.55, 1.87] {
        append_solid_box(
            vertices,
            [x + 0.09, y - 0.15, floor + z],
            [x + 0.37, y + 0.15, floor + z + 0.05],
            iron,
        )?;
    }
    for offset in [-0.12, 0.09] {
        append_solid_box(
            vertices,
            [x + 0.34, y + offset, floor + 1.60],
            [x + 0.37, y + offset + 0.03, floor + 1.87],
            iron,
        )?;
    }
    Ok(())
}

fn append_environment_prop(
    vertices: &mut Vec<f32>,
    x: usize,
    y: usize,
    floor: f32,
    tile: i32,
    depth: i32,
) -> Result<(), WorldMeshError> {
    match tile {
        // Palace statues are dwarf sculptures, not blocks with a tile graphic.
        25 | 26 if (16..=20).contains(&depth) => statue::append_dwarf(vertices, x, y, floor),
        // Sewers use both regional decoration variants for storage barrels.
        33 | 34 if (1..=5).contains(&depth) => append_profile(
            vertices,
            x,
            y,
            floor,
            &[
                ring(
                    crate::wood_props::BARREL_PROFILE[0].0,
                    crate::wood_props::BARREL_PROFILE[0].1,
                    WOOD,
                ),
                ring(
                    crate::wood_props::BARREL_PROFILE[1].0,
                    crate::wood_props::BARREL_PROFILE[1].1,
                    IRON,
                ),
                ring(
                    crate::wood_props::BARREL_PROFILE[2].0,
                    crate::wood_props::BARREL_PROFILE[2].1,
                    WOOD,
                ),
                ring(
                    crate::wood_props::BARREL_PROFILE[3].0,
                    crate::wood_props::BARREL_PROFILE[3].1,
                    IRON,
                ),
                ring(
                    crate::wood_props::BARREL_PROFILE[4].0,
                    crate::wood_props::BARREL_PROFILE[4].1,
                    WOOD,
                ),
                ring(
                    crate::wood_props::BARREL_PROFILE[5].0,
                    crate::wood_props::BARREL_PROFILE[5].1,
                    IRON,
                ),
                ring(
                    crate::wood_props::BARREL_PROFILE[6].0,
                    crate::wood_props::BARREL_PROFILE[6].1,
                    WOOD,
                ),
                ring(1.12, 0.0, WOOD),
            ],
            8,
        ),
        // Region decorations retain their original blocked cells and heights,
        // but stop sharing the same featureless proxy.
        33 | 34 if (6..=10).contains(&depth) => {
            regional_props::cage(vertices, x, y, floor, tile == 34)
        }
        33 | 34 if (11..=15).contains(&depth) => {
            regional_props::rail_frame(vertices, x, y, floor, tile == 34)
        }
        33 | 34 if (16..=20).contains(&depth) => regional_props::brazier(vertices, x, y, floor),
        // Stone pedestal with a stepped base and top.
        11 => append_profile(
            vertices,
            x,
            y,
            floor,
            &[
                ring(0.0, 0.36, STONE),
                ring(0.10, 0.36, STONE),
                ring(0.10, 0.25, STONE),
                ring(0.43, 0.25, STONE),
                ring(0.43, 0.34, STONE),
                ring(0.52, 0.34, STONE),
                ring(0.52, 0.0, STONE),
            ],
            4,
        ),
        // Open well: an actual interior, not a solid cube with a painted hole.
        24 => append_profile(
            vertices,
            x,
            y,
            floor,
            &[
                ring(0.0, 0.40, STONE),
                ring(0.52, 0.40, STONE),
                ring(0.62, 0.43, STONE),
                ring(0.62, 0.29, STONE),
                ring(0.12, 0.29, [0.04, 0.08, 0.09]),
                ring(0.12, 0.0, STONE),
            ],
            8,
        ),
        // Alchemy vessel with a lip and a recessed colored interior.
        28 => append_profile(
            vertices,
            x,
            y,
            floor,
            &[
                ring(0.0, 0.20, IRON),
                ring(0.25, 0.38, IRON),
                ring(0.68, 0.39, IRON),
                ring(0.82, 0.31, IRON),
                ring(0.92, 0.35, IRON),
                ring(0.92, 0.26, IRON),
                ring(0.76, 0.26, [0.16, 0.32, 0.20]),
                ring(0.76, 0.0, IRON),
            ],
            8,
        ),
        35 => append_profile(
            vertices,
            x,
            y,
            floor,
            &[
                ring(0.0, 0.21, CRYSTAL),
                ring(0.30, 0.30, CRYSTAL),
                ring(0.95, 0.23, CRYSTAL),
                ring(1.22, 0.0, CRYSTAL),
            ],
            6,
        ),
        // Mining boulders and demon-halls rubble get faceted rock silhouettes.
        36 | 33 | 34 if tile == 36 || (21..=25).contains(&depth) => append_profile(
            vertices,
            x,
            y,
            floor,
            &[
                ring(0.0, 0.24, STONE),
                ring(0.22, 0.40, STONE),
                ring(0.58, 0.31, STONE),
                ring(0.78, 0.12, STONE),
                ring(0.78, 0.0, STONE),
            ],
            7,
        ),
        _ => append_obstacle_box(vertices, x, y, floor, prop_height(tile), tile),
    }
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
        13 => crate::wood_props::BARRICADE_INSET,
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
        PROP_MATERIAL,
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
    fn sparse_levels_do_not_retain_capacity_for_solid_cells() {
        let (width, height) = (64, 64);
        let area = width * height;
        let mut solid = vec![true; area];
        let mut tiles = vec![4; area];
        // A small room surrounded by otherwise completely solid tiles.
        for y in 20..28 {
            for x in 20..28 {
                let i = y * width + x;
                solid[i] = false;
                tiles[i] = 1;
            }
        }
        let floors = vec![0.; area];
        let ceilings = vec![2.8; area];
        let mesh = build_campaign_grid_mesh(
            width,
            height,
            &solid,
            &tiles,
            &floors,
            &ceilings,
            &vec![None; area],
            3,
        )
        .unwrap();
        assert!(!mesh.is_empty());
        assert!(mesh.vertices.capacity() <= 64 * 24 * WORLD_VERTEX_STRIDE);
        assert!(mesh.door_panels.is_empty());

        // No open cells means no geometry and no vertex allocation at all.
        let empty = build_campaign_grid_mesh(
            width,
            height,
            &vec![true; area],
            &vec![4; area],
            &floors,
            &ceilings,
            &vec![None; area],
            3,
        )
        .unwrap();
        assert!(empty.is_empty());
        assert_eq!(empty.vertices.capacity(), 0);
    }

    #[test]
    fn finished_large_mesh_releases_spare_vertex_capacity() {
        let (width, height) = (64, 64);
        let area = width * height;
        let solid = open_room(width, height);
        let tiles: Vec<_> = solid.iter().map(|&wall| if wall { 4 } else { 1 }).collect();
        let mesh = build_campaign_grid_mesh(
            width,
            height,
            &solid,
            &tiles,
            &vec![0.; area],
            &vec![2.8; area],
            &vec![None; area],
            3,
        )
        .unwrap();
        assert_eq!(mesh.vertex_count(), 47_616);
        assert_eq!(mesh.vertices.capacity(), mesh.vertices.len());
    }

    #[test]
    fn tavern_wall_decor_is_not_generated_in_dungeons() {
        let (width, height) = (25, 19);
        let area = width * height;
        let mut solid = open_room(width, height);
        let mut tiles = vec![1; area];
        for (i, blocked) in solid.iter().enumerate() {
            if *blocked {
                tiles[i] = 4;
            }
        }
        for x in [18, 19] {
            solid[16 * width + x] = true;
            tiles[16 * width + x] = 4;
        }
        let floors = vec![0.0; area];
        let ceilings = vec![2.8; area];
        let stairs = vec![None; area];
        let town = build_campaign_grid_mesh(
            width, height, &solid, &tiles, &floors, &ceilings, &stairs, 0,
        )
        .unwrap();
        let dungeon = build_campaign_grid_mesh(
            width, height, &solid, &tiles, &floors, &ceilings, &stairs, 1,
        )
        .unwrap();
        assert!(town.vertex_count() > dungeon.vertex_count() + 100);
        assert_eq!(town.door_panels, dungeon.door_panels);
        assert!(!dungeon
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|v| v[11] == PROP_MATERIAL));
    }

    #[test]
    fn owner_posters_have_bounded_static_geometry() {
        for (palette, rows) in [
            (&owner_art::DZEK_PALETTE, &owner_art::DZEK_ROWS),
            (&owner_art::WINTER_PALETTE, &owner_art::WINTER_ROWS),
            (&owner_art::MOON_PALETTE, &owner_art::MOON_ROWS),
        ] {
            assert!(rows.iter().all(|row| {
                row.len() == 40 && row.bytes().all(|pixel| pixel.is_ascii_hexdigit())
            }));
            for east in [false, true] {
                let mut vertices = Vec::new();
                append_owner_poster(&mut vertices, [0.5, 0.5, 1.65], east, palette, rows).unwrap();
                assert!(!vertices.is_empty());
                assert!(vertices.len() <= 40 * 40 * 6 * WORLD_VERTEX_STRIDE);
                assert!(vertices.chunks_exact(WORLD_VERTEX_STRIDE).all(|v| {
                    (0.0..=1.0).contains(&v[0])
                        && (0.0..=1.0).contains(&v[1])
                        && (1.2..=2.1).contains(&v[2])
                        && v[11] == PROP_MATERIAL
                        && v.iter().all(|value| value.is_finite())
                }));
            }
        }
        assert!(owner_art::DZEK_PALETTE
            .iter()
            .any(|rgb| u16::from(rgb[1]) > 2 * u16::from(rgb[0])
                && u16::from(rgb[1]) > 2 * u16::from(rgb[2])));
    }

    #[test]
    fn tavern_art_is_bounded_and_opaque() {
        for x in [18, 19] {
            for y in [15, 16] {
                let mut vertices = Vec::new();
                append_tavern_wall_art(&mut vertices, x, y, 0.0).unwrap();
                assert!(vertices.len() > 100 * WORLD_VERTEX_STRIDE);
                assert!(vertices.chunks_exact(WORLD_VERTEX_STRIDE).all(|v| {
                    (x as f32..=x as f32 + 1.0).contains(&v[0])
                        && (y as f32 + 0.90..=y as f32 + 1.0).contains(&v[1])
                        && (1.1..=2.2).contains(&v[2])
                        && v[11] == PROP_MATERIAL
                        && v.iter().all(|value| value.is_finite())
                }));
            }
        }
    }

    #[test]
    fn town_furniture_uses_opaque_bounded_geometry_and_respects_tile_identity() {
        for (x, y, tile) in [
            (17, 3, 27),
            (3, 14, 13),
            (7, 14, 13),
            (17, 12, 13),
            (20, 16, 13),
            (21, 16, 13),
            (17, 14, 25),
            (21, 14, 25),
        ] {
            let mut vertices = Vec::new();
            assert!(append_town_furniture(&mut vertices, x, y, 0.25, tile).unwrap());
            assert!(vertices.len() >= 4 * 36 * WORLD_VERTEX_STRIDE);
            assert!(vertices.chunks_exact(WORLD_VERTEX_STRIDE).all(|v| {
                (x as f32..=x as f32 + 1.0).contains(&v[0])
                    && (y as f32..=y as f32 + 1.0).contains(&v[1])
                    && (0.25..=2.1).contains(&v[2])
                    && v[11] == PROP_MATERIAL
                    && v.iter().all(|value| value.is_finite())
            }));
        }
        let mut vertices = Vec::new();
        assert!(!append_town_furniture(&mut vertices, 17, 3, 1.0, 25).unwrap());
        assert!(!append_town_furniture(&mut vertices, 12, 35, 0.0, 25).unwrap());
        assert!(vertices.is_empty());
    }

    #[test]
    fn surface_car_is_one_bounded_mesh_and_never_a_dungeon_prop() {
        let (width, height) = (25, 19);
        let area = width * height;
        let mut solid = open_room(width, height);
        let mut tiles = vec![1; area];
        for (index, blocked) in solid.iter().enumerate() {
            if *blocked {
                tiles[index] = 4;
            }
        }
        let floors = vec![0.0; area];
        let ceilings = vec![2.8; area];
        let stairs = vec![None; area];
        for y in 4..6 {
            for x in 10..14 {
                solid[y * width + x] = true;
                tiles[y * width + x] = 23;
            }
        }
        let mesh = build_campaign_grid_mesh(
            width, height, &solid, &tiles, &floors, &ceilings, &stairs, 0,
        )
        .unwrap();
        let car = mesh.vertices.chunks_exact(WORLD_VERTEX_STRIDE).filter(|v| {
            v[11] == 0.74 && v[0] >= 10.0 && v[0] <= 14.0 && v[1] >= 4.0 && v[1] <= 6.0
        });
        let points: Vec<_> = car.collect();
        let upload = mesh.write_upload(width, &tiles, &tiles, |_, _| true);
        assert_eq!(upload, Some(points.len()));
        assert!(points.len() > 500 && points.len() < 2500);
        assert!(points.iter().all(|v| v.iter().all(|x| x.is_finite())));
        assert!(points.iter().all(|v| v[2] >= -0.001 && v[2] < 1.5));
        for side in [-1.0_f32, 1.0] {
            let stripe_vertices = points
                .iter()
                .filter(|v| {
                    // Only the stripes use this exact off-white color.
                    v[8..11] == CAR_WHITE[..3] && v[4] == side
                })
                .count();
            assert_eq!(
                stripe_vertices,
                3 * 6,
                "exactly three distinct stripe quads per side"
            );
        }
        // Each connected draw triangle has meaningful area and its supplied
        // normal points in the same direction as GLES front-face winding.
        for triangle in points.chunks_exact(3) {
            let a = [triangle[0][0], triangle[0][1], triangle[0][2]];
            let b = [triangle[1][0], triangle[1][1], triangle[1][2]];
            let c = [triangle[2][0], triangle[2][1], triangle[2][2]];
            let normal = [triangle[0][3], triangle[0][4], triangle[0][5]];
            assert!(dot(cross(subtract(b, a), subtract(c, a)), normal) > 0.0000001);
        }
        // The tire silhouette touches ground, rather than floating above it.
        for (x, y) in [(10.84, 4.2), (13.12, 4.2), (10.84, 5.8), (13.12, 5.8)] {
            assert!(points.iter().any(|v| {
                (v[0] - x).abs() < 0.01 && (v[1] - y).abs() < 0.03 && v[2].abs() < 0.001
            }));
        }
        assert!(points.iter().any(|v| v[8] == CAR_GLASS[0]));
        let dungeon = build_campaign_grid_mesh(
            width, height, &solid, &tiles, &floors, &ceilings, &stairs, 1,
        )
        .unwrap();
        assert!(!dungeon
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|v| { v[11] == 0.74 && v[8] == CAR_WHITE[0] }));
    }

    #[test]
    fn expanded_surface_moves_the_car_to_the_southern_bay() {
        for height in [31, 51] {
            let width = 25;
            let area = width * height;
            let mut solid = open_room(width, height);
            let mut tiles = vec![1; area];
            for (index, blocked) in solid.iter().enumerate() {
                if *blocked {
                    tiles[index] = 4;
                }
            }
            let floors = vec![0.0; area];
            let ceilings = vec![2.8; area];
            let stairs = vec![None; area];
            for y in 22..24 {
                for x in 10..14 {
                    solid[y * width + x] = true;
                    tiles[y * width + x] = 23;
                }
            }
            let mesh = build_campaign_grid_mesh(
                width, height, &solid, &tiles, &floors, &ceilings, &stairs, 0,
            )
            .unwrap();
            let car: Vec<_> = mesh
                .vertices
                .chunks_exact(WORLD_VERTEX_STRIDE)
                .filter(|v| v[11] == 0.74)
                .collect();
            assert!(car.len() > 500 && car.len() < 2500);
            assert!(car
                .iter()
                .all(|v| { (10.0..=14.0).contains(&v[0]) && (22.0..=24.0).contains(&v[1]) }));
            let dungeon = build_campaign_grid_mesh(
                width, height, &solid, &tiles, &floors, &ceilings, &stairs, 1,
            )
            .unwrap();
            assert!(!dungeon
                .vertices
                .chunks_exact(WORLD_VERTEX_STRIDE)
                .any(|v| v[11] == 0.74));
        }
    }

    #[test]
    fn door_leaf_axis_is_perpendicular_to_the_passage() {
        let width = 7;
        let height = 7;
        let door_x = 3;
        let door_y = 3;

        // North/south walls form an east/west passage: the leaf spans Y.
        let mut east_west_corridor = vec![false; width * height];
        east_west_corridor[(door_y - 1) * width + door_x] = true;
        east_west_corridor[(door_y + 1) * width + door_x] = true;
        let mut east_west_solid = vec![false; width * height];
        east_west_solid[(door_y - 1) * width + door_x] = true;
        east_west_solid[(door_y + 1) * width + door_x] = true;
        assert!(door_runs_along_y(
            &east_west_corridor,
            &east_west_solid,
            width,
            height,
            door_x,
            door_y
        ));

        // West/east walls form a north/south passage: the leaf spans X.
        let mut north_south_corridor = vec![false; width * height];
        north_south_corridor[door_y * width + door_x - 1] = true;
        north_south_corridor[door_y * width + door_x + 1] = true;
        let mut north_south_solid = vec![false; width * height];
        north_south_solid[door_y * width + door_x - 1] = true;
        north_south_solid[door_y * width + door_x + 1] = true;
        assert!(!door_runs_along_y(
            &north_south_corridor,
            &north_south_solid,
            width,
            height,
            door_x,
            door_y
        ));

        // The same decision must work when the neighbouring walls are
        // ordinary blocking tiles that are not full-height wall materials.
        assert!(door_runs_along_y(
            &vec![false; width * height],
            &east_west_solid,
            width,
            height,
            door_x,
            door_y
        ));
        assert!(!door_runs_along_y(
            &vec![false; width * height],
            &north_south_solid,
            width,
            height,
            door_x,
            door_y
        ));
    }

    fn triangles_with_material(
        mesh: &WorldMesh,
        material: [f32; 4],
    ) -> impl Iterator<Item = &[f32]> {
        mesh.vertices
            .chunks_exact(3 * WORLD_VERTEX_STRIDE)
            .filter(move |triangle| triangle[8..12] == material)
    }

    #[test]
    fn stairs_are_closed_to_their_surrounding_floors_on_all_sides() {
        let width = 5;
        let height = 5;
        let center = 2 + 2 * width;
        let solid = vec![false; width * height];
        let tiles = vec![1; width * height];
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];

        for (direction, up) in [
            (StairDirection::PositiveX, [1.0, 0.0, 0.0]),
            (StairDirection::NegativeX, [-1.0, 0.0, 0.0]),
            (StairDirection::PositiveY, [0.0, 1.0, 0.0]),
            (StairDirection::NegativeY, [0.0, -1.0, 0.0]),
        ] {
            let mut profiles = vec![None; width * height];
            profiles[center] = Some(StairProfile::five_steps(direction));

            let mesh = build_grid_mesh_with_stairs(
                width, height, &solid, &tiles, &floors, &ceilings, &profiles,
            )
            .unwrap();

            assert_eq!(
                triangles_with_material(&mesh, stairs::TREAD_STONE).count(),
                5 * 2
            );
            let mut front = 0;
            let mut back = 0;
            let mut side = 0;
            for face in triangles_with_material(&mesh, stairs::RISER_STONE) {
                let v = face.chunks_exact(WORLD_VERTEX_STRIDE).collect::<Vec<_>>();
                let pos = |i: usize| [v[i][0], v[i][1], v[i][2]];
                let normal = [v[0][3], v[0][4], v[0][5]];
                let area_vector = cross(subtract(pos(1), pos(0)), subtract(pos(2), pos(0)));
                // The GLES world pass culls back faces. Every riser and side
                // must face the visible air, not the inside of the stairs.
                assert!(dot(area_vector, normal) > 0.0);
                match dot(normal, up) {
                    -1.0 => front += 1,
                    1.0 => {
                        back += 1;
                        assert!(v.iter().any(|vertex| vertex[2] == 0.0));
                        assert!(v.iter().any(|vertex| vertex[2] == 1.0));
                    }
                    _ => side += 1,
                }
            }
            assert_eq!(front, 5 * 2, "four internal risers plus the low entrance");
            assert_eq!(back, 2, "high end must not be a hole when seen from behind");
            assert_eq!(side, 5 * 2 * 2, "both sides close to the room floor");
        }
    }

    #[test]
    fn tengu_exit_rim_matches_real_treads_and_wide_flight_has_no_middle_seam() {
        let width = 32;
        let height = 32;
        let mut tiles = vec![4; width * height];
        let mut solid = vec![true; width * height];
        let mut floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];
        let mut profiles = vec![None; width * height];
        // PrisonBossLevel's endMap: two exit columns between a chasm on
        // the west and a wall on the east, with a dry landing to the north.
        for (y, row) in [
            (14, [0, 1, 1]),
            (15, [0, 8, 8]),
            (16, [0, 8, 8]),
            (17, [0, 8, 8]),
            (18, [0, 0, 0]),
        ] {
            for (x, tile) in (21..=23).zip(row) {
                let cell = y * width + x;
                tiles[cell] = tile;
                // FPS collision treats campaign pits as blocked until a jump.
                solid[cell] = tile == 0;
                if tile == 8 {
                    floors[cell] = -((y - 14) as f32) * (0.4 / 3.0);
                    profiles[cell] = Some(StairProfile {
                        direction: StairDirection::NegativeY,
                        step_count: 5,
                        rise_per_step: 0.4 / 15.0,
                    });
                }
            }
        }
        let field = dungeon_core::terrain_height::HeightField::new(
            width,
            height,
            floors.clone(),
            ceilings.clone(),
            profiles.clone(),
        )
        .unwrap();
        let mesh = build_campaign_grid_mesh(
            width, height, &solid, &tiles, &floors, &ceilings, &profiles, 10,
        )
        .unwrap();

        let side = triangles_with_material(&mesh, stairs::PIT_STONE)
            .filter(|triangle| {
                triangle
                    .chunks_exact(WORLD_VERTEX_STRIDE)
                    .all(|v| v[0] == 22.0 && (15.0..=18.0).contains(&v[1]) && v[3] == -1.0)
            })
            .collect::<Vec<_>>();
        assert_eq!(side.len(), 3 * 5 * 2);
        for face in side {
            let v = face.chunks_exact(WORLD_VERTEX_STRIDE).collect::<Vec<_>>();
            let y_min = v.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
            let y_max = v.iter().map(|v| v[1]).fold(f32::NEG_INFINITY, f32::max);
            let top = v.iter().map(|v| v[2]).fold(f32::NEG_INFINITY, f32::max);
            let tread = field
                .floor_at(22.001, (y_min + y_max) * 0.5)
                .unwrap()
                .height;
            assert!(
                (top - tread).abs() < 0.0001,
                "pit rim must not cover visible treads"
            );
            assert!(
                v.iter().any(|vertex| vertex[2] == -3.5),
                "pit wall must close down to the basin"
            );
        }
        assert!(
            !triangles_with_material(&mesh, stairs::RISER_STONE).any(|triangle| {
                triangle
                    .chunks_exact(WORLD_VERTEX_STRIDE)
                    .all(|v| v[0] == 23.0)
            }),
            "equal-height adjacent stair strips must not emit a middle wall"
        );
    }

    #[test]
    fn closed_and_open_door_tiles_emit_distinct_visible_wooden_panels() {
        let width = 5;
        let height = 5;
        let mut solid = open_room(width, height);
        let mut tiles = vec![1; width * height];
        for cell in 0..tiles.len() {
            if solid[cell] {
                tiles[cell] = 4;
            }
        }
        let door = 2 * width + 2;
        solid[door] = true;
        tiles[door] = 5;
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];

        let closed = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings)
            .expect("closed door mesh should build");
        let closed_wood_vertices = closed
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|vertex| {
                (vertex[8] - DOOR_FRAME_WOOD[0]).abs() < 0.0001
                    && (vertex[9] - DOOR_FRAME_WOOD[1]).abs() < 0.0001
                    && (vertex[10] - DOOR_FRAME_WOOD[2]).abs() < 0.0001
            })
            .count();
        assert!(
            closed_wood_vertices >= 36,
            "closed door must retain static jamb and lintel geometry"
        );
        assert_eq!(closed.door_panels.len(), 1);
        assert!(!closed.door_panels[0].initially_open);
        let door_x = (door % width) as f32;
        let door_y = (door / width) as f32;
        let stone_faces_across_doorway = closed
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|vertex| {
                (vertex[0] - door_x).abs() < 0.0001
                    && vertex[3].abs() > 0.99
                    && vertex[1] >= door_y
                    && vertex[1] <= door_y + 1.0
                    && vertex[2] > 0.05
                    && vertex[2] < 2.7
            })
            .count();
        assert_eq!(
            stone_faces_across_doorway, 0,
            "neighboring stone edges must not cover the recessed door panel"
        );

        solid[door] = false;
        tiles[door] = 6;
        let open = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings)
            .expect("open door mesh should build");
        assert_eq!(open.door_panels.len(), 1);
        assert!(
            open.door_panels[0].initially_open,
            "open door leaf remains in the independent animated-door list"
        );
        assert_eq!(
            closed.vertices, open.vertices,
            "opening a door must not change static world geometry"
        );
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
    fn chasm_adjacent_to_solid_wall_has_above_rim_occlusion() {
        let width = 4;
        let height = 3;
        let mut solid = vec![true; width * height];
        let mut tiles = vec![4; width * height];
        tiles[width + 1] = 0;
        tiles[width + 3] = 1;
        solid[width + 3] = false;
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];
        let mesh = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();
        assert!(
            mesh.vertices.chunks_exact(WORLD_VERTEX_STRIDE).any(|v| {
                (v[0] - 2.0).abs() < 0.001
                    && v[1] >= 1.0
                    && v[1] <= 2.0
                    && v[2] > 2.7
                    && v[3] < -0.9
            }),
            "the wall behind the pit must extend up to the ceiling"
        );
    }

    #[test]
    fn adjacent_chasms_do_not_emit_duplicate_internal_side_walls() {
        let width = 4;
        let height = 3;
        let solid = vec![true; width * height];
        let mut tiles = vec![4; width * height];
        let left = width + 1;
        let right = width + 2;
        tiles[left] = 0;
        tiles[right] = 0;
        let floors = vec![0.0; width * height];
        let ceilings = vec![2.8; width * height];

        let mesh = build_grid_mesh(width, height, &solid, &tiles, &floors, &ceilings).unwrap();
        let internal_faces = mesh
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|vertex| {
                (vertex[0] - 2.0).abs() < 0.0001
                    && vertex[1] >= 1.0
                    && vertex[1] <= 2.0
                    && vertex[2] < -0.001
                    && vertex[3].abs() > 0.9
            })
            .count();
        assert_eq!(internal_faces, 0, "shared pit walls must not overlap");
    }

    #[test]
    fn sewer_barrel_has_bulging_sides_rims_and_opaque_material_marker() {
        let mut vertices = Vec::new();
        append_environment_prop(&mut vertices, 1, 2, 0.0, 33, 1).unwrap();
        let verts: Vec<_> = vertices.chunks_exact(WORLD_VERTEX_STRIDE).collect();
        assert!(verts.len() > 30);
        assert!(verts.iter().all(|v| v[11] == PROP_MATERIAL));
        assert!(verts.iter().any(|v| v[3].abs() > 0.1 && v[4].abs() > 0.1));
        assert!(verts.iter().any(|v| v[2] == 1.12 && v[5] > 0.99));
        assert!(verts.iter().any(|v| v[8] == IRON[0]));
        assert!(verts.iter().any(|v| v[8] == WOOD[0]));
        assert!(verts
            .iter()
            .all(|v| v[0] > 1.0 && v[0] < 2.0 && v[1] > 2.0 && v[1] < 3.0));

        let mut prison = Vec::new();
        append_environment_prop(&mut prison, 1, 2, 0.0, 33, 6).unwrap();
        // Same terrain ID in the prison must produce the region's cage,
        // never a sewer barrel or the old generic solid proxy.
        let mut expected = Vec::new();
        regional_props::cage(&mut expected, 1, 2, 0.0, false).unwrap();
        assert_eq!(prison, expected);
        assert_ne!(prison, vertices);
    }

    #[test]
    fn well_has_an_inward_facing_wall_and_recessed_bottom() {
        let mut vertices = Vec::new();
        append_environment_prop(&mut vertices, 0, 0, 0.0, 24, 1).unwrap();
        assert!(vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|v| { (v[0] - 0.5) * v[3] + (v[1] - 0.5) * v[4] < -0.1 }));
        assert!(vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .any(|v| { v[2] == 0.12 && v[5] > 0.99 && v[0] == 0.5 && v[1] == 0.5 }));
    }

    #[test]
    fn campaign_region_props_render_on_existing_cells_and_survive_atlas_upload() {
        let solid = [true, true, true, true, true, true, true, false, true];
        let floors = [0.5; 9];
        let ceilings = [3.3; 9];
        let stairs = [None; 9];
        for (depth, tile, expected_flame) in [
            (6, 33, 0),
            (6, 34, 0),
            (11, 33, 0),
            (11, 34, 0),
            (16, 33, 54),
            (16, 34, 54),
        ] {
            let tiles = [4, 4, 4, 4, tile, 4, 4, 1, 4];
            let mesh =
                build_campaign_grid_mesh(3, 3, &solid, &tiles, &floors, &ceilings, &stairs, depth)
                    .unwrap();
            let mut upload = Vec::new();
            assert_eq!(
                mesh.write_upload(3, &tiles, &tiles, |_, page| {
                    upload.extend_from_slice(page);
                    true
                }),
                Some(0)
            );
            let mut props = 0;
            let mut flame = 0;
            for (source, dest) in mesh
                .vertices
                .chunks_exact(WORLD_VERTEX_STRIDE)
                .zip(upload.chunks_exact(WORLD_VERTEX_STRIDE))
            {
                if source[11] == regional_props::FLAME {
                    flame += 1;
                    assert_eq!(source, dest);
                } else if source[11] == PROP_MATERIAL {
                    props += 1;
                    assert_eq!(&source[..11], &dest[..11]);
                    assert_eq!(dest[11], 1.);
                } else {
                    continue;
                }
                assert!(source[0] > 1. && source[0] < 2. && source[1] > 1. && source[1] < 2.);
            }
            assert_eq!(flame, expected_flame);
            assert!(props > 100);
            let mut direct = vec![0.; upload.len()];
            assert_eq!(
                mesh.write_upload_into(3, &tiles, &tiles, &mut direct, &mut []),
                Some(())
            );
            assert_eq!(direct, upload);
        }
    }

    #[test]
    fn campaign_bookshelf_replaces_proxy_and_keeps_opaque_material_in_upload() {
        let solid = [true, true, true, true, true, true, true, false, true];
        let tiles = [4, 4, 4, 4, 27, 4, 4, 1, 4];
        let floors = [0.6; 9];
        let ceilings = [3.4; 9];
        let stairs = [None; 9];
        let mesh =
            build_campaign_grid_mesh(3, 3, &solid, &tiles, &floors, &ceilings, &stairs, 6).unwrap();
        let props: Vec<_> = mesh
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .filter(|v| v[11] == PROP_MATERIAL)
            .collect();
        assert_eq!(props.len(), 12 * 36);
        assert!(props.iter().all(|v| v[0] > 1.0
            && v[0] < 2.0
            && v[1] > 1.0
            && v[1] < 2.0
            && v[2] >= 0.6
            && v[2] <= 2.421));
        let mut uploaded = Vec::new();
        assert_eq!(
            mesh.write_upload(3, &tiles, &tiles, |_, page| {
                uploaded.extend_from_slice(page);
                true
            }),
            Some(0)
        );
        for (source, dest) in mesh
            .vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .zip(uploaded.chunks_exact(WORLD_VERTEX_STRIDE))
        {
            if source[11] == PROP_MATERIAL {
                assert_eq!(&source[..11], &dest[..11]);
                assert_eq!(dest[11], 1.0);
            }
        }
        // Legacy town fallback is not silently replaced.
        let legacy =
            build_campaign_grid_mesh(3, 3, &solid, &tiles, &floors, &ceilings, &stairs, 0).unwrap();
        assert!(mesh.vertex_count() > legacy.vertex_count());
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
    fn water_uses_one_surface_without_a_duplicate_raised_decal() {
        let mut vertices = Vec::new();
        append_floor_detail(&mut vertices, 2, 3, 0.0, 29).unwrap();
        assert!(vertices.is_empty());
        append_floor(&mut vertices, 2, 3, 0.0, floor_color(29)).unwrap();
        assert_eq!(vertices.len(), 6 * WORLD_VERTEX_STRIDE);
        assert!(vertices
            .chunks_exact(WORLD_VERTEX_STRIDE)
            .all(|vertex| vertex[2] == 0.0));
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
}
