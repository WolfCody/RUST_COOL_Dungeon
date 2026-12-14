// SPDX-License-Identifier: GPL-3.0-or-later
//! Isolated surface vehicle. The campaign is paused and never mutated by a drive.

const HALF_LENGTH: f32 = 1.92;
const HALF_WIDTH: f32 = 0.90;
// One tile is one metre. Both the HUD and motor mixer consume real m/s.
const FORWARD_LIMIT: f32 = 120.0 / 3.6;
const MANEUVER_SPEED: f32 = 5.4;
const REVERSE_LIMIT: f32 = 2.8;
const STEP: f64 = 1.0 / 120.0;
const REVERSE_DELAY: f32 = 0.22;
const MIN_IMPACT_SPEED: f32 = 1.25;
pub(super) const FRAME_LEN: usize = 11;

pub(super) struct SurfaceVehicle {
    blocked: Vec<u8>,
    width: usize,
    height: usize,
    // center x, center y, heading from +X, signed speed
    pose: [f32; 4],
    previous_pose: [f32; 4],
    steering: f32,
    reverse_hold: f32,
    carry: f64,
    chase_distance: f32,
}

impl SurfaceVehicle {
    pub(super) fn new(
        blocked: Vec<u8>,
        width: usize,
        height: usize,
        car_row: usize,
    ) -> Option<Self> {
        let pose = [12.0, car_row as f32 + 1.0, 0.0, 0.0];
        if width.checked_mul(height) != Some(blocked.len()) || !fits(pose, &blocked, width, height)
        {
            return None;
        }
        let mut car = Self {
            blocked,
            width,
            height,
            pose,
            previous_pose: pose,
            steering: 0.0,
            reverse_hold: 0.0,
            carry: 0.0,
            chase_distance: 3.9,
        };
        car.chase_distance = car.safe_chase_distance(pose);
        Some(car)
    }

    pub(super) fn advance(
        &mut self,
        seconds: f32,
        pedal: f32,
        steer: f32,
        brake: bool,
        hood: bool,
    ) -> Option<[f32; FRAME_LEN]> {
        if !seconds.is_finite() || !pedal.is_finite() || !steer.is_finite() {
            return None;
        }
        let seconds = seconds.clamp(0.0, 0.1);
        let pedal = deadzone(pedal, 0.04);
        let steer = deadzone(steer, 0.08);
        let mut impact = false;
        self.carry += f64::from(seconds);
        while self.carry >= STEP {
            self.carry -= STEP;
            self.previous_pose = self.pose;
            impact |= self.tick(pedal, steer, brake, STEP as f32);
        }
        // The car and camera share a single render sample even at 90/144 Hz.
        // Collision, speedometer and impact audio use the authoritative tick.
        let pose = self.render_pose();
        let safe = self.safe_chase_distance(pose);
        // Retract immediately at a wall; ease outward when it clears.
        self.chase_distance = approach(self.chase_distance, safe, 4.5 * seconds).min(safe);

        let [x, y, heading, speed] = pose;
        let (sin, cos) = heading.sin_cos();
        let (distance, z, pitch) = if hood {
            (-0.72, 1.45, -0.08)
        } else {
            (self.chase_distance, 2.46, -0.26)
        };
        Some([
            x,
            y,
            heading,
            speed,
            x - cos * distance,
            y - sin * distance,
            z,
            core::f32::consts::FRAC_PI_2 - heading,
            pitch,
            FORWARD_LIMIT,
            if impact { 1.0 } else { 0.0 },
        ])
    }

    fn render_pose(&self) -> [f32; 4] {
        let alpha = (self.carry / STEP) as f32;
        let [x, y, angle, _] = self.previous_pose;
        let [nx, ny, next_angle, speed] = self.pose;
        let turn = (next_angle - angle + core::f32::consts::PI).rem_euclid(core::f32::consts::TAU)
            - core::f32::consts::PI;
        [
            x + (nx - x) * alpha,
            y + (ny - y) * alpha,
            (angle + turn * alpha).rem_euclid(core::f32::consts::TAU),
            speed,
        ]
    }

