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
const CRUISE: i32 = 15;
const RAMP: i32 = 12;
const TRAVEL: i32 = STOREY / CRUISE + RAMP;
const WALK: i32 = 20;

// Integrate a trapezoidal velocity curve from absolute tick time. Rounding
// only the resulting position keeps the return trip exactly symmetric.
fn travel_distance(t: i32) -> i32 {
    let ramp_distance = |n: i32| (CRUISE * n * n + RAMP) / (2 * RAMP);
    if t < RAMP {
        ramp_distance(t)
    } else if t > TRAVEL - RAMP {
        STOREY - ramp_distance(TRAVEL - t)
    } else {
        CRUISE * (t - RAMP / 2)
    }
}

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
    travel_tick: i32,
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
                    self.travel_tick = 0;
                    Phase::Travelling
                } else {
                    Phase::Closing
                }
            }
            Phase::Travelling => {
                let target = self.stop.other();
                self.travel_tick += 1;
                let distance = travel_distance(self.travel_tick);
                self.z = match self.stop {
                    Landing::Lower => distance,
                    Landing::Upper => STOREY - distance,
                };
                if self.travel_tick == TRAVEL {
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
                travel_tick: 0,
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
        let mut next = (self.x + dx.clamp(-WALK, WALK)).clamp(-4000 + RADIUS, 2000 - RADIUS);
        if !aligned || !matches!(self.cabin.phase, Phase::Open(_)) {
            next = if self.x < 0 {
                next.min(-RADIUS)
            } else {
                next.max(RADIUS)
            };
        }
        self.x = next;
        self.y = (self.y + dy.clamp(-WALK, WALK)).clamp(-1000 + RADIUS, 1000 - RADIUS);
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
    fn travel_ramps_mirror_and_keep_cruise_limit() {
        let mut previous = 0;
        for t in 1..=TRAVEL {
            let step = travel_distance(t) - travel_distance(t - 1);
            assert_eq!(travel_distance(t) + travel_distance(TRAVEL - t), STOREY);
            assert!((1..=CRUISE).contains(&step));
            assert!((step - previous).abs() <= 2);
            previous = step;
        }
        assert_eq!(previous, 1);
        assert_eq!(travel_distance(TRAVEL), STOREY);
    }

    #[test]
    fn east_gate_is_closed_throughout_travel_in_both_directions() {
        let mut ride = RoofRide::board(16., 74.).unwrap();
        for landing in [STOREY, 0] {
            assert_eq!(ride.gate_closed(1.), 0.);
            if landing == 0 {
                ride.descend();
            }
            let mut previous = 0.;
            let mut opening = 0;
            let mut closing = 0;
            for _ in 0..480 {
                let before = ride.lab.cabin.z;
                ride.tick([0.; 2], false);
                let closed = ride.gate_closed(1.);
                assert_eq!(ride.gate_closed(0.), previous);
                assert!((ride.gate_closed(0.5) - (previous + closed) * 0.5).abs() < 1e-6);
                if before != ride.lab.cabin.z {
                    assert_eq!((previous, closed), (1., 1.));
                }
                closing += u8::from(closed > previous);
                opening += u8::from(closed < previous);
                previous = closed;
                if ride.lab.cabin.z == landing && closed == 0. {
                    break;
                }
            }
            assert_eq!((closing, opening), (DOOR_TICKS, DOOR_TICKS));
            assert_eq!(ride.lab.cabin.z, landing);
        }
    }

    #[test]
    fn opposite_corner_descent_returns_smoothly_to_boarding_point() {
        for (x, y, direction) in [(15.3, 73.3, 1.), (16.7, 74.7, -1.)] {
            let mut ride = RoofRide::board(x, y).unwrap();
            for _ in 0..340 {
                ride.tick([0.; 2], false);
            }
            for _ in 0..230 {
                ride.tick([1., direction], false);
            }
            assert_eq!(ride.lab.x, 2000 - RADIUS);
            assert_eq!(ride.lab.y, direction as i32 * (1000 - RADIUS));
            ride.descend();
            for _ in 0..480 {
                let before = ride.lab;
                let done = ride.tick([-1., -1.], true);
                let dx = ride.lab.x - before.x;
                let dy = ride.lab.y - before.y;
                assert!(dx * dx + dy * dy <= (WALK + 2).pow(2));
                assert!(ride.lab.x >= RADIUS);
                if ride.lab.cabin.z < STOREY {
                    assert_eq!([ride.lab.x, ride.lab.y], ride.anchor);
                }
                if done {
                    break;
                }
            }
            assert_eq!(ride.offset(), [0.; 3]);
            assert_eq!(ride.lab.cabin.aperture, DOOR_TICKS);
        }
    }

    #[test]
    fn rooftop_slow_motion_stops_and_held_jump_does_not_repeat() {
        let mut ride = RoofRide::board(16., 74.).unwrap();
        for _ in 0..340 {
            ride.tick([0.; 2], false);
        }
        for _ in 0..50 {
            ride.tick([0.0125, 0.], false);
        }
        assert!((1012..=1013).contains(&ride.lab.x));
        ride.tick([0.; 2], true);
        assert!(ride.lab.feet > STOREY);
        ride.descend();
        assert!(!ride.descending);
        let x = ride.lab.x;
        for _ in 0..125 {
            ride.tick([0.; 2], true);
            assert_eq!(ride.lab.x, x);
        }
        assert_eq!(ride.action(), 3);
    }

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
    previous_aperture: u8,
    descending: bool,
    speed: [f32; 2],
    remainder: [f32; 2],
    jump_held: bool,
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
            previous_aperture: DOOR_TICKS,
            descending: false,
            speed: [0.; 2],
            remainder: [0.; 2],
            jump_held: false,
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
            self.speed = [0.; 2];
            self.remainder = [0.; 2];
        }
    }

    // Approach the requested velocity in eight ticks. Keep submillimetre
    // displacement so slow or diagonal input doesn't quantize to a dead zone.
    fn walk(&mut self, axis: [f32; 2]) -> [i32; 2] {
        let [x, y] = axis;
        let scale = WALK as f32 / x.hypot(y).max(1.);
        let target = if x.is_finite() && y.is_finite() {
            [x * scale, y * scale]
        } else {
            [0.; 2]
        };
        let dx = target[0] - self.speed[0];
        let dy = target[1] - self.speed[1];
        let rate = 2.5 / dx.hypot(dy).max(2.5);
        std::array::from_fn(|i| {
            self.speed[i] += (target[i] - self.speed[i]) * rate;
            if self.speed[i] == 0. {
                return 0;
            }
            let distance = self.speed[i] + self.remainder[i];
            let step = distance.round();
            self.remainder[i] = distance - step;
            step as i32
        })
    }

    /// Returns true once the rider can hand back to the street controller.
    pub fn tick(&mut self, velocity: [f32; 2], jump: bool) -> bool {
        self.previous_z = self.lab.cabin.z;
        self.previous_aperture = self.lab.cabin.aperture;
        let hop = self.upstairs() && jump && !self.jump_held;
        self.jump_held = jump;
        let [dx, dy] = if self.upstairs() {
            self.walk(velocity)
        } else if self.descending {
            let dx = self.anchor[0] - self.lab.x;
            let dy = self.anchor[1] - self.lab.y;
            if dx == 0 && dy == 0 {
                if self.lab.cabin.z == STOREY {
                    self.lab.cabin.call(Landing::Lower);
                }
                [0; 2]
            } else {
                // Ease into the saved position at walking speed. Never pass
                // the anchor or leave the platform while re-aligning.
                let [sx, sy] = self.walk([dx as f32 / 90., dy as f32 / 90.]);
                [
                    sx.clamp(dx.min(0), dx.max(0)),
                    sy.clamp(dy.min(0), dy.max(0)),
                ]
            }
        } else {
            [0; 2]
        };
        let intended = [self.lab.x + dx, self.lab.y + dy];
        self.lab.step(dx, dy, hop);
        for (i, actual) in [self.lab.x, self.lab.y].into_iter().enumerate() {
            if intended[i] != actual {
                self.speed[i] = 0.;
                self.remainder[i] = 0.;
            }
        }
        self.descending && self.lab.cabin.z == 0 && matches!(self.lab.cabin.phase, Phase::Open(_))
    }
    pub fn offset(&self) -> [f32; 3] {
        [
            (self.lab.x - self.anchor[0]) as f32 * 0.001,
            (self.lab.y - self.anchor[1]) as f32 * 0.001,
            self.lab.feet as f32 * 0.001,
        ]
    }
    /// Interpolate the same door actuator that interlocks platform travel.
    /// Closure is zero when both leaves are nested at the east corners.
    pub fn gate_closed(&self, alpha: f32) -> f32 {
        let t = if alpha.is_finite() {
            alpha.clamp(0., 1.)
        } else {
            0.
        };
        let previous = f32::from(self.previous_aperture);
        let current = f32::from(self.lab.cabin.aperture);
        1. - (previous + (current - previous) * t) / f32::from(DOOR_TICKS)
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

/// Experimental all-stop shuttle. A set bit means a passenger is waiting
/// or wants to disembark. Serve every landing en route, reverse only after
/// exhausting calls ahead. Each leg reuses the two-floor door interlock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shuttle {
    cabin: Cabin,
    floors: u8,
    floor: u8,
    up: bool,
    calls: u32,
}

