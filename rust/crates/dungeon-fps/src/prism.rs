// SPDX-License-Identifier: GPL-3.0-or-later
//! Dormant prismatic reserve and the health of its one projected guard.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Guard {
    health: f32,
    level: u8,
}

impl Guard {
    fn maximum(self) -> f32 {
        f32::from(10 + u16::from(self.level) * 5 / 2)
    }

    pub(crate) fn hp(self) -> f32 {
        self.health
    }

    pub(crate) fn damage(self) -> u16 {
        // Midpoint of the original guardian's level-dependent 2D roll.
        let level = u16::from(self.level);
        (2 + level / 4 + 4 + level / 2).div_ceil(2)
    }

    pub(crate) fn restore(raw: u64) -> Option<Self> {
        let level = (raw >> 32).try_into().ok()?;
        let health = f32::from_bits(raw as u32);
        let guard = Self { health, level };
        (level <= 30 && (0.0..=guard.maximum()).contains(&health) && (level > 0 || health == 0.0))
            .then_some(guard)
    }

    pub(crate) fn snapshot(self) -> u64 {
        u64::from(self.health.to_bits()) | u64::from(self.level) << 32
    }

    pub(crate) fn renew(&mut self, level: u8) -> bool {
        if !(1..=30).contains(&level) {
            return false;
        }
        self.level = level;
        self.health = self.maximum();
        true
    }

    pub(crate) fn hurt(&mut self, damage: u16) {
        self.health = (self.health.floor() - f32::from(damage)).max(0.0);
    }

    pub(crate) fn recover(&mut self, delta: f32) {
        if self.health > 0.0 {
            self.health = (self.health + 0.1 * delta).min(self.maximum());
        }
    }
}
