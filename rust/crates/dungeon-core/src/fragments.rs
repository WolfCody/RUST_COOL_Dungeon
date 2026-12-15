// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed-size cosmetic debris at 120 Hz. The owner supplies a read-only
//! collision query. Fragments never alter passability or enter a save.

pub const DEBRIS_CAPACITY: usize = 24;
pub const DEBRIS_STRIDE: usize = 6;
const _: () = assert!(DEBRIS_CAPACITY <= u32::BITS as usize);
const FULL: u32 = u32::MAX >> (u32::BITS as usize - DEBRIS_CAPACITY);
const DT: f32 = 1.0 / 120.0;

#[derive(Clone, Copy, Default)]
struct Chip {
    origin: usize,
    remaining: u8,
    kind: u8,
    size: f32,
    // Position in metres plus yaw. Keep angle unwrapped across interpolation.
    previous: [f32; 4],
    pose: [f32; 4],
    velocity: [f32; 4],
}

// A leading face that stays inside the same half-open cell cannot
// encounter a new wall. Preserve floor semantics at zero and on exact edges.
// Coordinates are bounded to the engine's 65,536-cell world.
fn crossed_cells(face: f32, next: f32) -> Option<(i32, i32)> {
    let start = face.floor();
    if next >= start && next < start + 1.0 {
        None
    } else {
        Some((start as i32, next.floor() as i32))
    }
}

impl Chip {
    fn tick(&mut self, blocked: &impl Fn(usize, usize) -> bool) {
        self.integrate(blocked, crossed_cells);
    }

    fn integrate(
        &mut self,
        blocked: &impl Fn(usize, usize) -> bool,
        crossing: impl Fn(f32, f32) -> Option<(i32, i32)>,
    ) {
        self.remaining -= 1;
        self.previous = self.pose;
        if self.velocity == [0.; 4] {
            return;
        }
        // The circumscribed XY radius encloses the rotating box. Sweep
        // each leading face to the first blocked grid plane; slide on the
        // other axis. Never write debris into the campaign collision grid.
        let radius = self.size * std::f32::consts::SQRT_2;
        for axis in 0..2 {
            let speed = self.velocity[axis];
            if speed == 0.0 {
                continue;
            }
            let sign = speed.signum();
            let face = self.pose[axis] + sign * radius;
            let mut next = face + speed * DT;
            let Some((mut cell, end)) = crossing(face, next) else {
                self.pose[axis] = next - sign * radius;
                continue;
            };
            while cell != end {
                cell += sign as i32;
                let other = self.pose[1 - axis];
                let mut span = (other - radius).floor() as i32..=(other + radius).floor() as i32;
                if span.any(|cross| {
                    let (x, y) = if axis == 0 {
                        (cell, cross)
                    } else {
                        (cross, cell)
                    };
                    x < 0 || y < 0 || blocked(x as usize, y as usize)
                }) {
                    next = cell as f32 + if sign > 0. { -0.0001 } else { 1.0001 };
                    self.velocity[axis] *= -0.43;
                    self.velocity[3] *= -0.7;
                    break;
                }
            }
            self.pose[axis] = next - sign * radius;
        }
        self.velocity[2] -= 9.81 * DT;
        self.pose[2] += self.velocity[2] * DT;
        self.pose[3] += self.velocity[3] * DT;
        let half_height = if self.kind == 0 {
            self.size * 0.28
        } else {
            self.size
        };
        if self.pose[2] <= half_height {
            self.pose[2] = half_height;
            if self.velocity[2] > -0.75 {
                self.velocity = [0.; 4];
            } else {
                self.velocity[2] *= -0.38;
                for axis in [0, 1, 3] {
                    self.velocity[axis] *= 0.61;
                }
            }
        }
    }

    fn write(&self, record: &mut [f32], t: f32) {
        for (axis, value) in record[..4].iter_mut().enumerate() {
            *value = self.previous[axis] + t * (self.pose[axis] - self.previous[axis]);
        }
        record[4] = self.size;
        record[5] = self.kind as f32;
    }
}