impl Shuttle {
    /// Ground floor is 0. All landings are STOREY millimetres apart.
    pub fn new(floors: u8) -> Option<Self> {
        if !(2..=32).contains(&floors) {
            return None;
        }
        Some(Self {
            cabin: Lab::reset().cabin,
            floors,
            floor: 0,
            up: true,
            calls: 0,
        })
    }

    /// Invalid calls have no effect. Calling a departing car from the
    /// threshold reopens the doors until the platform starts moving.
    pub fn call(&mut self, floor: u8) -> bool {
        if floor >= self.floors {
            return false;
        }
        if floor == self.floor && self.cabin.phase != Phase::Travelling {
            self.cabin.call(self.cabin.stop);
        } else {
            self.calls |= 1_u32 << floor;
        }
        true
    }

    /// A navigation edge is usable only once the doors are fully open.
    pub fn open_floor(&self) -> Option<u8> {
        matches!(self.cabin.phase, Phase::Open(_)).then_some(self.floor)
    }

    pub fn height_mm(&self) -> i32 {
        // The local cabin alternates lower/upper endpoints on successive
        // legs. Measure displacement from its last endpoint in either case.
        let distance = (self.cabin.z - self.cabin.stop.z()).abs();
        let origin = i32::from(self.floor) * STOREY;
        if self.up {
            origin + distance
        } else {
            origin - distance
        }
    }

