//! A campaign throw is reserved before the adapter debits a real stack.
//! Only a matching commit starts the animation. All distances are game tiles.
use crate::{AimRay, Vec3};

const TRAIL: usize = 12;
const PULSE_TICKS: u16 = 38;
const MAX_TICKS: u16 = 150;

#[derive(Clone, Copy)]
struct Flight {
    position: Vec3,
    velocity: Vec3,
    trail: [Vec3; TRAIL],
    age: u16,
    pulse: u16,
    pulse_total: u16,
}

#[derive(Default)]
pub struct Throwable {
    serial: i32,
    reserved: Option<Flight>,
    active: Option<Flight>,
}

pub struct Pose<'a> {
    pub position: Vec3,
    pub spin: f32,
    pub trail: &'a [Vec3],
    pub pulse: Option<f32>,
}

impl Throwable {
    pub fn busy(&self) -> bool {
        self.reserved.is_some() || self.active.is_some()
    }

    pub fn reserve(&mut self, count: i32, aim: AimRay) -> i32 {
        self.reserve_with_pulse(count, aim, PULSE_TICKS)
    }

    pub fn reserve_with_pulse(&mut self, count: i32, aim: AimRay, pulse_ticks: u16) -> i32 {
        if self.busy()
            || count <= 0
            || !aim.origin.length().is_finite()
            || !(1..=600).contains(&pulse_ticks)
        {
            return 0;
        }
        let Ok(dir) = aim.direction.normalized() else {
            return 0;
        };
        self.serial = self.serial.checked_add(1).unwrap_or(1);
        self.reserved = Some(Flight {
            position: aim.origin,
            velocity: Vec3::new(dir.x * 7., dir.y * 7., dir.z * 7. + 1.6),
            trail: [aim.origin; TRAIL],
            age: 0,
            pulse: 0,
            pulse_total: pulse_ticks,
        });
        self.serial
    }

    pub fn confirm(&mut self, token: i32, consumed: bool) -> bool {
        if self.serial != token {
            return false;
        }
        let Some(flight) = self.reserved.take() else {
            return false;
        };
        if consumed {
            self.active = Some(flight);
        }
        consumed
    }

    pub fn pose(&self) -> Option<Pose<'_>> {
        self.active.as_ref().map(|f| Pose {
            position: f.position,
            spin: f.age as f32 * 0.09,
            trail: &f.trail[..(usize::from(f.age) / 3).min(TRAIL)],
            pulse: (f.pulse > 0).then_some(1. - f.pulse as f32 / f.pulse_total as f32),
        })
    }

    /// A potion hands its already-committed impact to the independent
    /// field slots, freeing the flight slot without resetting its serial.
    pub fn finish_contact(&mut self) {
        if self.active.is_some_and(|flight| flight.pulse > 0) {
            self.active = None;
        }
    }

    pub fn pulse_remaining(&self) -> u16 {
        self.active.as_ref().map_or(0, |flight| flight.pulse)
    }

    /// Sweep a complete 120 Hz displacement. Emit exactly one impact on
    /// contact; the payload owner may use the remaining ticks for an area.
    pub fn tick(&mut self, trace: impl FnOnce(AimRay, f32) -> Option<f32>) -> Option<Vec3> {
        let f = self.active.as_mut()?;
        if f.pulse > 0 {
            f.pulse -= 1;
            if f.pulse == 0 {
                self.active = None;
            }
            return None;
        }
        if f.age % 3 == 0 {
            f.trail.rotate_right(1);
            f.trail[0] = f.position;
        }
        f.age += 1;
        f.velocity.z -= 16. / 120.;
        let length = f.velocity.length() / 120.;
        let Ok(direction) = f.velocity.normalized() else {
            return None;
        };
        let contact = trace(
            AimRay {
                origin: f.position,
                direction,
            },
            length,
        );
        let d = contact.map_or(length, |v| (v - 0.012).clamp(0., length));
        f.position.x += d * direction.x;
        f.position.y += d * direction.y;
        f.position.z += d * direction.z;
        if contact.is_some() || f.age >= MAX_TICKS {
            f.pulse = f.pulse_total;
            return Some(f.position);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extended_pulse_does_not_emit_a_second_impact() {
        let aim = AimRay::from_angles(Vec3::new(1., 1., 1.), 0., 0.).unwrap();
        let mut item = Throwable::default();
        assert_eq!(item.reserve_with_pulse(1, aim, 0), 0);
        let token = item.reserve_with_pulse(1, aim, 360);
        assert!(item.confirm(token, true));
        assert!(item.tick(|_, _| Some(0.02)).is_some());
        assert_eq!(item.pulse_remaining(), 360);
        for remaining in (1..360).rev() {
            assert!(item.tick(|_, _| panic!("second flight")).is_none());
            assert_eq!(item.pulse_remaining(), remaining);
        }
        assert!(item.tick(|_, _| None).is_none());
        assert!(!item.busy());
    }

    #[test]
    fn one_inventory_debit_per_accepted_throw() {
        let aim = AimRay::from_angles(Vec3::new(1., 1., 1.), 0., 0.).unwrap();
        let mut item = Throwable::default();
        assert_eq!(item.reserve(0, aim), 0);
        let cancelled = item.reserve(2, aim);
        assert!(!item.confirm(cancelled, false));
        let id = item.reserve(2, aim);
        assert_ne!(id, 0);
        assert!(!item.confirm(cancelled, true));
        assert_eq!(item.reserve(2, aim), 0);
        assert!(item.confirm(id, true));
        assert!(!item.confirm(id, true));
        assert_eq!(item.reserve(1, aim), 0);
        let p = item.tick(|_, _| Some(0.02)).unwrap();
        assert!(p.y < 1.02);
        for _ in 0..200 {
            assert!(item.tick(|_, _| panic!("second contact")).is_none());
        }
        assert!(!item.busy());
        assert!(item.reserve(1, aim) > id);
    }
}
