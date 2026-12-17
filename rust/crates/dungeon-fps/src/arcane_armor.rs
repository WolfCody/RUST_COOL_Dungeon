// SPDX-License-Identifier: GPL-3.0-or-later
//! Elixir-only anti-magic dice and decay, separate from physical armor.

const INTERVAL: f64 = 80.0;
const MAX_LEVEL: u8 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ArcaneArmor {
    pub level: u8,
    remaining: f64,
}

impl ArcaneArmor {
    pub fn refresh(&mut self, hero_level: u8) {
        let level = 5 + hero_level / 2;
        if level > self.level {
            self.level = level;
            // Legacy Actor buff is scheduled with time - cooldown - 1.
            self.remaining = INTERVAL - 1.0;
        }
    }

    pub fn advance(&mut self, dt: f32) {
        if self.level == 0 {
            return;
        }
        self.remaining -= f64::from(dt);
        while self.remaining <= 0.0 {
            self.level -= 1;
            if self.level == 0 {
                self.remaining = 0.0;
                break;
            }
            self.remaining += INTERVAL;
        }
    }

    pub fn remaining(self) -> f32 {
        self.remaining as f32
    }

    pub fn snapshot(self) -> u64 {
        (u64::from(self.level) << 32) | u64::from(self.remaining().to_bits())
    }

    pub fn restore(word: u64) -> Option<Self> {
        let level = u8::try_from(word >> 32).ok()?;
        let remaining = f64::from(f32::from_bits(word as u32));
        if level > MAX_LEVEL
            || (level == 0 && remaining != 0.0)
            || (level != 0 && !(remaining > 0.0 && remaining <= INTERVAL))
        {
            return None;
        }
        Some(Self { level, remaining })
    }

    pub fn backlash_reduction(self, seed: u64) -> i32 {
        if self.level == 0 {
            return 0;
        }
        // Two distinct draws from the cast seed, not the monster's combat stream.
        let unit = |mut x: u64| {
            x ^= x >> 30;
            x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x ^= x >> 27;
            x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
            ((x ^ (x >> 31)) >> 40) as f32 / 16_777_216.0
        };
        let average = (unit(seed) + unit(seed ^ 0x9e37_79b9_7f4a_7c15)) * 0.5;
        ((average * f32::from(self.level + 1)) as i32).min(i32::from(self.level))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_origin_decay_and_stronger_dose_precedence() {
        let mut armor = ArcaneArmor::default();
        armor.refresh(10);
        assert_eq!(armor.level, 10);
        armor.advance(78.0);
        armor.refresh(10);
        assert_eq!(armor.remaining(), 1.0);
        armor.advance(1.0);
        assert_eq!((armor.level, armor.remaining()), (9, 80.0));
        let restored = ArcaneArmor::restore(armor.snapshot()).unwrap();
        assert_eq!(restored, armor);
        armor.advance(9.0 * 80.0);
        assert_eq!(armor, ArcaneArmor::default());
        assert!(ArcaneArmor::restore((20u64 << 32) | u64::from(f32::NAN.to_bits())).is_none());
        assert!(ArcaneArmor::restore((21u64 << 32) | u64::from(10f32.to_bits())).is_none());
    }
}
