// SPDX-License-Identifier: GPL-3.0-or-later
//
// Level-level field-of-view composition adapted from Shattered Pixel Dungeon
// Level.java and Char.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Shattered Pixel Dungeon portions:
// Copyright (C) 2014-2026 Evan Debenham

//! Pure logical-grid visibility composition.
//!
//! This module combines the legacy recursive shadowcaster with the gameplay
//! rules layered on top of it: blindness/shadows, Warden grass transparency,
//! shrouding smoke, rounded discoverable areas, Spirit Hawk scouting, mind
//! vision, awareness effects, and shared ally vision.
//!
//! It does not read rendering state, sprites, Android APIs, save bundles, or
//! global game objects. The application adapter supplies a snapshot of the
//! logical dungeon and status effects. Shared-vision actors must have their
//! own field-of-view snapshots computed before this function is called.
//!
//! Tile coordinates remain integer grid coordinates. No projection, elevation,
//! or screen-space position is stored or consulted here.

use crate::geometry::PointI;
use crate::grid::{GridError, GridSize};
use crate::shadow_casting::{cast_shadow, ShadowCastError, MAX_SHADOW_DISTANCE};

/// Character alignment relative to the player.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Alignment {
    Enemy,
    Neutral,
    Ally,
}

/// Character type checks needed by the legacy visibility rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CharacterKind {
    Other,
    Warden,
    SoiledFist,
    GnollGeomancer,
    SpiritHawk,
}

/// Hero class affects Divine Sense radius.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeroClass {
    Other,
    Cleric,
}

/// Terrain types that have special line-of-sight behavior.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TerrainKind {
    #[default]
    Other,
    HighGrass,
    FurrowedGrass,
}

/// Mob flags used by the hero's mind-vision pass.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MobFlags {
    /// A neutral mimic that is currently hiding as scenery.
    pub stealthy_neutral_mimic: bool,
    /// Functionally an object or piece of scenery, not a mind-vision target.
    pub object: bool,
    /// This actor contributes its own FOV to the hero's shared vision.
    ///
    /// The adapter sets this for wards, the regrowth lotus, the Spirit Hawk,
    /// and powered allies.
    pub shares_vision: bool,
}

/// A mob in the current level snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MobVision {
    pub id: u32,
    pub position: usize,
    pub alignment: Alignment,
    pub flags: MobFlags,
}

/// Hero-only visibility effects and talent values.
///
/// An empty `mind_vision_distances` means the hero has no MindVision buff.
/// Each value is the distance contributed by one active MindVision instance.
/// `powered_ally_position` must only be supplied when that ally currently has
/// the DivineSense tracker, matching PowerOfMany.getPoweredAlly() filtering.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeroVision {
    pub class: HeroClass,
    pub farsight_points: i32,
    pub eagle_eye_points: i32,
    pub heightened_senses_points: i32,
    pub divine_sense_points: i32,
    pub mind_vision_distances: Vec<i32>,
    pub magical_sight_distance: Option<i32>,
    pub divine_sense_active: bool,
    pub awareness_active: bool,
    pub powered_ally_position: Option<usize>,
}

/// The character whose FOV is being updated.
#[derive(Clone, Debug, PartialEq)]
pub struct VisionCharacter {
    pub position: usize,
    pub alive: bool,
    pub blind: bool,
    pub shadows: bool,
    pub alignment: Alignment,
    pub kind: CharacterKind,
    pub view_distance: f32,
    pub eye_of_newt_vision_multiplier: f32,
    pub eye_of_newt_mind_vision_range: i32,
    /// Present only when the viewer is the hero.
    pub hero: Option<HeroVision>,
}

/// A heap in the current level. The returned result identifies heaps that
/// should be marked seen by the application adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeapVision {
    pub position: usize,
    pub seen: bool,
}

/// Talisman character-awareness effect, stored as a stable actor ID.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharacterAwareness {
    pub character_id: u32,
}

/// Minimal actor data needed to resolve CharAwareness IDs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KnownCharacter {
    pub id: u32,
    pub position: usize,
    pub alive: bool,
    pub object: bool,
}

/// Talisman awareness of a heap at a particular depth and branch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeapAwareness {
    pub position: usize,
    pub depth: i32,
    pub branch: i32,
}