    /// One 120 Hz step. Returns signed displacement for grounded riders.
    pub fn tick(&mut self, blocked: bool) -> i32 {
        let before = self.height_mm();
        if self.calls != 0 && self.cabin.phase == Phase::Open(0) && !blocked {
            let here = 1_u32 << self.floor;
            let above = self.calls & !(here | (here - 1)) != 0;
            let below = self.calls & (here - 1) != 0;
            self.up = above && (self.up || !below);
            self.cabin.call(self.cabin.stop.other());
        }
        let start = self.cabin.stop;
        self.cabin.step(blocked);
        if self.cabin.stop != start {
            self.floor = if self.up {
                self.floor + 1
            } else {
                self.floor - 1
            };
            self.calls &= !(1_u32 << self.floor);
        }
        self.height_mm() - before
    }
}

#[cfg(test)]
mod shuttle_tests {
    use super::*;

    #[test]
    fn shuttle_serves_intermediate_landings_and_returns_for_late_calls() {
        let mut car = Shuttle::new(4).unwrap();
        car.call(3);
        let mut feet = 0;
        let mut stops = Vec::new();
        for _ in 0..3000 {
            let was_open = car.open_floor().is_some();
            let delta = car.tick(false);
            assert!(delta.abs() <= CRUISE);
            feet += delta;
            assert_eq!(feet, car.height_mm());
            if delta != 0 {
                assert_eq!(car.cabin.aperture, 0);
            }
            if feet == STOREY + 1 && delta > 0 {
                car.call(0);
                car.call(0);
                car.call(2);
            }
            if let Some(floor) = car.open_floor() {
                assert_eq!(feet, i32::from(floor) * STOREY);
                if !was_open {
                    stops.push(floor);
                }
            }
        }
        assert_eq!(stops, [1, 2, 3, 2, 1, 0]);
        assert_eq!(car.calls, 0);
    }

