// SPDX-License-Identifier: GPL-3.0-or-later
//! Floor entry after the campaign's door, throne, pit and vehicle overlays.
//! Keep the first non-empty square ring, then Euclidean distance, then cell.
//! A single pass avoids rescanning the entire interior for each larger ring.

fn nearest(width: i32, solid: &[u8], origin: i32) -> Option<i32> {
    if origin >= 0 && solid.get(origin as usize) == Some(&0) {
        return Some(origin);
    }
    let height = solid.len() as i32 / width;
    if width == 1 && height == 1 {
        return None;
    }
    let x = (origin % width).clamp(0, width - 1);
    let y = (origin / width).clamp(0, height - 1);
    solid
        .iter()
        .enumerate()
        .filter(|(_, flag)| **flag == 0)
        .map(|(idx, _)| {
            let cell = idx as i32;
            let dx = i64::from(cell % width - x).abs();
            let dy = i64::from(cell / width - y).abs();
            (dx.max(dy), dx * dx + dy * dy, cell)
        })
        .min()
        .map(|(_, _, cell)| cell)
}

/// Replace actor positions with indices in stable distance order. The negative
/// suffix marks actors outside the map or blocked by campaign collision.
pub fn plan(width: i32, solid: &[u8], hero: i32, entrance: i32, actors: &mut [i32]) -> Option<i32> {
    if width <= 0 || solid.is_empty() || solid.len() > 65536 || solid.len() % width as usize != 0 {
        return None;
    }
    let requested = if (0..solid.len() as i32).contains(&hero) {
        hero
    } else {
        entrance
    };
    let spawn = nearest(width, solid, requested).or_else(|| {
        if requested != hero {
            nearest(width, solid, hero)
        } else {
            None
        }
    })?;
    let mut order = Vec::with_capacity(actors.len());
    for (i, &pos) in actors.iter().enumerate() {
        if pos < 0 || solid.get(pos as usize) != Some(&0) {
            continue;
        }
        let dx = i64::from(pos % width - spawn % width);
        let dy = i64::from(pos / width - spawn / width);
        order.push((dx * dx + dy * dy, i32::try_from(i).ok()?));
    }
    order.sort_unstable();
    actors[order.len()..].fill(-1);
    for (out, (_, index)) in actors.iter_mut().zip(order) {
        *out = index;
    }
    Some(spawn)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn earlier_square_beats_closer_later_ring() {
        let mut solid = [1; 121];
        solid[12] = 0;
        solid[65] = 0;
        assert_eq!(plan(11, &solid, 60, 65, &mut []), Some(12));
    }
    #[test]
    fn blocked_actors_and_stable_ties() {
        let mut actors = [5, 3, 1, 9, -1, 4];
        assert_eq!(
            plan(3, &[0, 1, 0, 0, 0, 0, 0, 0, 0], -1, 4, &mut actors),
            Some(4)
        );
        assert_eq!(actors, [5, 0, 1, -1, -1, -1]);
        assert_eq!(plan(3, &[1; 9], 5, 1, &mut []), None);
        assert_eq!(plan(3, &[0; 8], 5, 1, &mut []), None);
    }
}