/// A temporary area revealed on a particular depth and branch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevealedArea {
    pub position: usize,
    pub depth: i32,
    pub branch: i32,
}

/// Precomputed FOV from an actor whose vision is shared with the hero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SharedFieldOfView<'a> {
    pub actor_id: u32,
    pub cells: &'a [bool],
}

/// Immutable input snapshot for one Level.updateFieldOfView operation.
pub struct VisibilityContext<'a> {
    pub grid: GridSize,
    pub viewer: &'a VisionCharacter,
    pub line_of_sight_blocking: &'a [bool],
    pub terrain: &'a [TerrainKind],
    pub smoke_volume: &'a [u16],
    pub discoverable: &'a [bool],
    pub mining_level: bool,
    pub fungi_quest: bool,
    /// Talent value belongs to the dungeon hero even when a Spirit Hawk is
    /// the viewer.
    pub hero_eagle_eye_points: i32,
    pub mobs: &'a [MobVision],
    pub heaps: &'a [HeapVision],
    pub character_awareness: &'a [CharacterAwareness],
    pub known_characters: &'a [KnownCharacter],
    pub heap_awareness: &'a [HeapAwareness],
    pub revealed_areas: &'a [RevealedArea],
    pub shared_field_of_view: &'a [SharedFieldOfView<'a>],
    pub current_depth: i32,
    pub current_branch: i32,
}

/// Result of a visibility update.
///
/// `mind_vision_enemies` contains stable mob IDs that are visible only through
/// mind vision (before the mind-vision mask is merged into the returned FOV).
/// `newly_seen_heaps` contains indices into the input `heaps` slice.
#[derive(Clone, Debug, PartialEq)]
pub struct VisibilityResult {
    pub field_of_view: Vec<bool>,
    pub mind_vision_enemies: Vec<u32>,
    pub newly_seen_heaps: Vec<usize>,
}

/// Visibility input or integration errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VisibilityError {
    BufferLengthMismatch {
        buffer: &'static str,
        expected: usize,
        actual: usize,
    },
    PositionOutOfBounds {
        field: &'static str,
        position: usize,
    },
    SenseRangeOutOfBounds {
        range: i32,
    },
    MissingSharedFieldOfView {
        actor_id: u32,
    },
    SharedFieldOfViewLengthMismatch {
        actor_id: u32,
        expected: usize,
        actual: usize,
    },
    ShadowCast(ShadowCastError),
}

impl core::fmt::Display for VisibilityError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::BufferLengthMismatch {
                buffer,
                expected,
                actual,
            } => write!(
                f,
                "{buffer} has {actual} cells; expected {expected}"
            ),
            Self::PositionOutOfBounds { field, position } => {
                write!(f, "{field} position {position} is outside the grid")
            }
            Self::SenseRangeOutOfBounds { range } => write!(
                f,
                "rounded discoverable sense range {range} is outside 0..={MAX_SHADOW_DISTANCE}"
            ),
            Self::MissingSharedFieldOfView { actor_id } => write!(
                f,
                "shared-vision actor {actor_id} has no precomputed field-of-view snapshot"
            ),
            Self::SharedFieldOfViewLengthMismatch {
                actor_id,
                expected,
                actual,
            } => write!(
                f,
                "shared-vision actor {actor_id} FOV has {actual} cells; expected {expected}"
            ),
            Self::ShadowCast(error) => write!(f, "shadowcasting failed: {error}"),
        }
    }
}

impl std::error::Error for VisibilityError {}

impl From<ShadowCastError> for VisibilityError {
    fn from(value: ShadowCastError) -> Self {
        Self::ShadowCast(value)
    }
}

impl From<GridError> for VisibilityError {
    fn from(value: GridError) -> Self {
        match value {
            GridError::IndexOutOfBounds => Self::PositionOutOfBounds {
                field: "grid",
                position: usize::MAX,
            },
            _ => Self::BufferLengthMismatch {
                buffer: "grid",
                expected: 1,
                actual: 0,
            },
        }
    }
}

