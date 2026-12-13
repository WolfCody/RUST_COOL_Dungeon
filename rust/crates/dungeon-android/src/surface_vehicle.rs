// SPDX-License-Identifier: GPL-3.0-or-later
//! Isolated surface vehicle experiment. No campaign actor or inventory mutations.

const HALF_LENGTH: f32 = 1.92;
const HALF_WIDTH: f32 = 0.90;

// Separating-axis test between an oriented car and each potentially
// intersecting blocked unit tile. Conservative extents include wheels.
fn fits(pose: [f32; 4], blocked: &[u8], width: usize, height: usize) -> bool {
    let [x, y, heading, _] = pose;
    let (s, c) = heading.sin_cos();
    let ex = HALF_LENGTH * c.abs() + HALF_WIDTH * s.abs();
    let ey = HALF_LENGTH * s.abs() + HALF_WIDTH * c.abs();
    if x - ex < 0.0 || y - ey < 0.0 || x + ex >= width as f32 || y + ey >= height as f32 {
        return false;
    }
    for cy in (y - ey).floor() as usize..=(y + ey).floor() as usize {
        for cx in (x - ex).floor() as usize..=(x + ex).floor() as usize {
            if blocked[cy * width + cx] == 0 {
                continue;
            }
            let dx = cx as f32 + 0.5 - x;
            let dy = cy as f32 + 0.5 - y;
            let cell_projection = 0.5 * (c.abs() + s.abs());
            if dx.abs() <= ex + 0.5
                && dy.abs() <= ey + 0.5
                && (dx * c + dy * s).abs() <= HALF_LENGTH + cell_projection
                && (-dx * s + dy * c).abs() <= HALF_WIDTH + cell_projection
            {
                return false;
            }
        }
    }
    true
}

/// Bounded substeps prevent tunnelling. Signed speed supports reverse;
/// steering reverses naturally when backing up. No external physics dependency.
pub(super) fn advance(
    pose: &mut [f32; 4],
    blocked: &[u8],
    width: usize,
    height: usize,
    seconds: f32,
    throttle: f32,
    steering: f32,
) -> bool {
    if width == 0
        || height == 0
        || width.checked_mul(height) != Some(blocked.len())
        || !pose.iter().all(|v| v.is_finite())
        || !seconds.is_finite()
        || !throttle.is_finite()
        || !steering.is_finite()
        || !fits(*pose, blocked, width, height)
    {
        return false;
    }
    let throttle = throttle.clamp(-1.0, 1.0);
    let steering = steering.clamp(-1.0, 1.0);
    let mut remaining = seconds.clamp(0.0, 0.1);
    while remaining > 0.000_001 {
        let dt = remaining.min(1.0 / 120.0);
        remaining -= dt;
        let target = if throttle >= 0.0 {
            throttle * 4.8
        } else {
            throttle * 2.1
        };
        let acceleration = if throttle.abs() < 0.03 { 5.0 } else { 4.0 };
        let speed = pose[3] + (target - pose[3]).clamp(-acceleration * dt, acceleration * dt);
        let turn = -steering * speed * 0.55 * dt;
        let heading = (pose[2] + turn).rem_euclid(core::f32::consts::TAU);
        let middle = pose[2] + turn * 0.5;
        let next = [
            pose[0] + middle.cos() * speed * dt,
            pose[1] + middle.sin() * speed * dt,
            heading,
            speed,
        ];
        if fits(next, blocked, width, height) {
            *pose = next;
        } else {
            pose[3] = 0.0;
            break;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerates_brakes_and_reverses() {
        let grid = vec![0; 400];
        let mut pose = [10.0, 10.0, 0.0, 0.0];
        for _ in 0..10 {
            assert!(advance(&mut pose, &grid, 20, 20, 0.1, 1.0, 0.0));
        }
        assert!(pose[0] > 11.0 && pose[3] > 0.0);
        for _ in 0..20 {
            assert!(advance(&mut pose, &grid, 20, 20, 0.1, -1.0, 0.0));
        }
        assert!(pose[3] < 0.0);
    }

    #[test]
    fn collision_blocks_front_and_rotated_corners() {
        let mut grid = vec![0; 400];
        for y in 0..20 {
            grid[y * 20 + 13] = 1;
        }
        let mut pose = [10.0, 10.0, 0.0, 0.0];
        for _ in 0..40 {
            assert!(advance(&mut pose, &grid, 20, 20, 0.1, 1.0, 0.0));
        }
        assert!(pose[0] + HALF_LENGTH < 13.0);
        assert_eq!(pose[3], 0.0);
        assert!(!fits([12.0, 10.0, 0.7, 0.0], &grid, 20, 20));
    }

    #[test]
    fn steering_changes_heading_and_rejects_invalid_inputs() {
        let grid = vec![0; 400];
        let mut pose = [10.0, 10.0, 0.0, 0.0];
        assert!(advance(&mut pose, &grid, 20, 20, 0.1, 1.0, 1.0));
        assert!(pose[2] > 6.0);
        let before = pose;
        assert!(!advance(&mut pose, &grid, 20, 20, f32::NAN, 1.0, 0.0));
        assert_eq!(pose, before);
    }
}