    fn tick(&mut self, pedal: f32, steer: f32, brake: bool, dt: f32) -> bool {
        let old_speed = self.pose[3];
        // Preserve parking response and give the short city straight enough
        // stopping distance at full speed, including on the touch brake.
        let high_speed = ((old_speed - MANEUVER_SPEED) / 7.0).clamp(0.0, 1.0);
        let braking = 13.0 + high_speed * 11.0;
        let (target, rate) = if brake {
            self.reverse_hold = 0.0;
            (0.0, braking + 3.0)
        } else if pedal > 0.0 {
            self.reverse_hold = 0.0;
            if old_speed < -0.025 {
                (0.0, 12.0)
            } else {
                // Reserve the upper pedal range for the boulevard. Gentle
                // analog input still works in the older small motor courts.
                let target = pedal * (9.5 + (FORWARD_LIMIT - 9.5) * pedal.powi(3));
                (target, 5.4 + 5.6 * high_speed)
            }
        } else if pedal < 0.0 {
            if old_speed > 0.025 {
                self.reverse_hold = 0.0;
                (0.0, braking)
            } else {
                self.reverse_hold = (self.reverse_hold + dt).min(REVERSE_DELAY);
                if self.reverse_hold >= REVERSE_DELAY {
                    (pedal * REVERSE_LIMIT, 4.4)
                } else {
                    (0.0, 13.0)
                }
            }
        } else {
            self.reverse_hold = 0.0;
            // Free roll stops gradually instead of snapping to stationary.
            (0.0, 1.5 + old_speed.abs() * 0.22)
        };
        let speed = approach(old_speed, target, rate * dt);

        self.steering = approach(
            self.steering,
            steer,
            if steer == 0.0 { 9.0 } else { 6.0 } * dt,
        );
        // Easier parking at a crawl, less twitch at the end of the straight.
        let excess = (speed.abs() - MANEUVER_SPEED).max(0.0);
        let curvature = 0.68 / (1.0 + speed.abs() * 0.18 + 0.05 * excess * excess);
        let mut turn = -self.steering * speed * curvature * dt;
        // With binary touch steering a fraction of a degree of residual yaw
        // can drift the car across a whole lane. Ease into the straight only
        // after releasing the wheel, and only very near a road axis.
        if self.steering == 0.0 && speed > MANEUVER_SPEED {
            let axis = core::f32::consts::FRAC_PI_2;
            let correction = (self.pose[2] / axis).round() * axis - self.pose[2];
            if correction.abs() < 0.055 {
                turn = correction.clamp(-0.28 * dt, 0.28 * dt);
            }
        }
        let middle = self.pose[2] + turn * 0.5;
        let (sin, cos) = middle.sin_cos();
        let [x, y, heading, _] = self.pose;
        let at = |fraction: f32| {
            [
                x + cos * speed * dt * fraction,
                y + sin * speed * dt * fraction,
                (heading + turn * fraction).rem_euclid(core::f32::consts::TAU),
                speed,
            ]
        };
        let next = at(1.0);
        if fits(next, &self.blocked, self.width, self.height) {
            self.pose = next;
            return false;
        }
        // A tick can span 28 cm at 120 km/h. Stop at the last clear point
        // so holding gas cannot accelerate into that gap after the impact.
        let impact = old_speed.abs() >= MIN_IMPACT_SPEED;
        if impact {
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..10 {
                let mid = (low + high) * 0.5;
                if fits(at(mid), &self.blocked, self.width, self.height) {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            self.pose = at(low);
        }
        self.pose[3] = 0.0;
        // Holding a pedal against a wall must not retrigger impact audio.
        impact
    }

    fn safe_chase_distance(&self, pose: [f32; 4]) -> f32 {
        let [x, y, heading, _] = pose;
        let (sin, cos) = heading.sin_cos();
        let mut safe = 0.12;
        for step in 1..=32 {
            let distance = 0.12 + step as f32 * 0.118;
            let cx = x - cos * distance;
            let cy = y - sin * distance;
            if [-0.17, 0.0, 0.17]
                .iter()
                .any(|side| self.blocked_at(cx + sin * side, cy - cos * side))
            {
                break;
            }
            safe = distance;
        }
        safe
    }

    fn blocked_at(&self, x: f32, y: f32) -> bool {
        x < 0.0
            || y < 0.0
            || x >= self.width as f32
            || y >= self.height as f32
            || self.blocked[y as usize * self.width + x as usize] != 0
    }
}

fn deadzone(value: f32, threshold: f32) -> f32 {
    let value = value.clamp(-1.0, 1.0);
    value.signum() * ((value.abs() - threshold).max(0.0) / (1.0 - threshold))
}

fn approach(value: f32, target: f32, max_delta: f32) -> f32 {
    value + (target - value).clamp(-max_delta, max_delta)
}

// Separating-axis test: oriented body and its wheels against each nearby tile.
fn fits(pose: [f32; 4], blocked: &[u8], width: usize, height: usize) -> bool {
    let [x, y, heading, _] = pose;
    let (s, c) = heading.sin_cos();
    let ex = HALF_LENGTH * c.abs() + HALF_WIDTH * s.abs();
    let ey = HALF_LENGTH * s.abs() + HALF_WIDTH * c.abs();
    if x - ex < 0.0 || y - ey < 0.0 || x + ex >= width as f32 || y + ey >= height as f32 {
        return false;
    }
    let tile_projection = 0.5 * (c.abs() + s.abs());
    for cy in (y - ey).floor() as usize..=(y + ey).floor() as usize {
        for cx in (x - ex).floor() as usize..=(x + ex).floor() as usize {
            if blocked[cy * width + cx] == 0 {
                continue;
            }
            let dx = cx as f32 + 0.5 - x;
            let dy = cy as f32 + 0.5 - y;
            if dx.abs() <= ex + 0.5
                && dy.abs() <= ey + 0.5
                && (dx * c + dy * s).abs() <= HALF_LENGTH + tile_projection
                && (-dx * s + dy * c).abs() <= HALF_WIDTH + tile_projection
            {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> SurfaceVehicle {
        SurfaceVehicle::new(vec![0; 80 * 51], 80, 51, 22).unwrap()
    }

    #[test]
    fn coasts_and_brake_precedes_delayed_reverse() {
        let mut car = empty();
        for _ in 0..20 {
            car.advance(0.05, 1.0, 0.0, false, false).unwrap();
        }
        assert!(car.pose[0] > 14.0 && car.pose[3] > 5.0);
        car.advance(0.1, 0.0, 0.0, false, false).unwrap();
        assert!((4.8..5.4).contains(&car.pose[3]));
        while car.pose[3] > 0.0 {
            car.advance(1.0 / 120.0, -1.0, 0.0, false, false).unwrap();
        }
        car.advance(0.1, -1.0, 0.0, false, false).unwrap();
        assert_eq!(car.pose[3], 0.0);
        for _ in 0..10 {
            car.advance(0.1, -1.0, 0.0, false, false).unwrap();
        }
        assert_eq!(car.pose[3], -REVERSE_LIMIT);
        car.advance(0.1, 1.0, 0.0, true, false).unwrap();
        car.advance(0.1, 1.0, 0.0, true, false).unwrap();
        assert_eq!(car.pose[3], 0.0);
    }

    #[test]
    fn wall_blocks_high_speed_and_emits_one_impact() {
        let mut grid = vec![0; 25 * 51];
        for row in 0..51 {
            grid[row * 25 + 20] = 1;
        }
        let mut car = SurfaceVehicle::new(grid, 25, 51, 22).unwrap();
        let mut impacts = 0.0;
        for _ in 0..40 {
            impacts += car.advance(0.1, 1.0, 0.0, false, false).unwrap()[10];
        }
        assert!(car.pose[0] + HALF_LENGTH < 20.0);
        assert_eq!(car.pose[3], 0.0);
        assert_eq!(impacts, 1.0);
        assert!(!fits([19.0, 23.0, 0.7, 0.0], &car.blocked, 25, 51));
    }

    #[test]
    fn smoothing_and_reverse_change_turn_in_opposite_directions() {
        let mut car = empty();
        car.advance(0.05, 1.0, 1.0, false, false).unwrap();
        assert!((0.0..0.4).contains(&car.steering));
        assert!(car.pose[2] > 6.0);
        let mut reverse = empty();
        for _ in 0..7 {
            reverse.advance(0.05, -1.0, 1.0, false, false).unwrap();
        }
        assert!(reverse.pose[2] > 0.0 && reverse.pose[2] < 0.25);
        reverse.advance(0.1, 0.0, 0.05, false, false).unwrap();
        reverse.advance(0.1, 0.0, 0.05, false, false).unwrap();
        assert_eq!(reverse.steering, 0.0);
    }

    #[test]
    fn fixed_tick_matches_across_frame_rates_and_rejects_nonfinite() {
        let mut a = empty();
        let mut b = empty();
        for _ in 0..60 {
            a.advance(1.0 / 60.0, 0.85, 0.18, false, false).unwrap();
        }
        for _ in 0..120 {
            b.advance(1.0 / 120.0, 0.85, 0.18, false, false).unwrap();
        }
        assert_eq!(a.pose, b.pose);
        assert!(a.advance(0.1, f32::NAN, 0.0, false, false).is_none());
        assert_eq!(a.pose, b.pose);
    }

    fn town_car() -> SurfaceVehicle {
        use dungeon_core::surface_town::{new_town, surface_car_row, TownTiles, HEIGHT, WIDTH};
        let town = new_town(TownTiles {
            wall: 1,
            ground: 0,
            grass: 0,
            paving: 0,
            indoors: 0,
            door: 1,
            statue: 1,
            shelf: 1,
            barricade: 1,
            water: 1,
            exit: 1,
        });
        SurfaceVehicle::new(
            town.into_iter().map(|t| t as u8).collect(),
            WIDTH,
            HEIGHT,
            surface_car_row(WIDTH, HEIGHT).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn reach_120_kmh_from_parked_bay_then_stop_on_the_boulevard() {
        let mut car = town_car();
        let mut cruising_frames = 0;
        // Only inputs available on the touch pads. Sweep left out of the bay
        // then countersteer into the west lane, clear of the sealed inn.
        for frame in 0..480 {
            let steering = match frame {
                0..97 => -1.0,
                97..156 => 1.0,
                _ => 0.0,
            };
            let pedal = if cruising_frames < 60 { 1.0 } else { -1.0 };
            let output = car
                .advance(1.0 / 60.0, pedal, steering, false, false)
                .unwrap();
            assert_eq!(output[10], 0.0, "unexpected collision at {:?}", car.pose);
            assert!(output[3] <= output[9]);
            if output[3] == output[9] {
                assert!((output[3] * 3.6 - 120.0).abs() < 0.001);
                cruising_frames += 1;
            }
            if cruising_frames >= 60 && output[3] == 0.0 {
                break;
            }
        }
        assert_eq!(cruising_frames, 60);
        assert_eq!(car.pose[3], 0.0);
        assert!((5.0..8.0).contains(&car.pose[0]));
        assert!((120.0..140.0).contains(&car.pose[1]));
    }

    #[test]
    fn at_top_speed_a_single_tile_stops_the_car_even_on_a_long_frame() {
        let mut car = empty();
        car.pose[3] = FORWARD_LIMIT;
        car.blocked[23 * car.width + 16] = 1;
        let impact = car.advance(0.1, 1.0, 0.0, false, true).unwrap();
        assert_eq!(impact[10], 1.0);
        assert_eq!(impact[3], 0.0);
        assert!(car.pose[0] + HALF_LENGTH < 16.0);
        let stopped = car.advance(0.1, 1.0, 0.0, false, true).unwrap();
        assert_eq!(stopped[10], 0.0);
        assert!(car.pose[0] + HALF_LENGTH < 16.0);
    }

    #[test]
    fn high_refresh_camera_and_body_interpolate_the_same_fixed_ticks() {
        let mut car = empty();
        car.pose[3] = FORWARD_LIMIT;
        let mut last = car.advance(1.0 / 90.0, 1.0, 0.0, false, false).unwrap();
        for _ in 0..30 {
            let frame = car.advance(1.0 / 90.0, 1.0, 0.0, false, false).unwrap();
            for axis in [0, 4] {
                assert!((frame[axis] - last[axis] - FORWARD_LIMIT / 90.0).abs() < 0.0001);
            }
            last = frame;
        }
        car.previous_pose[2] = core::f32::consts::TAU - 0.02;
        car.pose[2] = 0.02;
        car.carry = STEP * 0.5;
        assert!(car.render_pose()[2].cos() > 0.999);
    }

    #[test]
    fn complete_lap_on_the_real_rust_motor_court() {
        let mut car = town_car();
        for (tx, ty) in [
            (18.0_f32, 24.8_f32),
            (19.4, 30.5),
            (19.4, 42.5),
            (17.0, 46.0),
            (8.0, 46.0),
            (5.5, 42.5),
            (5.5, 30.0),
            (7.4, 26.0),
            (12.0, 24.3),
        ] {
            let mut reached = false;
            for _ in 0..800 {
                let [x, y, angle, _] = car.pose;
                let dx = tx - x;
                let dy = ty - y;
                if dx.hypot(dy) < 1.15 {
                    reached = true;
                    break;
                }
                let difference = (dy.atan2(dx) - angle + core::f32::consts::PI)
                    .rem_euclid(core::f32::consts::TAU)
                    - core::f32::consts::PI;
                let frame = car
                    .advance(1.0 / 60.0, 0.4, -1.85 * difference, false, false)
                    .unwrap();
                assert_eq!(frame[10], 0.0, "impact at ({x}, {y}) toward ({tx}, {ty})");
            }
            assert!(reached, "failed to reach ({tx}, {ty}): {:?}", car.pose);
        }
    }

    #[test]
    fn chase_camera_stops_before_wall_without_affecting_hood_or_car() {
        let mut grid = vec![0; 25 * 51];
        for row in 0..51 {
            grid[row * 25 + 9] = 1;
        }
        let mut car = SurfaceVehicle::new(grid, 25, 51, 22).unwrap();
        let chase = car.advance(0.01, 0.0, 0.0, false, false).unwrap();
        let hood = car.advance(0.01, 0.0, 0.0, false, true).unwrap();
        assert!(chase[4] > 10.0 && chase[4] < 11.0);
        assert!(hood[4] > hood[0]);
        assert_eq!(&chase[..4], &hood[..4]);
    }
}