/// Reproduce Java Math.round(float): floor(value + 0.5), with int saturation.
fn java_round_to_i32(value: f32) -> i32 {
    if value.is_nan() {
        return 0;
    }
    let rounded = (f64::from(value) + 0.5).floor();
    if rounded <= i32::MIN as f64 {
        i32::MIN
    } else if rounded >= i32::MAX as f64 {
        i32::MAX
    } else {
        rounded as i32
    }
}

/// The circular discoverable-area table used by ShadowCaster.rounding.
fn rounded_row_limit(distance: usize, row: usize) -> usize {
    if row == 0 {
        return 0;
    }
    if distance == 2 && row == 2 {
        // Java deliberately fills the range-two diagonal corners.
        return 2;
    }

    let d = distance as f64;
    let r = row as f64;
    let projected = d * (r / (d + 0.5)).asin().cos();
    row.min(projected.round() as usize)
}

/// Convert the per-row rounding table to the horizontal copy radius used by
/// Level.updateFieldOfView. The legacy table is symmetric in the Y axis.
fn discoverable_horizontal_radius(distance: usize, row: usize) -> usize {
    let target = rounded_row_limit(distance, row);
    if target < row {
        return target;
    }

    let mut radius = distance;
    while radius > 0 && rounded_row_limit(distance, radius) < target {
        radius -= 1;
    }
    radius
}

fn checked_position(
    grid: GridSize,
    field: &'static str,
    position: usize,
) -> Result<(usize, usize), VisibilityError> {
    grid.coordinates_of(position)
        .ok_or(VisibilityError::PositionOutOfBounds { field, position })
}

fn chebyshev_distance(grid: GridSize, a: usize, b: usize) -> usize {
    let (ax, ay) = grid.coordinates_of(a).expect("validated position");
    let (bx, by) = grid.coordinates_of(b).expect("validated position");
    ax.abs_diff(bx).max(ay.abs_diff(by))
}

/// Set a cell and its eight valid neighbours, matching PathFinder.NEIGHBOURS9.
fn reveal_neighbourhood(
    grid: GridSize,
    fov: &mut [bool],
    position: usize,
) -> Result<(), VisibilityError> {
    if grid.coordinates_of(position).is_none() {
        return Err(VisibilityError::PositionOutOfBounds {
            field: "revealed area",
            position,
        });
    }
    fov[position] = true;
    for neighbour in grid
        .neighbors8(position)
        .expect("position checked before neighbour lookup")
        .into_iter()
        .flatten()
    {
        fov[neighbour] = true;
    }
    Ok(())
}

fn validate_lengths(context: &VisibilityContext<'_>) -> Result<(), VisibilityError> {
    let expected = context.grid.area();
    for (name, actual) in [
        ("line-of-sight blocking", context.line_of_sight_blocking.len()),
        ("terrain", context.terrain.len()),
        ("smoke volume", context.smoke_volume.len()),
        ("discoverable", context.discoverable.len()),
    ] {
        if actual != expected {
            return Err(VisibilityError::BufferLengthMismatch {
                buffer: name,
                expected,
                actual,
            });
        }
    }
    Ok(())
}

