// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded cosmetic fracture motion; never modifies campaign collision.

#[derive(Clone, Copy, Debug)]
pub struct ShardMotion {
    pub position: [f32; 3],
    pub previous: [f32; 3],
    pub angles: [f32; 2],
    pub previous_angles: [f32; 2],
    velocity: [f32; 3],
    spin: [f32; 2],
    pub radius: f32,
    remaining: u16,
    pub source: usize,
}

impl ShardMotion {
    pub fn new(
        source: usize,
        position: [f32; 3],
        direction: [f32; 3],
        radius: f32,
        variant: usize,
    ) -> Self {
        let phase = (variant % 11) as f32 - 5.0;
        let length = direction[0].hypot(direction[1]);
        let valid = position.iter().all(|v| v.is_finite()) && radius.is_finite();
        let position = if valid { position } else { [0.0; 3] };
        let (x, y) = if length.is_finite() && length > 0.001 {
            (direction[0] / length, direction[1] / length)
        } else {
            (1.0, 0.0)
        };
        Self {
            position,
            previous: position,
            angles: [0.0; 2],
            previous_angles: [0.0; 2],
            velocity: [x * 1.7 - y * phase * 0.12, y * 1.7 + x * phase * 0.12, 1.1],
            spin: [phase * 1.4 + 2.0, 3.0 + phase * 0.7],
            radius: if valid { radius.max(0.015) } else { 0.015 },
            remaining: if valid { 300 } else { 0 },
            source,
        }
    }

    pub fn alive(&self) -> bool {
        self.remaining > 0
    }

    /// One 120 Hz step. A floor callback returns None for blocked/outside
    /// cells and an elevation for open space. Source doorway is exempted
    /// by the caller so a detached fragment can leave its original cell.
    pub fn tick(&mut self, floor: impl Fn(f32, f32, usize) -> Option<f32>) {
        if !self.alive() {
            return;
        }
        self.remaining -= 1;
        self.previous = self.position;
        self.previous_angles = self.angles;
        if self.velocity == [0.0; 3] {
            return;
        }
        const DT: f32 = 1.0 / 120.0;
        for axis in 0..2 {
            if self.velocity[axis].abs() < 0.0001 {
                self.velocity[axis] = 0.0;
                continue;
            }
            let mut next = self.position;
            next[axis] += self.velocity[axis] * DT;
            let mut leading = next;
            leading[axis] += self.velocity[axis].signum() * self.radius;
            let other = 1 - axis;
            let clear = [-self.radius, 0.0, self.radius].into_iter().all(|offset| {
                let mut sample = leading;
                sample[other] += offset;
                floor(sample[0], sample[1], self.source)
                    .is_some_and(|z| z.is_finite() && z <= self.position[2] - self.radius + 0.025)
            });
            if clear {
                self.position = next;
            } else {
                self.velocity[axis] *= -0.4;
                self.spin[0] *= -0.6;
            }
        }
        self.velocity[2] -= 9.81 * DT;
        self.position[2] += self.velocity[2] * DT;
        let ground = floor(self.position[0], self.position[1], self.source)
            .filter(|z| z.is_finite())
            .unwrap_or(self.previous[2] - self.radius);
        if self.position[2] <= ground + self.radius {
            self.position[2] = ground + self.radius;
            if self.velocity[2] > -0.65 {
                self.velocity = [0.0; 3];
                self.spin = [0.0; 2];
            } else {
                self.velocity[2] *= -0.32;
                self.velocity[0] *= 0.6;
                self.velocity[1] *= 0.6;
                self.spin[0] *= 0.65;
                self.spin[1] *= 0.65;
            }
        }
        for i in 0..2 {
            self.angles[i] += self.spin[i] * DT;
        }
    }

    pub fn sample(&self, alpha: f32) -> ([f32; 3], [f32; 2]) {
        let t = if alpha.is_finite() {
            alpha.clamp(0.0, 1.0)
        } else {
            1.0
        };
        (
            std::array::from_fn(|i| self.previous[i] + (self.position[i] - self.previous[i]) * t),
            std::array::from_fn(|i| {
                self.previous_angles[i] + (self.angles[i] - self.previous_angles[i]) * t
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shards_fall_bounce_at_raised_floor_and_expire() {
        let mut shard = ShardMotion::new(4, [1.0, 1.0, 2.0], [1.0, 0.0, 0.0], 0.1, 3);
        let mut bounced = false;
        let mut fell = false;
        for _ in 0..299 {
            let before = shard.position[2];
            shard.tick(|_, _, _| Some(0.6));
            assert!(shard.position[2] >= 0.6999);
            fell |= shard.position[2] < before;
            bounced |= fell && shard.position[2] > before + 0.001;
        }
        assert!(fell && bounced);
        assert!(shard.alive());
        shard.tick(|_, _, _| Some(0.6));
        assert!(!shard.alive());
    }

    #[test]
    fn raised_edge_does_not_pop_shards_onto_the_step() {
        let mut shard = ShardMotion::new(4, [1.7, 1.5, 0.2], [1.0, 0.0, 0.0], 0.1, 5);
        shard.velocity = [1.7, 0.0, 0.0];
        for _ in 0..60 {
            shard.tick(|x, _, _| Some(if x >= 2.0 { 0.45 } else { 0.0 }));
            assert!(shard.position[0] + shard.radius < 2.001);
            assert!(shard.position[2] < 0.4);
        }
    }

    #[test]
    fn nonfinite_inputs_do_not_poison_motion_or_interpolation() {
        let invalid = ShardMotion::new(4, [f32::NAN, 1.0, 2.0], [1.0, 0.0, 0.0], 0.1, 3);
        assert!(!invalid.alive());
        let mut shard = ShardMotion::new(4, [1.0, 1.0, 2.0], [f32::INFINITY, 0.0, 0.0], 0.1, 3);
        for _ in 0..120 {
            shard.tick(|_, _, _| Some(f32::NAN));
            let (p, a) = shard.sample(f32::NAN);
            assert!(p.iter().chain(&a).all(|v| v.is_finite()));
        }
    }

    #[test]
    fn solid_grid_edge_deflects_shards() {
        let mut shard = ShardMotion::new(4, [1.5, 1.5, 1.5], [1.0, 0.0, 0.0], 0.1, 5);
        for _ in 0..120 {
            shard.tick(|x, _, _| (x < 2.0).then_some(0.0));
            assert!(shard.position[0] + shard.radius < 2.001);
        }
    }
}