/// Slots are reused in emission order. Ascending set bits preserve the
/// original snapshot order, even after the ring wraps or entries expire.
#[derive(Default)]
pub struct Debris {
    chips: [Chip; DEBRIS_CAPACITY],
    active: u32,
    next: usize,
}

impl Debris {
    pub fn is_empty(&self) -> bool {
        self.active == 0
    }

    pub fn len(&self) -> usize {
        self.active.count_ones() as usize
    }

    pub(crate) fn count_from(&self, cell: usize) -> usize {
        self.chips
            .iter()
            .filter(|c| c.origin == cell && c.remaining != 0)
            .count()
    }

    fn emit(&mut self, chip: Chip) {
        self.chips[self.next] = chip;
        self.active |= 1 << self.next;
        self.next = (self.next + 1) % DEBRIS_CAPACITY;
    }

    pub(crate) fn burst_shelf(
        &mut self,
        cell: usize,
        [x, y]: [usize; 2],
        towards_aisle: f32,
        dent: bool,
    ) {
        for i in 0..if dent { 3 } else { 9 } {
            let row = (i / 3) as f32;
            let column = (i % 3) as f32 - 1.0;
            let variant = ((cell + i * 7) % 11) as f32;
            // A dent sheds the top row into the aisle. On collapse the cell
            // itself is already passable, so fragments can start inside it.
            let pose = [
                x as f32 + 0.5 + towards_aisle * if dent { 0.62 } else { 0.29 - row * 0.22 },
                y as f32 + 0.5 + column * 0.3,
                if dent { 1.48 } else { 0.26 + row * 0.42 },
                variant * 0.7,
            ];
            self.emit(Chip {
                origin: cell,
                remaining: 192 + i as u8 * 6,
                kind: if !dent && i % 2 == 0 {
                    0
                } else {
                    1 + ((cell + i) % 3) as u8
                },
                size: 0.046 + variant * 0.002,
                previous: pose,
                pose,
                velocity: [
                    towards_aisle * (0.9 + variant * 0.19),
                    column * 1.4 + 0.12 * (variant - 5.0),
                    1.2 + variant * 0.16,
                    towards_aisle * (variant * 1.8 - 8.0),
                ],
            });
        }
    }

    /// Eject nine wooden splinters from inside a cleared cell. The direction
    /// controls the fan, not the energy, so speeds and lifetimes stay bounded.
    pub fn burst_crate(&mut self, x: usize, y: usize, direction: [f32; 2]) {
        let [dx, dy] = direction;
        let length = dx.hypot(dy);
        if !length.is_finite() || length <= f32::EPSILON || x > 65_535 || y > 65_535 {
            return;
        }
        let (fx, fy) = (dx / length, dy / length);
        for i in 0..9 {
            let variant = ((x + y * 3 + i * 7) % 11) as f32;
            let row = (i / 3) as f32 - 1.;
            let side = (i % 3) as f32 - 1.;
            let pose = [
                x as f32 + 0.5 + (fx * row - fy * side) * 0.17,
                y as f32 + 0.5 + (fy * row + fx * side) * 0.17,
                0.5 + row * 0.25,
                variant * 0.7,
            ];
            let push = 3.2 + variant * 0.29;
            let spread = side * 2.7 + row * 0.45;
            self.emit(Chip {
                origin: usize::MAX,
                remaining: 192 + i as u8 * 6,
                kind: 0,
                size: 0.085 + variant * 0.006,
                previous: pose,
                pose,
                velocity: [
                    fx * push - fy * spread,
                    fy * push + fx * spread,
                    2.2 + variant * 0.16,
                    variant * 2.1 - 9.5,
                ],
            });
        }
    }