/// Calculate the complete logical field-of-view for one actor.
///
/// The operation follows Level.updateFieldOfView's ordering:
/// 1. ordinary line-of-sight with grass/smoke overrides;
/// 2. blind/shadowed discoverable cells and MindVision/MagicalSight rounding;
/// 3. Spirit Hawk Eagle Eye scouting;
/// 4. hero mind vision, awareness, shared vision, and newly seen heaps.
///
/// The adapter supplies the actor/buff/talent facts as a snapshot. It should
/// call this once for each shared-vision actor first, then provide those FOV
/// buffers through `shared_field_of_view` when updating the hero.
pub fn update_field_of_view(
    context: &VisibilityContext<'_>,
) -> Result<VisibilityResult, VisibilityError> {
    validate_lengths(context)?;
    let grid = context.grid;
    let viewer = context.viewer;
    let expected = grid.area();
    let (cx, cy) = checked_position(grid, "viewer", viewer.position)?;

    for mob in context.mobs {
        checked_position(grid, "mob", mob.position)?;
    }
    for heap in context.heaps {
        checked_position(grid, "heap", heap.position)?;
    }

    let sighted = !viewer.blind && !viewer.shadows && viewer.alive;
    let mut field_of_view = vec![false; expected];

    if sighted {
        // Copy only because character-specific rules modify line-of-sight.
        // The source level map remains immutable and is reused by all actors.
        let mut blocking = context.line_of_sight_blocking.to_vec();

        // Warden, Soiled Fist, and Gnoll Geomancer see through high grass,
        // except during the Mining Level fungi quest.
        let can_see_through_grass = (!context.mining_level || !context.fungi_quest)
            && matches!(
                viewer.kind,
                CharacterKind::Warden
                    | CharacterKind::SoiledFist
                    | CharacterKind::GnollGeomancer
            );
        if can_see_through_grass {
            for (index, terrain) in context.terrain.iter().enumerate() {
                if matches!(
                    terrain,
                    TerrainKind::HighGrass | TerrainKind::FurrowedGrass
                ) {
                    blocking[index] = false;
                }
            }
        }

        // Allies and Gnoll Geomancers can see through the shrouding smoke.
        if viewer.alignment != Alignment::Ally
            && viewer.kind != CharacterKind::GnollGeomancer
        {
            for (index, volume) in context.smoke_volume.iter().enumerate() {
                if !blocking[index] && *volume > 0 {
                    blocking[index] = true;
                }
            }
        }

        let mut view_distance = viewer.view_distance;
        if let Some(hero) = &viewer.hero {
            view_distance *= 1.0 + 0.25 * hero.farsight_points as f32;
            view_distance *= viewer.eye_of_newt_vision_multiplier;
        }
        let distance = java_round_to_i32(view_distance);
        cast_shadow(
            grid,
            PointI::new(cx as i32, cy as i32),
            &mut field_of_view,
            &blocking,
            distance,
        )?;
    }

    // Level copies the rounded discoverable mask into the actor's FOV when
    // blind/shadowed or when mind-vision radius exceeds one.
    let mut sense = 1_i32;
    if viewer.alive {
        if let Some(hero) = &viewer.hero {
            if let Some(distance) = hero.mind_vision_distances.iter().copied().max() {
                sense = sense.max(distance);
            }
            if let Some(distance) = hero.magical_sight_distance {
                sense = sense.max(distance);
            }
        }
    }
    if !sighted || sense > 1 {
        if !(0..=MAX_SHADOW_DISTANCE as i32).contains(&sense) {
            return Err(VisibilityError::SenseRangeOutOfBounds { range: sense });
        }
        let sense = sense as usize;
        let y_start = cy.saturating_sub(sense);
        let y_end = (cy + sense).min(grid.height() - 1);
        for y in y_start..=y_end {
            let row = cy.abs_diff(y);
            let radius = discoverable_horizontal_radius(sense, row);
            let x_start = cx.saturating_sub(radius);
            let x_end = (cx + radius).min(grid.width() - 1);
            for x in x_start..=x_end {
                let index = grid.index_of(x, y).expect("coordinates are in bounds");
                // Java uses System.arraycopy here: discoverable values replace
                // the previous FOV values inside the rounded square.
                field_of_view[index] = context.discoverable[index];
            }
        }
    }

    // Spirit Hawk vision reveals the 3x3 neighbourhood of enemies within the
    // Eagle Eye talent range, but does not duplicate normally visible targets.
    if viewer.kind == CharacterKind::SpiritHawk && context.hero_eagle_eye_points >= 3 {
        let range = (1 + context.hero_eagle_eye_points - 2) as usize;
        for mob in context.mobs {
            if !field_of_view[mob.position]
                && chebyshev_distance(grid, viewer.position, mob.position) <= range
            {
                reveal_neighbourhood(grid, &mut field_of_view, mob.position)?;
            }
        }
    }

    let mut mind_vision_enemies = Vec::new();
    if viewer.alive {
        if let Some(hero) = &viewer.hero {
            let mut mind_vision_fov = vec![false; expected];
            let mind_vision_range = if !hero.mind_vision_distances.is_empty() {
                i32::MAX as usize
            } else {
                let mut range = 0_i32;
                if hero.heightened_senses_points > 0 {
                    range = range.max(1 + hero.heightened_senses_points);
                }
                if hero.divine_sense_active {
                    let divine_range = if hero.class == HeroClass::Cleric {
                        4 + 4 * hero.divine_sense_points
                    } else {
                        1 + 2 * hero.divine_sense_points
                    };
                    range = range.max(divine_range);
                }
                range.max(viewer.eye_of_newt_mind_vision_range)
            };

            if mind_vision_range >= 1 {
                let ally_position = hero.powered_ally_position;
                if let Some(position) = ally_position {
                    checked_position(grid, "powered ally", position)?;
                }

                for mob in context.mobs {
                    if mob.flags.stealthy_neutral_mimic || mob.flags.object {
                        continue;
                    }
                    if field_of_view[mob.position] {
                        continue;
                    }

                    let visible_from_viewer =
                        chebyshev_distance(grid, viewer.position, mob.position)
                            <= mind_vision_range as usize;
                    let visible_from_ally = ally_position.is_some_and(|ally| {
                        chebyshev_distance(grid, ally, mob.position)
                            <= mind_vision_range as usize
                    });
                    if visible_from_viewer || visible_from_ally {
                        reveal_neighbourhood(grid, &mut mind_vision_fov, mob.position)?;
                    }
                }
            }

            // Awareness reveals heaps in the same 3x3 neighbourhood used by
            // TalismanOfForesight and the legacy NEIGHBOURS9 lookup.
            if hero.awareness_active {
                for heap in context.heaps {
                    reveal_neighbourhood(grid, &mut mind_vision_fov, heap.position)?;
                }
            }

            for awareness in context.character_awareness {
                if let Some(character) = context
                    .known_characters
                    .iter()
                    .find(|character| character.id == awareness.character_id)
                {
                    if character.alive && !character.object {
                        reveal_neighbourhood(
                            grid,
                            &mut mind_vision_fov,
                            character.position,
                        )?;
                    }
                }
            }

            for awareness in context.heap_awareness {
                if awareness.depth == context.current_depth
                    && awareness.branch == context.current_branch
                {
                    reveal_neighbourhood(
                        grid,
                        &mut mind_vision_fov,
                        awareness.position,
                    )?;
                }
            }

            for mob in context.mobs.iter().filter(|mob| mob.flags.shares_vision) {
                let source = context
                    .shared_field_of_view
                    .iter()
                    .find(|source| source.actor_id == mob.id)
                    .ok_or(VisibilityError::MissingSharedFieldOfView {
                        actor_id: mob.id,
                    })?;
                if source.cells.len() != expected {
                    return Err(VisibilityError::SharedFieldOfViewLengthMismatch {
                        actor_id: mob.id,
                        expected,
                        actual: source.cells.len(),
                    });
                }
                for (target, visible) in mind_vision_fov.iter_mut().zip(source.cells) {
                    *target |= *visible;
                }
            }

            for area in context.revealed_areas {
                if area.depth == context.current_depth
                    && area.branch == context.current_branch
                {
                    reveal_neighbourhood(grid, &mut mind_vision_fov, area.position)?;
                }
            }

            // Record enemies that were added by mind vision, then merge the
            // mask into the ordinary FOV exactly as the Java implementation.
            for mob in context.mobs {
                if mind_vision_fov[mob.position] && !field_of_view[mob.position] {
                    mind_vision_enemies.push(mob.id);
                }
            }
            for (visible, mind_visible) in field_of_view.iter_mut().zip(mind_vision_fov) {
                *visible |= mind_visible;
            }
        }
    }

    // Only the hero marks heaps permanently seen when their cell enters FOV.
    let newly_seen_heaps = if viewer.hero.is_some() {
        context
            .heaps
            .iter()
            .enumerate()
            .filter_map(|(index, heap)| {
                (!heap.seen && field_of_view[heap.position]).then_some(index)
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(VisibilityResult {
        field_of_view,
        mind_vision_enemies,
        newly_seen_heaps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> GridSize {
        GridSize::new(9, 9).unwrap()
    }

    fn empty_context<'a>(
        grid: GridSize,
        viewer: &'a VisionCharacter,
        blocking: &'a [bool],
        terrain: &'a [TerrainKind],
        smoke: &'a [u16],
        discoverable: &'a [bool],
        mobs: &'a [MobVision],
        heaps: &'a [HeapVision],
    ) -> VisibilityContext<'a> {
        VisibilityContext {
            grid,
            viewer,
            line_of_sight_blocking: blocking,
            terrain,
            smoke_volume: smoke,
            discoverable,
            mining_level: false,
            fungi_quest: false,
            hero_eagle_eye_points: 0,
            mobs,
            heaps,
            character_awareness: &[],
            known_characters: &[],
            heap_awareness: &[],
            revealed_areas: &[],
            shared_field_of_view: &[],
            current_depth: 1,
            current_branch: 0,
        }
    }

    fn ordinary_viewer(position: usize) -> VisionCharacter {
        VisionCharacter {
            position,
            alive: true,
            blind: false,
            shadows: false,
            alignment: Alignment.Enemy,
            kind: CharacterKind::Other,
            view_distance: 4.0,
            eye_of_newt_vision_multiplier: 1.0,
            eye_of_newt_mind_vision_range: 0,
            hero: None,
        }
    }

    #[test]
    fn ordinary_visibility_uses_the_logical_grid_and_los_blocking() {
        let grid = grid();
        let mut blocking = vec![false; grid.area()];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let smoke = vec![0; grid.area()];
        let discoverable = vec![true; grid.area()];
        let viewer = ordinary_viewer(grid.index_of(4, 4).unwrap());
        blocking[grid.index_of(5, 4).unwrap()] = true;
        let context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &[],
            &[],
        );

        let result = update_field_of_view(&context).unwrap();
        assert!(result.field_of_view[grid.index_of(4, 4).unwrap()]);
        assert!(result.field_of_view[grid.index_of(5, 4).unwrap()]);
        assert!(!result.field_of_view[grid.index_of(6, 4).unwrap()]);
    }

    #[test]
    fn blindness_uses_the_rounded_discoverable_mask() {
        let grid = grid();
        let blocking = vec![false; grid.area()];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let smoke = vec![0; grid.area()];
        let discoverable = vec![false; grid.area()];
        let mut discoverable = discoverable;
        let viewer_position = grid.index_of(4, 4).unwrap();
        discoverable[viewer_position] = true;
        discoverable[grid.index_of(3, 4).unwrap()] = true;
        discoverable[grid.index_of(5, 4).unwrap()] = true;
        let mut viewer = ordinary_viewer(viewer_position);
        viewer.blind = true;
        let context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &[],
            &[],
        );

        let result = update_field_of_view(&context).unwrap();
        assert!(result.field_of_view[viewer_position]);
        assert!(result.field_of_view[grid.index_of(3, 4).unwrap()]);
        assert!(result.field_of_view[grid.index_of(5, 4).unwrap()]);
        assert!(!result.field_of_view[grid.index_of(4, 3).unwrap()]);
    }

    #[test]
    fn warden_sees_through_high_grass_but_the_fungi_quest_keeps_it_blocking() {
        let grid = grid();
        let mut blocking = vec![false; grid.area()];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let mut terrain = terrain;
        let smoke = vec![0; grid.area()];
        let discoverable = vec![false; grid.area()];
        let grass = grid.index_of(5, 4).unwrap();
        let behind = grid.index_of(6, 4).unwrap();
        blocking[grass] = true;
        terrain[grass] = TerrainKind::HighGrass;
        let mut viewer = ordinary_viewer(grid.index_of(4, 4).unwrap());
        viewer.kind = CharacterKind::Warden;

        let mut context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &[],
            &[],
        );
        let transparent = update_field_of_view(&context).unwrap();
        assert!(transparent.field_of_view[behind]);

        context.mining_level = true;
        context.fungi_quest = true;
        let opaque = update_field_of_view(&context).unwrap();
        assert!(!opaque.field_of_view[behind]);
    }

    #[test]
    fn smoke_blocks_enemy_vision_but_not_ally_or_gnoll_geomancer_vision() {
        let grid = grid();
        let blocking = vec![false; grid.area()];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let mut smoke = vec![0; grid.area()];
        let discoverable = vec![false; grid.area()];
        smoke[grid.index_of(5, 4).unwrap()] = 1;
        let mut viewer = ordinary_viewer(grid.index_of(4, 4).unwrap());
        let enemy_context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &[],
            &[],
        );
        let enemy_result = update_field_of_view(&enemy_context).unwrap();
        assert!(!enemy_result.field_of_view[grid.index_of(6, 4).unwrap()]);

        viewer.alignment = Alignment::Ally;
        let ally_context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &[],
            &[],
        );
        let ally_result = update_field_of_view(&ally_context).unwrap();
        assert!(ally_result.field_of_view[grid.index_of(6, 4).unwrap()]);

        viewer.alignment = Alignment::Enemy;
        viewer.kind = CharacterKind::GnollGeomancer;
        let gnoll_context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &[],
            &[],
        );
        let gnoll_result = update_field_of_view(&gnoll_context).unwrap();
        assert!(gnoll_result.field_of_view[grid.index_of(6, 4).unwrap()]);
    }

    #[test]
    fn mind_vision_reveals_enemies_and_records_only_mind_only_targets() {
        let grid = grid();
        let blocking = vec![false; grid.area()];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let smoke = vec![0; grid.area()];
        let discoverable = vec![false; grid.area()];
        let viewer_position = grid.index_of(2, 4).unwrap();
        let enemy_position = grid.index_of(6, 4).unwrap();
        let mobs = [
            MobVision {
                id: 10,
                position: enemy_position,
                alignment: Alignment::Enemy,
                flags: MobFlags::default(),
            },
            MobVision {
                id: 11,
                position: grid.index_of(5, 5).unwrap(),
                alignment: Alignment::Neutral,
                flags: MobFlags {
                    stealthy_neutral_mimic: true,
                    ..MobFlags::default()
                },
            },
            MobVision {
                id: 12,
                position: grid.index_of(5, 3).unwrap(),
                alignment: Alignment::Enemy,
                flags: MobFlags {
                    object: true,
                    ..MobFlags::default()
                },
            },
        ];
        let mut viewer = ordinary_viewer(viewer_position);
        viewer.hero = Some(HeroVision {
            class: HeroClass::Other,
            mind_vision_distances: vec![5],
            ..HeroVision::default()
        });
        let context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &mobs,
            &[],
        );

        let result = update_field_of_view(&context).unwrap();
        assert!(result.field_of_view[enemy_position]);
        assert!(result.field_of_view[grid.index_of(7, 4).unwrap()]);
        assert_eq!(result.mind_vision_enemies, vec![10]);
        assert!(!result.field_of_view[grid.index_of(5, 5).unwrap()]);
        assert!(!result.field_of_view[grid.index_of(5, 3).unwrap()]);
    }

    #[test]
    fn divine_sense_uses_cleric_specific_range_and_powered_ally() {
        let grid = grid();
        let blocking = vec![false; grid.area()];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let smoke = vec![0; grid.area()];
        let discoverable = vec![false; grid.area()];
        let viewer_position = grid.index_of(1, 1).unwrap();
        let ally_position = grid.index_of(6, 6).unwrap();
        let mob_position = grid.index_of(6, 4).unwrap();
        let mobs = [MobVision {
            id: 7,
            position: mob_position,
            alignment: Alignment::Enemy,
            flags: MobFlags::default(),
        }];
        let mut viewer = ordinary_viewer(viewer_position);
        viewer.hero = Some(HeroVision {
            class: HeroClass::Cleric,
            divine_sense_points: 1,
            divine_sense_active: true,
            powered_ally_position: Some(ally_position),
            ..HeroVision::default()
        });
        let context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &mobs,
            &[],
        );

        let result = update_field_of_view(&context).unwrap();
        assert_eq!(result.mind_vision_enemies, vec![7]);
        assert!(result.field_of_view[mob_position]);
    }

    #[test]
    fn spirit_hawk_eagle_eye_reveals_mob_neighbourhoods() {
        let grid = grid();
        let blocking = vec![false; grid.area()];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let smoke = vec![0; grid.area()];
        let discoverable = vec![false; grid.area()];
        let mob_position = grid.index_of(6, 4).unwrap();
        let mobs = [MobVision {
            id: 4,
            position: mob_position,
            alignment: Alignment::Enemy,
            flags: MobFlags::default(),
        }];
        let mut viewer = ordinary_viewer(grid.index_of(3, 4).unwrap());
        viewer.kind = CharacterKind::SpiritHawk;
        let mut context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &mobs,
            &[],
        );
        context.hero_eagle_eye_points = 3;

        let result = update_field_of_view(&context).unwrap();
        assert!(result.field_of_view[grid.index_of(5, 4).unwrap()]);
        assert!(result.field_of_view[mob_position]);
        assert!(result.field_of_view[grid.index_of(7, 5).unwrap()]);
    }

    #[test]
    fn awareness_and_shared_vision_are_merged_and_heaps_become_seen() {
        let grid = grid();
        let blocking = vec![false; grid.area()];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let smoke = vec![0; grid.area()];
        let discoverable = vec![false; grid.area()];
        let viewer_position = grid.index_of(1, 1).unwrap();
        let heap_position = grid.index_of(6, 6).unwrap();
        let shared_position = grid.index_of(6, 2).unwrap();
        let shared_id = 22;
        let mobs = [MobVision {
            id: shared_id,
            position: shared_position,
            alignment: Alignment::Ally,
            flags: MobFlags {
                shares_vision: true,
                ..MobFlags::default()
            },
        }];
        let heaps = [HeapVision {
            position: heap_position,
            seen: false,
        }];
        let mut viewer = ordinary_viewer(viewer_position);
        viewer.hero = Some(HeroVision {
            awareness_active: true,
            ..HeroVision::default()
        });
        let shared_cells = {
            let mut cells = vec![false; grid.area()];
            cells[shared_position] = true;
            cells
        };
        let shared = [SharedFieldOfView {
            actor_id: shared_id,
            cells: &shared_cells,
        }];
        let mut context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &mobs,
            &heaps,
        );
        context.shared_field_of_view = &shared;
        let result = update_field_of_view(&context).unwrap();

        assert!(result.field_of_view[shared_position]);
        assert!(result.field_of_view[grid.index_of(5, 5).unwrap()]);
        assert_eq!(result.newly_seen_heaps, vec![0]);
    }

    #[test]
    fn missing_or_malformed_shared_fov_is_rejected() {
        let grid = grid();
        let blocking = vec![false; grid.area()];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let smoke = vec![0; grid.area()];
        let discoverable = vec![false; grid.area()];
        let mut viewer = ordinary_viewer(grid.index_of(1, 1).unwrap());
        viewer.hero = Some(HeroVision::default());
        let mobs = [MobVision {
            id: 9,
            position: grid.index_of(2, 2).unwrap(),
            alignment: Alignment::Ally,
            flags: MobFlags {
                shares_vision: true,
                ..MobFlags::default()
            },
        }];
        let context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &mobs,
            &[],
        );

        assert_eq!(
            update_field_of_view(&context),
            Err(VisibilityError::MissingSharedFieldOfView { actor_id: 9 })
        );
    }

    #[test]
    fn invalid_input_buffers_and_sense_ranges_return_errors() {
        let grid = grid();
        let blocking = vec![false; grid.area() - 1];
        let terrain = vec![TerrainKind::Other; grid.area()];
        let smoke = vec![0; grid.area()];
        let discoverable = vec![false; grid.area()];
        let viewer = ordinary_viewer(grid.index_of(1, 1).unwrap());
        let context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &[],
            &[],
        );
        assert!(matches!(
            update_field_of_view(&context),
            Err(VisibilityError::BufferLengthMismatch {
                buffer: "line-of-sight blocking",
                ..
            })
        ));

        let blocking = vec![false; grid.area()];
        let mut viewer = ordinary_viewer(grid.index_of(1, 1).unwrap());
        viewer.hero = Some(HeroVision {
            magical_sight_distance: Some(21),
            ..HeroVision::default()
        });
        let context = empty_context(
            grid,
            &viewer,
            &blocking,
            &terrain,
            &smoke,
            &discoverable,
            &[],
            &[],
        );
        assert_eq!(
            update_field_of_view(&context),
            Err(VisibilityError::SenseRangeOutOfBounds { range: 21 })
        );
    }
}
