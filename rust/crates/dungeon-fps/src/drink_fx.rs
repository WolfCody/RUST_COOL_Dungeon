//! Fixed-step consumable presentation. The marker commits the reserved item.

const CONTACT: f64 = 0.50;
const RETURN: f64 = 0.65;
const END: f64 = 1.0;

/// Dedicated visual selector after the ordinary potion palette.
pub const WATERSKIN_VISUAL: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrinkFx {
    appearance: u8,
    elapsed: f64,
    smash: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidDrinkDelta;

impl DrinkFx {
    pub const fn new(appearance: u8) -> Self {
        Self {
            appearance,
            elapsed: 0.0,
            smash: false,
        }
    }

    pub const fn appearance(self) -> u8 {
        self.appearance
    }

    /// Only the successful receipt may reveal the special healing animation.
    pub(crate) fn reveal_smash(&mut self) {
        self.smash = true;
    }

    pub fn advance(&mut self, delta: f32) -> Result<bool, InvalidDrinkDelta> {
        if !delta.is_finite() || delta < 0.0 {
            return Err(InvalidDrinkDelta);
        }
        let previous = self.elapsed;
        self.elapsed = (previous + f64::from(delta)).min(END);
        Ok(previous < CONTACT && self.elapsed >= CONTACT)
    }

    pub fn finished(self) -> bool {
        self.elapsed >= END
    }

    pub fn reach(self) -> f32 {
        smooth(self.elapsed / 0.30) * (1.0 - smooth((self.elapsed - RETURN) / (END - RETURN)))
    }

    pub fn tilt(self) -> f32 {
        smooth((self.elapsed - 0.30) / (CONTACT - 0.30))
            * (1.0 - smooth((self.elapsed - RETURN) / (END - RETURN)))
    }

    /// None before a successful healing receipt; afterwards a bounded burst.
    pub fn shatter_progress(self) -> Option<f32> {
        self.smash
            .then(|| ((self.elapsed - CONTACT) / (END - CONTACT)).clamp(0.0, 1.0) as f32)
    }
}

fn smooth(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0) as f32;
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_tick_contact_and_return() {
        let mut fx = DrinkFx::new(4);
        assert_eq!(fx.reach(), 0.0);
        for _ in 0..59 {
            assert!(!fx.advance(1.0 / 120.0).unwrap());
        }
        assert_eq!(fx.shatter_progress(), None);
        assert!(fx.advance(1.0 / 120.0).unwrap());
        assert_eq!(fx.tilt(), 1.0);
        fx.reveal_smash();
        assert!(fx.shatter_progress().unwrap() < 0.001);
        for _ in 0..60 {
            assert!(!fx.advance(1.0 / 120.0).unwrap());
        }
        assert!(fx.finished());
        assert_eq!(fx.reach(), 0.0);
        assert_eq!(fx.tilt(), 0.0);
    }

    #[test]
    fn invalid_delta_is_atomic_and_catchup_commits_once() {
        let mut fx = DrinkFx::new(2);
        let before = fx;
        assert_eq!(fx.advance(f32::NAN), Err(InvalidDrinkDelta));
        assert_eq!(fx.advance(-1.0), Err(InvalidDrinkDelta));
        assert_eq!(fx, before);
        assert!(fx.advance(2.0).unwrap());
        assert!(fx.finished());
        assert!(!fx.advance(1.0).unwrap());
    }
}
