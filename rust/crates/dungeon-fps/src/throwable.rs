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
        if self.busy() || count <= 0 || !aim.origin.length().is_finite() {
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
            pulse: (f.pulse > 0).then_some(1. - f.pulse as f32 / PULSE_TICKS as f32),
        })
    }

    /// Sweep a complete 120 Hz displacement. Emit one pulse on the first
    /// contact and leave the remaining ticks for presentation only.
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
            f.pulse = PULSE_TICKS;
            return Some(f.position);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
