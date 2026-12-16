// SPDX-License-Identifier: GPL-3.0-or-later
//! A complete Level.updateFieldOfView transaction. Indices are valid only for this snapshot.

use dungeon_core::{grid::Grid, visibility::*};
use jni::{
    objects::{JBooleanArray, JClass, JIntArray, JObjectArray},
    sys::{jboolean, jfloat, jint},
    JNIEnv,
};
use std::cell::RefCell;

#[derive(Default)]
struct Frame {
    words: Vec<i32>,
    bytes: Vec<u8>,
    tiles: Vec<i32>,
    terrain: Vec<TerrainKind>,
    smoke: Vec<u16>,
    blocking: Vec<bool>,
    discoverable: Vec<bool>,
    shared: Vec<Vec<bool>>,
    shared_slots: Vec<usize>,
    mobs: Vec<MobVision>,
    heaps: Vec<HeapVision>,
    distances: Vec<i32>,
    targets: Vec<KnownCharacter>,
    awareness: Vec<CharacterAwareness>,
    marked_heaps: Vec<HeapAwareness>,
    areas: Vec<RevealedArea>,
    workspace: VisibilityWorkspace,
}

thread_local! {
    static FRAME: RefCell<Frame> = RefCell::new(Frame::default());
}

fn read_mask(
    env: &JNIEnv<'_>,
    input: &JBooleanArray<'_>,
    bytes: &mut [u8],
    mask: &mut Vec<bool>,
) -> Option<()> {
    if input.is_null() || env.get_array_length(input).ok()? as usize != bytes.len() {
        return None;
    }
    env.get_boolean_array_region(input, 0, bytes).ok()?;
    mask.clear();
    mask.extend(bytes.iter().map(|&v| v != 0));
    Some(())
}

#[allow(unsafe_code, clippy::too_many_arguments)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_actors_CampaignVision_nativeUpdate(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    position: jint,
    view: jint,
    multiplier: jfloat,
    data: JIntArray<'_>,
    used: jint,
    map: JIntArray<'_>,
    blocking: JBooleanArray<'_>,
    smoke: JIntArray<'_>,
    discoverable: JBooleanArray<'_>,
    shared: JObjectArray<'_>,
    output: JBooleanArray<'_>,
) -> jboolean {
    FRAME.with(|frame| {
        let Some(mut frame) = frame.try_borrow_mut().ok() else {
            return 0;
        };
        jboolean::from(
            update(
                &mut frame,
                env,
                width,
                position,
                view,
                multiplier,
                data,
                used,
                map,
                blocking,
                smoke,
                discoverable,
                shared,
                output,
            )
            .is_some(),
        )
    })
}

