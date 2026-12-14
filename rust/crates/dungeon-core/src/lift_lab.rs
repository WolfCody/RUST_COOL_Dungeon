//! Isolated two-storey fixture. Run with cargo run -p dungeon-core --example lift_lab.
//! Both corridors occupy the same XY footprint, x < 0. The adjoining shaft
//! occupies x >= 0. No campaign cells, save records or rendering dependencies.
//! Positions are millimetres and time is measured in 120 Hz ticks.

const STOREY: i32 = 3600;
const RADIUS: i32 = 250;
const HEIGHT: i32 = 1800;
const CLEARANCE: i32 = 3000;
const DOOR_TICKS: u8 = 36;
const DWELL: u8 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Landing {
    Lower,
    Upper,
}

impl Landing {
    fn z(self) -> i32 {
        match self {
            Self::Lower => 0,
            Self::Upper => STOREY,
        }
    }

    fn other(self) -> Self {
        match self {
            Self::Lower => Self::Upper,
            Self::Upper => Self::Lower,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Open(u8),
    Closing,
    Travelling,
    Opening,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cabin {
    z: i32,
    aperture: u8,
    phase: Phase,
    // Most recent stop. A bit per landing coalesces repeated button presses.
    stop: Landing,
    pending: [bool; 2],
}

impl Cabin {
    fn call(&mut self, floor: Landing) {
        if floor == self.stop && self.phase != Phase::Travelling {
            if self.phase == Phase::Closing {
                self.phase = Phase::Opening;
            }
        } else {
            self.pending[floor as usize] = true;
        }
    }

    fn step(&mut self, blocked: bool) {
        self.phase = match self.phase {
            Phase::Open(0) if self.pending[self.stop.other() as usize] && !blocked => {
                Phase::Closing
            }
            Phase::Open(t) => Phase::Open(t.saturating_sub(1)),
            Phase::Closing if blocked => Phase::Opening,
            Phase::Closing => {
                self.aperture -= 1;
                if self.aperture == 0 {
                    Phase::Travelling
                } else {
                    Phase::Closing
                }
            }
            Phase::Travelling => {
                let target = self.stop.other();
                self.z += (target.z() - self.z).clamp(-15, 15);
                if self.z == target.z() {
                    self.stop = target;
                    self.pending[target as usize] = false;
                    Phase::Opening
                } else {
                    Phase::Travelling
                }
            }
            Phase::Opening => {
                self.aperture = (self.aperture + 1).min(DOOR_TICKS);
                if self.aperture == DOOR_TICKS {
                    Phase::Open(DWELL)
                } else {
                    Phase::Opening
                }
            }
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lab {
    cabin: Cabin,
    x: i32,
    y: i32,
    feet: i32,
    previous_feet: i32,
    vz: i32,
}

impl Lab {
    fn reset() -> Self {
        Self {
            cabin: Cabin {
                z: 0,
                aperture: DOOR_TICKS,
                phase: Phase::Open(DWELL),
                stop: Landing::Lower,
                pending: [false; 2],
            },
            x: -1000,
            y: 0,
            feet: 0,
            previous_feet: 0,
            vz: 0,
        }
    }

    fn floor(&self) -> i32 {
        if self.x >= 0 {
            self.cabin.z
        } else if self.feet >= STOREY {
            STOREY
        } else {
            0
        }
    }

    fn step(&mut self, dx: i32, dy: i32, jump: bool) {
        self.previous_feet = self.feet;
        let floor = self.floor();
        let grounded = self.feet == floor;
        let aligned = self.cabin.z == floor;
        self.cabin.step(aligned && self.x.abs() < RADIUS);
        let mut next = (self.x + dx.clamp(-20, 20)).clamp(-4000 + RADIUS, 2000 - RADIUS);
        if !aligned || !matches!(self.cabin.phase, Phase::Open(_)) {
            next = if self.x < 0 {
                next.min(-RADIUS)
            } else {
                next.max(RADIUS)
            };
        }
        self.x = next;
        self.y = (self.y + dy.clamp(-20, 20)).clamp(-1000 + RADIUS, 1000 - RADIUS);
        let support = self.floor();
        // Only supported feet inherit platform displacement. Airborne motion
        // stays in world space and is swept against the new slab and roof.
        if grounded {
            self.feet = support;
            self.vz = if jump { 45 } else { 0 };
        }
        self.vz -= 1;
        let roof = support + CLEARANCE - HEIGHT;
        self.feet = (self.feet + self.vz).clamp(support, roof);
        if self.feet == support || self.feet == roof {
            self.vz = 0;
        }
    }

    fn eye(&self, alpha: f32) -> f32 {
        1600.0
            + self.previous_feet as f32
            + (self.feet - self.previous_feet) as f32 * alpha.clamp(0.0, 1.0)
    }
}

fn ride(hz: usize) -> Lab {
    let mut lab = Lab::reset();
    let ticks = 120 / hz;
    for frame in 0..6 * hz {
        if frame == hz {
            lab.cabin.call(Landing::Upper);
        }
        let dx = if frame < hz {
            20
        } else if frame >= 5 * hz {
            -20
        } else {
            0
        };
        for _ in 0..ticks {
            lab.step(dx, 0, false);
            if lab.cabin.aperture > 0 {
                assert_eq!(lab.cabin.z, lab.cabin.stop.z());
            }
            assert_eq!(lab.feet, lab.floor());
            assert!((lab.feet - lab.previous_feet).abs() <= 15);
        }
    }
    lab
}

/// Board or leave by walking across the actual portal, never by teleport.
pub struct TouchLift {
    lab: Lab,
    destination: i32,
}

impl TouchLift {
    pub fn reset() -> Self {
        Self {
            lab: Lab::reset(),
            destination: -1000,
        }
    }
    fn can_cross(&self) -> bool {
        self.lab.cabin.z == self.lab.floor() && matches!(self.lab.cabin.phase, Phase::Open(_))
    }
    pub fn press(&mut self, button: i32) {
        match button {
            1 if self.can_cross() => self.destination = -self.destination,
            2 => self.lab.cabin.call(Landing::Lower),
            3 => self.lab.cabin.call(Landing::Upper),
            _ => (),
        }
    }
    pub fn tick(&mut self) {
        self.lab.step(self.destination - self.lab.x, 0, false);
        if !self.can_cross() {
            self.destination = if self.lab.x < 0 { -1000 } else { 1000 };
        }
    }
    /// Status, cabin height, passenger height, horizontal position and door opening.
    pub fn frame(&self) -> [i32; 6] {
        let l = &self.lab;
        let status = match l.cabin.phase {
            Phase::Closing => 1,
            Phase::Travelling => 2,
            Phase::Opening => 3,
            Phase::Open(_) if !self.can_cross() => 4,
            Phase::Open(_) if l.x != self.destination => 5,
            Phase::Open(_) if l.x >= 0 => 6,
            Phase::Open(_) => 0,
        };
        [
            status,
            l.cabin.z,
            l.feet,
            l.x,
            l.cabin.aperture.into(),
            i32::from(self.destination > 0),
        ]
    }
}

/// Command-line smoke test for the same simulation as the title screen.
pub fn demo() {
    for hz in [30, 60, 120] {
        let result = ride(hz);
        assert_eq!(result.feet, STOREY);
        assert!(result.x < -RADIUS);
        println!("{hz} Hz: upper corridor, eye {} mm", result.eye(1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_calls_and_jumps_never_cross_a_closed_portal() {
        let mut lab = Lab::reset();
        let mut seed = 13_u32;
        for t in 0..30_000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            if seed % 101 == 0 {
                lab.cabin.call(if seed & 1 == 0 {
                    Landing::Lower
                } else {
                    Landing::Upper
                });
            }
            let before = lab;
            lab.step(
                if (t / 160) % 2 == 0 { 20 } else { -20 },
                10,
                seed % 41 == 0,
            );
            if (lab.x < 0) != (before.x < 0) {
                assert_eq!(before.floor(), lab.floor());
                assert_eq!(lab.cabin.aperture, DOOR_TICKS);
            }
            if before.cabin.z != lab.cabin.z {
                assert_eq!(lab.cabin.aperture, 0);
                assert!(lab.x.abs() >= RADIUS);
            }
            assert!((0..=CLEARANCE - HEIGHT).contains(&(lab.feet - lab.floor())));
            assert!((lab.feet - before.feet).abs() < 100);
        }
    }

    #[test]
    fn same_xy_different_floor() {
        let upper = ride(120);
        assert_eq!(ride(30), upper);
        assert_eq!(ride(60), upper);
        assert_eq!((upper.x, upper.y, upper.feet), (-1000, 0, STOREY));
        let mut lab = upper;
        lab.cabin.call(Landing::Lower);
        for _ in 0..500 {
            lab.step(20, 0, false);
        }
        assert_eq!((lab.x, lab.feet, lab.cabin.z), (-RADIUS, STOREY, 0));
    }

    #[test]
    fn threshold_and_closing_sensor_prevent_travel() {
        let mut lab = Lab::reset();
        lab.cabin.call(Landing::Upper);
        for _ in 0..50 {
            lab.step(20, 0, false);
        }
        for _ in 0..200 {
            lab.step(0, 0, false);
        }
        assert_eq!(lab.cabin.phase, Phase::Open(0));
        for _ in 0..24 {
            lab.step(20, 0, false);
        }
        assert!(lab.cabin.aperture < DOOR_TICKS);
        lab.cabin.step(true);
        assert_eq!(lab.cabin.phase, Phase::Opening);
        assert_eq!(lab.cabin.z, 0);
    }

    #[test]
    fn queued_return_jump_interpolation_and_reset() {
        let mut lab = Lab::reset();
        for _ in 0..100 {
            lab.step(20, 0, false);
        }
        lab.cabin.call(Landing::Upper);
        for _ in 0..50 {
            lab.step(0, 0, false);
        }
        assert_eq!(lab.eye(0.5), lab.eye(1.0) - 7.5);
        for _ in 0..10 {
            lab.cabin.call(Landing::Lower);
        }
        lab.step(0, 0, true);
        lab.step(0, 0, false);
        assert_eq!(lab.feet - lab.previous_feet, 43);
        for _ in 0..365 {
            lab.step(0, 0, false);
        }
        assert_eq!(lab.feet, STOREY);
        for _ in 0..400 {
            lab.step(-20, 0, false);
        }
        assert_eq!(lab.feet, 0);
        assert!(lab.x < -RADIUS);
        assert_eq!(lab.cabin.pending, [false; 2]);
        assert_eq!(Lab::reset().cabin.z, 0);
    }
}

/// Surface roof ride. The 2D anchor stays below the passenger throughout.
/// Only an open upper landing connects the cabin to the western catwalk.
pub struct RoofRide {
    lab: Lab,
    anchor: [i32; 2],
    previous_z: i32,
    descending: bool,
}

impl RoofRide {
    pub fn can_board(x: f32, y: f32) -> bool {
        (15.30..=16.70).contains(&x) && (73.30..=74.70).contains(&y)
    }
    pub fn board(x: f32, y: f32) -> Option<Self> {
        if !Self::can_board(x, y) {
            return None;
        }
        let mut lab = Lab::reset();
        lab.x = ((x - 15.) * 1000.).round() as i32;
        lab.y = ((y - 74.) * 1000.).round() as i32;
        lab.cabin.phase = Phase::Open(0);
        lab.cabin.call(Landing::Upper);
        Some(Self {
            anchor: [lab.x, lab.y],
            lab,
            previous_z: 0,
            descending: false,
        })
    }
    fn upstairs(&self) -> bool {
        self.lab.cabin.z == STOREY
            && matches!(self.lab.cabin.phase, Phase::Open(_))
            && !self.descending
    }
    pub fn action(&self) -> u8 {
        if !self.upstairs() {
            2
        } else if self.lab.x >= RADIUS && self.lab.feet == STOREY {
            3
        } else {
            4
        }
    }
    pub fn descend(&mut self) {
        if self.action() == 3 {
            self.descending = true;
        }
    }
    /// Returns true once the rider can hand back to the street controller.
    pub fn tick(&mut self, velocity: [f32; 2], jump: bool) -> bool {
        self.previous_z = self.lab.cabin.z;
        let (dx, dy, hop) = if self.upstairs() {
            let scale = 20. / velocity[0].hypot(velocity[1]).max(1.);
            (
                (velocity[0] * scale).round() as i32,
                (velocity[1] * scale).round() as i32,
                jump,
            )
        } else if self.descending {
            let dx = self.anchor[0] - self.lab.x;
            let dy = self.anchor[1] - self.lab.y;
            if dx == 0 && dy == 0 && self.lab.cabin.z == STOREY {
                self.lab.cabin.call(Landing::Lower);
            }
            (dx, dy, false)
        } else {
            (0, 0, false)
        };
        self.lab.step(dx, dy, hop);
        self.descending && self.lab.cabin.z == 0 && matches!(self.lab.cabin.phase, Phase::Open(_))
    }
    pub fn offset(&self) -> [f32; 3] {
        [
            (self.lab.x - self.anchor[0]) as f32 * 0.001,
            (self.lab.y - self.anchor[1]) as f32 * 0.001,
            self.lab.feet as f32 * 0.001,
        ]
    }
    pub fn platform(&self, alpha: f32) -> f32 {
        (self.previous_z as f32 + (self.lab.cabin.z - self.previous_z) as f32 * alpha.clamp(0., 1.))
            * 0.001
    }
}

#[test]
fn rooftop_ride_carries_walks_jumps_and_returns_to_anchor() {
    assert!(RoofRide::board(14.9, 74.).is_none());
    let mut r = RoofRide::board(16.3, 74.1).unwrap();
    for _ in 0..340 {
        assert!(!r.tick([-1., 0.], false));
        if r.action() == 2 {
            assert!((r.platform(1.) - r.offset()[2]).abs() < 0.001);
        }
    }
    for i in 0..300 {
        r.tick([-1., 0.], i == 12);
    }
    assert_eq!(r.action(), 4);
    assert!(r.offset()[0] < -4.9);
    r.descend();
    for _ in 0..300 {
        r.tick([1., 0.], false);
    }
    assert_eq!(r.action(), 3);
    r.descend();
    assert!((0..500).any(|_| r.tick([0., 0.], false)));
    assert_eq!(r.offset(), [0.; 3]);
}