    /// Advance one fixed step. The caller supplies positive grid bounds
    /// and solid cells. Negative coordinates are always solid.
    pub fn tick(&mut self, blocked: impl Fn(usize, usize) -> bool) {
        let mut bits = self.active;
        if bits == FULL {
            // Bursts fill the pool. Walk sequentially until the first expiry.
            for (i, chip) in self.chips.iter_mut().enumerate() {
                chip.tick(&blocked);
                if chip.remaining == 0 {
                    self.active &= !(1 << i);
                }
            }
            return;
        }
        while bits != 0 {
            let i = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let chip = &mut self.chips[i];
            chip.tick(&blocked);
            if chip.remaining == 0 {
                self.active &= !(1 << i);
            }
        }
    }

    /// Return the number of complete XYZ, yaw, half extent, material records.
    /// An empty pool leaves the caller's reusable buffer completely untouched.
    pub fn write(&self, out: &mut [f32], alpha: f32) -> usize {
        let mut bits = self.active;
        if bits == 0 {
            return 0;
        }
        let t = if alpha.is_finite() {
            alpha.clamp(0., 1.)
        } else {
            0.
        };
        if bits == FULL {
            for (record, chip) in out.chunks_exact_mut(DEBRIS_STRIDE).zip(&self.chips) {
                chip.write(record, t);
            }
            return (out.len() / DEBRIS_STRIDE).min(DEBRIS_CAPACITY);
        }
        let mut count = 0;
        for record in out.chunks_exact_mut(DEBRIS_STRIDE) {
            let i = bits.trailing_zeros() as usize;
            self.chips[i].write(record, t);
            count += 1;
            bits &= bits - 1;
            if bits == 0 {
                break;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swept_face_stops_at_first_wall_and_gravity_settles_after_bounce() {
        let mut pool = Debris::default();
        pool.burst_shelf(1786, [11, 71], 1., true);
        let chip = &mut pool.chips[1];
        let blocked = |x: usize, y: usize| x == 13 && y == 71;
        chip.velocity[0] = 350.;
        chip.tick(&blocked);
        assert!(chip.velocity[0] < 0.);
        assert!((12.89..13.).contains(&chip.pose[0]));
        chip.velocity[0] = 1.;
        let mut bounced = false;
        for _ in 0..190 {
            let falling = chip.velocity[2] < 0.;
            chip.tick(&blocked);
            bounced |= falling && chip.velocity[2] > 0.;
            assert!(chip.pose[2] >= chip.size);
        }
        assert!(bounced);
        assert_eq!(chip.pose[2], chip.size);
        assert_eq!(chip.velocity, [0.; 4]);
    }

    #[test]
    fn crate_ejection_is_finite_directional_and_bounded_by_the_world() {
        let mut pool = Debris::default();
        for bad in [[0., 0.], [f32::NAN, 1.], [1., f32::INFINITY]] {
            pool.burst_crate(0, 0, bad);
        }
        pool.burst_crate(usize::MAX, 0, [1., 0.]);
        assert!(pool.is_empty());
        pool.burst_crate(0, 0, [-4., 0.]);
        assert_eq!(pool.len(), 9);
        let mut out = [-1.; 10 * DEBRIS_STRIDE];
        for tick in 0..240 {
            let n = pool.write(&mut out, 1.);
            for record in out.chunks_exact(DEBRIS_STRIDE).take(n) {
                assert!(record.iter().all(|v| v.is_finite()));
                assert_eq!(record[5], 0.);
                let r = record[4] * std::f32::consts::SQRT_2;
                assert!((r..=1. - r).contains(&record[0]));
                assert!((r..=1. - r).contains(&record[1]));
            }
            if tick == 0 {
                assert!(pool.chips[..9].iter().all(|c| c.velocity[0] < 0.));
            }
            pool.tick(|x, y| x >= 1 || y >= 1);
        }
        assert!(pool.is_empty());
        out.fill(-1.);
        assert_eq!(pool.write(&mut out, 0.5), 0);
        assert!(out.iter().all(|v| *v == -1.));
    }

    type Frame = [f32; DEBRIS_CAPACITY * DEBRIS_STRIDE];

    #[test]
    fn crossing_matches_floor_at_cell_boundaries_in_both_directions() {
        for cell in [-1., 0., 1., 13., 100., 65535.] {
            for offset in [-0.125, 0., 0.125, 0.9999] {
                let start: f32 = cell + offset;
                for delta in [-3.5, -1., -0.125, -0.0001, 0., 0.0001, 0.125, 1., 3.5] {
                    let end = start + delta;
                    let (a, b) = (start.floor() as i32, end.floor() as i32);
                    assert_eq!(crossed_cells(start, end), (a != b).then_some((a, b)));
                }
            }
        }
    }

    // Baseline uses the original linear scan and two integer cell conversions.
    // Keep emitters, contact response and interpolation identical.
    fn linear(pool: &mut Debris, out: &mut Frame) -> usize {
        for chip in &mut pool.chips {
            if chip.remaining != 0 {
                chip.integrate(&wall, |a, b| Some((a.floor() as i32, b.floor() as i32)));
            }
        }
        let mut count = 0;
        for (record, chip) in out
            .chunks_exact_mut(DEBRIS_STRIDE)
            .zip(pool.chips.iter().filter(|chip| chip.remaining > 0))
        {
            chip.write(record, 0.5);
            count += 1;
        }
        count
    }

    fn wall(x: usize, y: usize) -> bool {
        x >= 14 || y >= 79
    }

    fn sparse(pool: &mut Debris, out: &mut Frame) -> usize {
        pool.tick(wall);
        pool.write(out, 0.5)
    }

    #[test]
    fn records_match_linear_scan_through_wrap_expiry_and_reuse() {
        let mut reference = Debris::default();
        let mut pool = Debris::default();
        let mut a = [-1.; DEBRIS_CAPACITY * DEBRIS_STRIDE];
        let mut b = a;
        for step in 0..900 {
            for p in [&mut reference, &mut pool] {
                if matches!(step, 0..=2 | 200 | 580) {
                    p.burst_crate(5, 15, [1., -1.]);
                }
                if matches!(step, 5 | 215 | 221 | 350) {
                    p.burst_shelf(1786, [11, 71], 1., true);
                }
            }
            let count = linear(&mut reference, &mut a);
            assert_eq!(sparse(&mut pool, &mut b), count);
            assert_eq!(pool.len(), count);
            assert_eq!(a, b);
        }
    }

    #[test]
    #[ignore = "release CPU microbenchmark for fixed-step debris and snapshot"]
    fn debris_pool_bench() {
        use std::hint::black_box;
        use std::time::Instant;
        for bursts in [0, 1, 8] {
            let measure = |mask: bool| {
                let mut pool = Debris::default();
                let mut out = [0.; DEBRIS_CAPACITY * DEBRIS_STRIDE];
                let start = Instant::now();
                for _ in 0..1_000 {
                    // Start each one-second trace with 0, 3 or 24 active slots.
                    pool.active = 0;
                    for chip in &mut pool.chips {
                        chip.remaining = 0;
                    }
                    for _ in 0..bursts {
                        pool.burst_shelf(1786, [11, 71], 1., true);
                    }
                    for _ in 0..120 {
                        let pool = black_box(&mut pool);
                        let count = if mask {
                            sparse(pool, &mut out)
                        } else {
                            linear(pool, &mut out)
                        };
                        black_box((count, &out));
                    }
                }
                start.elapsed()
            };
            let mut baseline = [std::time::Duration::ZERO; 5];
            let mut active = baseline;
            for (round, (a, b)) in baseline.iter_mut().zip(&mut active).enumerate() {
                if round % 2 == 0 {
                    *a = measure(false);
                    *b = measure(true);
                } else {
                    *b = measure(true);
                    *a = measure(false);
                }
            }
            baseline.sort_unstable();
            active.sort_unstable();
            eprintln!(
                "120k ticks + snapshots, chips={}, median of 5: linear {:?}, active {:?}",
                bursts * 3,
                baseline[2],
                active[2]
            );
        }
    }
}