#[allow(clippy::too_many_arguments)]
fn update(
    f: &mut Frame,
    mut env: JNIEnv<'_>,
    width: jint,
    position: jint,
    view: jint,
    multiplier: jfloat,
    data: JIntArray<'_>,
    used: jint,
    map: JIntArray<'_>,
    blocking: JBooleanArray<'_>,
    smoke: JIntArray<'_>,
    discoverable: JBooleanArray<'_>,
    shared: JObjectArray<'_>,
    output: JBooleanArray<'_>,
) -> Option<()> {
    let len = env.get_array_length(&output).ok()? as usize;
    let width = usize::try_from(width).ok()?;
    if width == 0 || len % width != 0 || used < 21 || used > env.get_array_length(&data).ok()? {
        return None;
    }
    let grid = Grid::new(width, len / width).ok()?;
    f.words.resize(used as usize, 0);
    env.get_int_array_region(&data, 0, &mut f.words).ok()?;
    // The fixed header is followed by [position, flags] pairs, then four-word effects.
    let (header, records) = f.words.split_at(21);
    let [kind, ally, alive, blind, shadows, hero, fungi, eagle, farsight, senses, divine, tracker, cleric, aware, magical, newt, powered, depth, branch, mob_count, heap_count] =
        <[i32; 21]>::try_from(header).ok()?;
    let kind = match kind {
        0 => CharacterKind::Other,
        1 => CharacterKind::Warden,
        2 => CharacterKind::SoiledFist,
        3 => CharacterKind::GnollGeomancer,
        4 => CharacterKind::SpiritHawk,
        _ => return None,
    };
    let mobs = usize::try_from(mob_count).ok()?.checked_mul(2)?;
    let heaps = usize::try_from(heap_count).ok()?.checked_mul(2)?;
    let end = mobs.checked_add(heaps)?;
    if end > records.len() || (records.len() - end) % 4 != 0 {
        return None;
    }
    f.bytes.resize(len, 0);
    read_mask(&env, &blocking, &mut f.bytes, &mut f.blocking)?;
    f.terrain.clear();
    if matches!(
        kind,
        CharacterKind::Warden | CharacterKind::SoiledFist | CharacterKind::GnollGeomancer
    ) {
        if env.get_array_length(&map).ok()? as usize != len {
            return None;
        }
        f.tiles.resize(len, 0);
        env.get_int_array_region(&map, 0, &mut f.tiles).ok()?;
        f.terrain.extend(f.tiles.iter().map(|tile| match tile {
            15 => TerrainKind::HighGrass,
            30 => TerrainKind::FurrowedGrass,
            _ => TerrainKind::Other,
        }));
    }
    f.smoke.clear();
    if !smoke.is_null() {
        if env.get_array_length(&smoke).ok()? as usize != len {
            return None;
        }
        f.tiles.resize(len, 0);
        env.get_int_array_region(&smoke, 0, &mut f.tiles).ok()?;
        f.smoke.extend(f.tiles.iter().map(|&v| u16::from(v > 0)));
    }
    f.mobs.clear();
    f.shared_slots.clear();
    let mut slot = 0;
    for (id, pair) in records[..mobs].chunks_exact(2).enumerate() {
        let flags = MobFlags {
            stealthy_neutral_mimic: pair[1] & 1 != 0,
            object: pair[1] & 2 != 0,
            shares_vision: pair[1] & 4 != 0,
        };
        f.shared_slots.push(slot);
        if flags.shares_vision {
            if id >= env.get_array_length(&shared).ok()? as usize {
                return None;
            }
            let mask = JBooleanArray::from(env.get_object_array_element(&shared, id as jint).ok()?);
            let mask = env.auto_local(mask);
            if slot >= f.shared.len() {
                f.shared.push(Vec::new());
            }
            read_mask(&env, &mask, &mut f.bytes, &mut f.shared[slot])?;
            slot += 1;
        }
        f.mobs.push(MobVision {
            id: id as u32,
            position: pair[0] as usize,
            alignment: Alignment::Neutral,
            flags,
        });
    }
    f.heaps.clear();
    f.heaps
        .extend(records[mobs..end].chunks_exact(2).map(|pair| HeapVision {
            position: pair[0] as usize,
            seen: pair[1] != 0,
        }));
    f.targets.clear();
    f.awareness.clear();
    f.marked_heaps.clear();
    f.areas.clear();
    f.distances.clear();
    for effect in records[end..].chunks_exact(4) {
        let [tag, a, b, c] = <[i32; 4]>::try_from(effect).ok()?;
        let position = a as usize;
        match tag {
            1 => f.distances.push(a),
            2 => {
                let id = f.targets.len() as u32;
                f.targets.push(KnownCharacter {
                    id,
                    position,
                    alive: b != 0,
                    object: c != 0,
                });
                f.awareness.push(CharacterAwareness { character_id: id });
            }
            3 => f.marked_heaps.push(HeapAwareness {
                position,
                depth: b,
                branch: c,
            }),
            4 => f.areas.push(RevealedArea {
                position,
                depth: b,
                branch: c,
            }),
            _ => return None,
        }
    }
    if hero != 0 || alive == 0 || blind != 0 || shadows != 0 {
        read_mask(&env, &discoverable, &mut f.bytes, &mut f.discoverable)?;
    } else {
        // Sighted non-heroes never read this layer.
        f.discoverable.resize(len, false);
    }
    let mut viewer = VisionCharacter {
        position: usize::try_from(position).ok()?,
        alive: alive != 0,
        blind: blind != 0,
        shadows: shadows != 0,
        alignment: if ally != 0 {
            Alignment::Ally
        } else {
            Alignment::Enemy
        },
        kind,
        view_distance: view as f32,
        eye_of_newt_vision_multiplier: multiplier,
        eye_of_newt_mind_vision_range: newt,
        hero: (hero != 0).then(|| HeroVision {
            class: if cleric != 0 {
                HeroClass::Cleric
            } else {
                HeroClass::Other
            },
            farsight_points: farsight,
            eagle_eye_points: eagle,
            heightened_senses_points: senses,
            divine_sense_points: divine,
            mind_vision_distances: std::mem::take(&mut f.distances),
            magical_sight_distance: (magical != 0).then_some(magical),
            divine_sense_active: tracker != 0,
            awareness_active: aware != 0,
            powered_ally_position: usize::try_from(powered).ok(),
        }),
    };
    let context = VisibilityContext {
        grid,
        viewer: &viewer,
        line_of_sight_blocking: &f.blocking,
        terrain: &f.terrain,
        smoke_volume: &f.smoke,
        discoverable: &f.discoverable,
        mining_level: fungi != 0,
        fungi_quest: fungi != 0,
        hero_eagle_eye_points: eagle,
        mobs: &f.mobs,
        heaps: &f.heaps,
        character_awareness: &f.awareness,
        known_characters: &f.targets,
        heap_awareness: &f.marked_heaps,
        revealed_areas: &f.areas,
        shared_field_of_view: &[],
        current_depth: depth,
        current_branch: branch,
    };
    let result = f.workspace.update(&context, |id| {
        f.shared
            .get(*f.shared_slots.get(id as usize)?)
            .map(Vec::as_slice)
    });
    if let Some(hero) = viewer.hero.take() {
        f.distances = hero.mind_vision_distances;
    }
    let result = result.ok()?;
    f.words.clear();
    f.words.push(result.mind_vision_enemies.len() as jint);
    f.words.push(result.newly_seen_heaps.len() as jint);
    f.words
        .extend(result.mind_vision_enemies.iter().map(|&i| i as jint));
    f.words
        .extend(result.newly_seen_heaps.iter().map(|&i| i as jint));
    for (out, &visible) in f.bytes.iter_mut().zip(&result.field_of_view) {
        *out = u8::from(visible);
    }
    env.set_int_array_region(&data, 0, &f.words).ok()?;
    env.set_boolean_array_region(&output, 0, &f.bytes).ok()
}
