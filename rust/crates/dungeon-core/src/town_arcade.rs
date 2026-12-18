// SPDX-License-Identifier: GPL-3.0-or-later
//! Free three-reel cabinet at Ivory Dice. Score has no monetary meaning.

use crate::rng::{scramble_seed, JavaRandom};
use crate::surface_town::{HEIGHT, WIDTH};

pub const X: usize = 20;
pub const WALL_Y: usize = 156;
pub const CELL: usize = X + WIDTH * WALL_Y;
const FINAL: u16 = 144;

pub fn reachable(width: usize, height: usize, x: f32, y: f32, cell: usize) -> bool {
    width == WIDTH
        && height == HEIGHT
        && cell == CELL
        && (X as f32 - 0.5..=X as f32 + 1.5).contains(&x)
        && (WALL_Y as f32 + 1.0..=WALL_Y as f32 + 2.6).contains(&y)
}

#[derive(Default)]
pub struct Arcade {
    rounds: u64,
    clock: Option<u16>,
    reels: [u8; 3],
    score: u16,
}

impl Arcade {
    pub fn start(&mut self, seed: i64) -> bool {
        if self.clock.is_some() {
            return false;
        }
        let mut rng = JavaRandom::new(scramble_seed(
            seed ^ (self.rounds as i64).wrapping_mul(0x6a09_e667_f3bc_c909) ^ 0x5245_454c,
        ));
        self.reels = std::array::from_fn(|_| rng.next_i32_bound(4) as u8);
        self.rounds = self.rounds.wrapping_add(1);
        self.clock = Some(0);
        true
    }

    pub fn tick(&mut self) {
        if let Some(step) = &mut self.clock {
            *step = step.saturating_add(1).min(FINAL);
        }
    }

    /// 0: no round. Each reel occupies two bits; the settled count occupies
    /// bits 6–7, the current score bits 8–23 and this round's score bits 24–27.
    /// Only the settled result is consumable; a second read cannot award again.
    pub fn poll(&mut self) -> i32 {
        let Some(step) = self.clock else {
            return 0;
        };
        let stop = [60, 102, FINAL]
            .into_iter()
            .take_while(|&t| step >= t)
            .count();
        let mut result = 0;
        if step == FINAL {
            let [a, b, c] = self.reels;
            result = if a == b && b == c {
                9
            } else if a == b || a == c || b == c {
                2
            } else {
                0
            };
            self.score = self.score.saturating_add(result);
            self.clock = None;
        }
        let mut packet = (1 << 30)
            | ((stop as i32) << 6)
            | (i32::from(self.score) << 8)
            | (i32::from(result) << 24);
        for (i, &landed_face) in self.reels.iter().enumerate() {
            let face = if i < stop {
                landed_face
            } else {
                ((step / (6 + i as u16 * 2) + i as u16) % 4) as u8
            };
            packet |= i32::from(face) << (i * 2);
        }
        packet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_dice_house_front_can_start_and_round_settles_once() {
        assert!(reachable(WIDTH, HEIGHT, 20.5, 157.5, CELL));
        assert!(!reachable(WIDTH, HEIGHT, 20.5, 155.5, CELL));
        assert!(!reachable(WIDTH, HEIGHT, 20.5, 160.5, CELL));
        assert!(!reachable(WIDTH, HEIGHT, 20.5, 157.5, CELL + 1));
        let mut arcade = Arcade::default();
        assert!(arcade.start(71));
        assert!(!arcade.start(72));
        assert_eq!(arcade.poll() >> 6 & 3, 0);
        for _ in 0..60 {
            arcade.tick();
        }
        let first = arcade.poll();
        assert_eq!(first >> 6 & 3, 1);
        for _ in 60..FINAL {
            arcade.tick();
        }
        let finished = arcade.poll();
        assert_eq!(finished >> 6 & 3, 3);
        assert_eq!(first & 3, finished & 3);
        assert_eq!(finished >> 8 & 65535, finished >> 24 & 15);
        assert_eq!(arcade.poll(), 0);
        assert!(arcade.start(71));
    }
}
