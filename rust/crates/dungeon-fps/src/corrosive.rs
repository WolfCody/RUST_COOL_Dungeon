// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed-step scheduling for the existing shared Corrosion effect.

use dungeon_core::corrosion::CorrosionState;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CorrosiveExposure {
    state: CorrosionState,
    until_tick: f64,
    scaling_depth: i32,
}

impl CorrosiveExposure {
    pub fn expose(&mut self, depth: i32) {
        if self.state.remaining() <= 0.0 {
            self.until_tick = 1.0;
        }
        self.scaling_depth = depth;
        self.state.set(2.0, 2 + depth / 5);
    }

    pub fn step(&mut self, delta: f32, alive: bool) -> Option<u16> {
        if self.state.remaining() <= 0.0 {
            return None;
        }
        if !alive {
            *self = Self::default();
            return None;
        }
        self.until_tick -= f64::from(delta);
        if self.until_tick > 0.0 {
            return None;
        }
        self.until_tick += 1.0;
        let outcome = self.state.tick(alive, self.scaling_depth);
        if outcome.detach {
            *self = Self::default();
        }
        outcome
            .damage
            .map(|damage| damage.clamp(0, i32::from(u16::MAX)) as u16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gas_uses_scaled_stacking_corrosion_then_expires_after_leaving() {
        let mut effect = CorrosiveExposure::default();
        effect.expose(10);
        assert_eq!(effect.step(0.5, true), None);
        assert_eq!(effect.step(0.5, true), Some(4));
        effect.expose(10);
        assert_eq!(effect.step(1.0, true), Some(5));
        assert_eq!(effect.step(1.0, true), Some(6));
        assert_eq!(effect.step(1.0, true), None);
    }
}
