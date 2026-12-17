//! The potion's separate 50-turn Barkskin stack. Tactical 3D advances it
//! in simulation seconds while the original campaign turn scheduler is parked.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Barkskin {
    level: u8,
    remaining: f64,
}

impl Barkskin {
    const INTERVAL: f64 = 50.0;
    const MAX_LEVEL: u8 = 12;

    pub const fn level(self) -> u8 {
        self.level
    }

    pub fn drink(&mut self, hero_level: u16) {
        let level = (2 + hero_level / 3) as u8;
        if level >= self.level {
            self.level = level;
            // Barkskin.set schedules the first decrement at interval - 1.
            self.remaining = Self::INTERVAL - 1.0;
        }
    }

    pub fn advance(&mut self, delta: f32) {
        if self.level == 0 {
            return;
        }
        self.remaining -= f64::from(delta);
        while self.remaining <= 0.0 {
            self.level -= 1;
            if self.level == 0 {
                self.remaining = 0.0;
                break;
            }
            self.remaining += Self::INTERVAL;
        }
    }

    pub fn roll(self, state: &mut u64) -> i32 {
        if self.level == 0 {
            return 0;
        }
        // Two independent 24-bit draws for the campaign's triangular DR roll.
        fn draw(state: &mut u64) -> f32 {
            *state = state.wrapping_add(0x9E3779B97F4A7C15);
            let a = (*state ^ (*state >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            let b = (a ^ (a >> 27)).wrapping_mul(0x94D049BB133111EB);
            ((b ^ (b >> 31)) >> 40) as f32 / 16_777_216.0
        }
        ((draw(state) + draw(state)) * f32::from(self.level + 1) * 0.5) as i32
    }

    pub fn snapshot(self) -> u64 {
        (u64::from(self.level) << 32) | u64::from((self.remaining as f32).to_bits())
    }

    pub fn restore(word: u64) -> Option<Self> {
        let level = u8::try_from(word >> 32).ok()?;
        let remaining = f64::from(f32::from_bits(word as u32));
        (level <= Self::MAX_LEVEL
            && (0.0..=Self::INTERVAL).contains(&remaining)
            && (level != 0 || remaining == 0.0))
            .then_some(Self { level, remaining })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stronger_stack_survives_and_equal_strength_refreshes() {
        let mut armor = Barkskin::default();
        armor.drink(30);
        armor.advance(12.0);
        let saved = armor.snapshot();
        armor.drink(1);
        assert_eq!(armor.snapshot(), saved);
        let mut armor = Barkskin::restore(saved).unwrap();
        armor.drink(30);
        armor.advance(48.0);
        assert_eq!(armor.level(), 12);
        armor.advance(1.0);
        assert_eq!(armor.level(), 11);
        armor.advance(500.0);
        assert_eq!(armor.level(), 1);
        armor.advance(50.0);
        assert_eq!(armor, Barkskin::default());
        assert!(Barkskin::restore(1_u64 << 40).is_none());
    }

    #[test]
    fn physical_roll_is_triangular_and_never_exceeds_level() {
        let mut armor = Barkskin::default();
        armor.drink(30);
        let mut frequencies = [0; 13];
        let mut seed = 0;
        for _ in 0..10_000 {
            frequencies[armor.roll(&mut seed) as usize] += 1;
        }
        assert!(frequencies[6] > frequencies[1] && frequencies[6] > frequencies[11]);
        assert!(frequencies.iter().all(|&n| n > 0));
    }
}