    #[test]
    fn shuttle_reopens_without_losing_the_top_call() {
        assert!(Shuttle::new(1).is_none());
        assert!(Shuttle::new(33).is_none());
        let mut car = Shuttle::new(32).unwrap();
        assert!(!car.call(32));
        assert!(car.call(31));
        for _ in 0..100 {
            car.tick(false);
        }
        assert_eq!(car.cabin.phase, Phase::Closing);
        for _ in 0..200 {
            car.tick(true);
        }
        assert_eq!(car.open_floor(), Some(0));
        car.tick(false);
        car.call(0);
        car.tick(false);
        assert_eq!(car.open_floor(), Some(0));
        for _ in 0..13000 {
            car.tick(false);
        }
        assert_eq!(car.open_floor(), Some(31));
        assert_eq!(car.height_mm(), 31 * STOREY);
    }

    #[test]
    #[ignore = "manual release-mode CPU benchmark"]
    fn shuttle_tick_bench() {
        use std::hint::black_box;
        use std::time::Instant;
        let mut car = Shuttle::new(8).unwrap();
        let ticks = 1_000_000;
        let start = Instant::now();
        for _ in 0..ticks {
            match car.open_floor() {
                Some(0) => car.call(7),
                Some(7) => car.call(0),
                _ => false,
            };
            black_box(car.tick(black_box(false)));
        }
        let elapsed = start.elapsed();
        println!("shuttle: {:?} per tick", elapsed / ticks);
        black_box(car);
    }
}

/// Only the two main campaign landings participate. A branch, locked gate
/// or local staircase must continue to use its original transition.
pub fn campaign_stop(depth: i32, tile: i32) -> Option<i32> {
    match (depth, tile) {
        (1, 8) => Some(2),
        (2, 7) => Some(1),
        _ => None,
    }
}

/// The existing campaign loader owns the cut between the sealed cabin
/// and the destination. No second floor is generated on the simulation thread.
#[derive(Debug, Clone, Copy)]
pub struct CampaignRide {
    cabin: Cabin,
    pub destination: i32,
    arriving: bool,
}

impl CampaignRide {
    pub fn depart(depth: i32, tile: i32) -> Option<Self> {
        let destination = campaign_stop(depth, tile)?;
        let mut cabin = Lab::reset().cabin;
        if depth == 1 {
            cabin.stop = Landing::Upper;
            cabin.z = STOREY;
        }
        cabin.phase = Phase::Closing;
        Some(Self {
            cabin,
            destination,
            arriving: false,
        })
    }

    pub fn arrive(depth: i32) -> Option<Self> {
        let mut ride = Self::depart(depth, if depth == 1 { 8 } else { 7 })?;
        ride.cabin.phase = Phase::Opening;
        ride.cabin.aperture = 0;
        ride.arriving = true;
        ride.destination = depth;
        Some(ride)
    }

    pub fn tick(&mut self) {
        if !self.sealed_at_destination() {
            self.cabin.step(false);
        }
    }

    pub fn sealed_at_destination(&self) -> bool {
        !self.arriving && self.cabin.phase == Phase::Opening
    }

    pub fn finished(&self) -> bool {
        self.arriving && matches!(self.cabin.phase, Phase::Open(_))
    }

    pub fn height(&self) -> f32 {
        self.cabin.z as f32 * 0.001
    }

    pub fn aperture(&self) -> f32 {
        f32::from(self.cabin.aperture) / f32::from(DOOR_TICKS)
    }
}

#[cfg(test)]
mod campaign_tests {
    use super::*;

    #[test]
    fn cut_only_with_closed_doors_and_open_on_real_destination() {
        for (depth, tile) in [(1, 8), (2, 7)] {
            let mut trip = CampaignRide::depart(depth, tile).unwrap();
            let start = trip.height();
            for _ in 0..400 {
                let z = trip.height();
                trip.tick();
                if z != trip.height() {
                    assert_eq!(trip.aperture(), 0.);
                }
            }
            assert!(trip.sealed_at_destination());
            assert_eq!(trip.destination, 3 - depth);
            assert!((trip.height() - start).abs() > 3.5);
            let mut opening = CampaignRide::arrive(trip.destination).unwrap();
            assert_eq!(opening.height(), trip.height());
            assert_eq!(opening.aperture(), 0.);
            for _ in 0..DOOR_TICKS {
                opening.tick();
            }
            assert!(opening.finished());
        }
        for (d, t) in [(0, 8), (1, 7), (2, 8), (3, 7), (1, 16)] {
            assert!(CampaignRide::depart(d, t).is_none());
        }
    }
}
