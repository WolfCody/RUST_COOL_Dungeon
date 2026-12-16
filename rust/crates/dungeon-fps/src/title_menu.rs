//! Low-resolution, deterministic Wolf signal title screen.
//! No platform APIs, clocks, image assets or gameplay state.
pub const WIDTH: usize = 240;
pub const HEIGHT: usize = 112;
pub const SKIN_W: usize = 96;
pub const SKIN_H: usize = 128;
pub const BOXES: usize = 14;
pub const TICK_US: u32 = 125_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect(pub [f32; 4]);

impl Rect {
    pub fn contains(self, x: f32, y: f32) -> bool {
        let [l, t, w, h] = self.0;
        x >= l && x < l + w && y >= t && y < t + h
    }
}

/// ABI: enter, FPS, rankings, journal, settings, releases, about, lab,
/// exit, hide, badges, heading, version, new hero. Logical pixels.
pub fn layout(size: [f32; 2], insets: [f32; 4]) -> Option<[Rect; BOXES]> {
    let [w, h] = size;
    if !w.is_finite()
        || !h.is_finite()
        || w < 100.0
        || h < 100.0
        || !insets.iter().all(|v| v.is_finite() && *v >= 0.0)
    {
        return None;
    }
    let [l, t, r, b] = insets;
    let sw = w - l - r;
    let sh = h - t - b;
    if sw < w * 0.5 || sh < h * 0.5 {
        return None;
    }
    let rects = if w >= h {
        [
            [0.025, 0.52, 0.38, 0.20],
            [0.025, 0.75, 0.25, 0.15],
            [0.69, 0.035, 0.285, 0.125],
            [0.69, 0.175, 0.285, 0.125],
            [0.69, 0.455, 0.285, 0.125],
            [0.69, 0.595, 0.285, 0.125],
            [0.69, 0.735, 0.285, 0.125],
            [0.29, 0.75, 0.115, 0.15],
            [0.835, 0.875, 0.14, 0.105],
            [0.69, 0.875, 0.13, 0.105],
            [0.69, 0.315, 0.285, 0.125],
            [0.025, 0.035, 0.61, 0.25],
            [0.43, 0.92, 0.24, 0.06],
            [0.025, 0.35, 0.38, 0.14],
        ]
    } else {
        [
            [0.05, 0.19, 0.90, 0.12],
            [0.05, 0.33, 0.60, 0.09],
            [0.05, 0.55, 0.43, 0.09],
            [0.52, 0.55, 0.43, 0.09],
            [0.52, 0.66, 0.43, 0.09],
            [0.05, 0.77, 0.43, 0.09],
            [0.52, 0.77, 0.43, 0.09],
            [0.68, 0.33, 0.27, 0.09],
            [0.52, 0.88, 0.43, 0.075],
            [0.05, 0.88, 0.43, 0.075],
            [0.05, 0.66, 0.43, 0.09],
            [0.05, 0.025, 0.90, 0.15],
            [0.05, 0.96, 0.90, 0.035],
            [0.05, 0.44, 0.90, 0.09],
        ]
    };
    Some(rects.map(|[x, y, rw, rh]| Rect([l + x * sw, t + y * sh, rw * sw, rh * sh])))
}

pub fn hit(boxes: &[Rect; BOXES], x: f32, y: f32) -> Option<usize> {
    boxes
        .iter()
        .enumerate()
        .find_map(|(i, rect)| (is_action(i as i32) && rect.contains(x, y)).then_some(i))
}

/// A press must be released on the same action. No stale click on cancellation.
pub fn release(pressed: i32, released: i32) -> bool {
    is_action(pressed) && pressed == released
}

fn is_action(action: i32) -> bool {
    (0..11).contains(&action) || action == 13
}

pub fn skin_row(primary: bool, pressed: bool, hovered: bool) -> i32 {
    i32::from(primary) * 2 + i32::from(pressed || hovered)
}

/// Stateless clock: low 17 bits elapsed, next two pulse, upper 32 frame.
pub fn advance(clock: u64, dt: f32) -> u64 {
    advance_pulse(clock, dt, false)
}

/// A tap creates a two-frame restrained VHS tracking pulse.
pub fn advance_pulse(clock: u64, dt: f32, trigger: bool) -> u64 {
    let dt = if dt.is_finite() {
        dt.clamp(0.0, 0.25)
    } else {
        0.0
    };
    let elapsed = ((clock as u32) & 0x1ffff).min(TICK_US - 1) + (dt * 1_000_000.0).round() as u32;
    let tick = (clock >> 32) as u32;
    let steps = elapsed / TICK_US;
    let pulse = if trigger {
        2
    } else {
        pulse_ticks(clock).saturating_sub(steps)
    };
    (u64::from(tick.wrapping_add(steps)) << 32)
        | (u64::from(pulse) << 17)
        | u64::from(elapsed % TICK_US)
}

pub fn pulse_ticks(clock: u64) -> u32 {
    ((clock >> 17) & 3) as u32
}

fn hash(x: u32) -> u32 {
    let mut x = x;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

/// Perspective corridor with stone courses, repeated structural ribs, a
/// distant door, emergency lamp, restrained VHS noise and drifting dust.
pub fn background(tick: u32, aspect: f32, out: &mut [u8]) {
    background_pulse(tick, aspect, 0, out);
}

pub fn background_pulse(tick: u32, aspect: f32, pulse: u32, out: &mut [u8]) {
    if out.len() != WIDTH * HEIGHT * 4 {
        return;
    }
    let aspect = if aspect.is_finite() {
        aspect.clamp(0.55, 3.2)
    } else {
        2.0
    };
    let time = (tick % 4800) as f32 * 0.125;
    let flicker = 0.86 + 0.09 * (time * 3.1).sin() + 0.05 * (time * 9.7).cos();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let tracking = if pulse > 0 && (y + (tick % 29) as usize) % 29 < 2 {
                0.012 * pulse.min(2) as f32
            } else {
                0.0
            };
            let u = (x as f32 / WIDTH as f32 - 0.50 + tracking) * aspect;
            let v = y as f32 / HEIGHT as f32 - 0.48;
            let z_wall = 0.74 / u.abs().max(0.001);
            let z_floor = if v >= 0.0 { 0.54 } else { 0.63 } / v.abs().max(0.001);
            let z = z_wall.min(z_floor).min(13.0);
            let end = z >= 12.99;
            let wall = z_wall < z_floor;
            let coord = if wall { v * z } else { u * z };
            let brick = (coord * 2.0 + (z * 1.4).floor() * 0.5).rem_euclid(1.0);
            let seam = (z * 1.4).fract() < 0.045 || brick < 0.04;
            let rib = z.rem_euclid(2.25) < 0.23;
            let mut shade = if end {
                5.0
            } else {
                17.0 + 37.0 / (1.0 + z * 0.62)
            };
            if seam {
                shade *= 0.52;
            }
            if rib {
                shade *= 0.46;
            }
            if wall {
                shade *= 0.83;
            }
            let lamp = ((u - 0.02).powi(2) + (v + 0.25).powi(2) * 1.9).sqrt();
            let glow = (1.0 - lamp * 2.6).max(0.0).powi(3) * 66.0 * flicker;
            let door = end && u.abs() < 0.045 && v > -0.036 && v < 0.040;
            if door {
                shade += 12.0;
            }
            let eye = end && (u.abs() - 0.014).abs() < 0.008 && (v + 0.004).abs() < 0.007;
            let noise =
                (hash((x as u32) ^ (y as u32 * 4099) ^ (tick.wrapping_mul(7919))) & 7) as f32 - 3.0;
            let scan = if y & 1 == 0 { 0.82 } else { 1.0 };
            let vignette = (1.0 - (u * u * 0.36 + v * v * 1.5)).clamp(0.30, 1.0);
            let dust = (hash(x as u32 ^ (y as u32 + tick / 2).wrapping_mul(257)) & 8191) == 1;
            let base = (shade + noise + if dust { 30.0 } else { 0.0 }) * scan * vignette;
            let edge = if rib || seam { u.signum() * 2.0 } else { 0.0 };
            let rgb = [
                base * 0.78 + glow + edge + if eye { 135.0 * flicker } else { 0.0 },
                base * 0.95 + glow * 0.24,
                base + glow * 0.08 - edge,
            ];
            let p = (y * WIDTH + x) * 4;
            for (i, value) in rgb.into_iter().enumerate() {
                out[p + i] = (value.clamp(0.0, 255.0) / 3.0).round() as u8 * 3;
            }
            out[p + 3] = 255;
        }
    }
}

/// Four shared chamfered button skins: secondary, pressed, CTA, CTA pressed.
pub fn skins(out: &mut [u8]) {
    if out.len() != SKIN_W * SKIN_H * 4 {
        return;
    }
    for y in 0..SKIN_H {
        let row = y / 32;
        let yy = y % 32;
        for x in 0..SKIN_W {
            let edge = x.min(SKIN_W - 1 - x);
            let vertical = yy.min(31 - yy);
            let inside = edge + vertical >= 5;
            let rim = edge < 1 || vertical < 1 || edge + vertical < 7;
            let primary = row >= 2;
            let pressed = row & 1 == 1;
            let mut rgba: [u8; 4] = if !inside {
                [0, 0, 0, 0]
            } else if rim || (x < 5 && yy > 5 && yy < 26) {
                if primary {
                    [214, 161, 91, 255]
                } else {
                    [83, 124, 120, 235]
                }
            } else if pressed {
                [66, 91, 85, 250]
            } else if primary {
                [76, 53, 30, 242]
            } else {
                [13, 24, 26, 221]
            };
            let p = (y * SKIN_W + x) * 4;
            let alpha = u16::from(rgba[3]);
            for channel in &mut rgba[..3] {
                *channel = (u16::from(*channel) * alpha / 255) as u8;
            }
            out[p..p + 4].copy_from_slice(&rgba);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_safe_and_non_overlapping() {
        for size in [
            [240.0, 160.0],
            [480.0, 270.0],
            [1536.0, 691.0],
            [1024.0, 768.0],
            [135.0, 225.0],
        ] {
            for insets in [[0.0; 4], [12.0, 5.0, 18.0, 7.0]] {
                let boxes = layout(size, insets).unwrap();
                for (i, rect) in boxes.iter().enumerate() {
                    let [x, y, w, h] = rect.0;
                    assert!(x >= insets[0] && y >= insets[1]);
                    assert!(x + w <= size[0] - insets[2] && y + h <= size[1] - insets[3]);
                    if is_action(i as i32) {
                        assert_eq!(hit(&boxes, x + w * 0.5, y + h * 0.5), Some(i));
                    }
                    for other in &boxes[i + 1..] {
                        let [a, b, c, d] = other.0;
                        assert!(x + w <= a || a + c <= x || y + h <= b || b + d <= y);
                    }
                }
            }
        }
        assert!(layout([f32::NAN, 160.0], [0.0; 4]).is_none());
        assert!(layout([240.0, 160.0], [100.0, 0.0, 100.0, 0.0]).is_none());
    }

    #[test]
    fn clock_and_transition() {
        assert_eq!(advance(0, 0.0625) >> 32, 0);
        assert_eq!(advance(advance(0, 0.0625), 0.0625) >> 32, 1);
        assert_eq!(advance(0, 5.0) >> 32, 2);
        assert!(release(0, 0));
        assert!(!release(0, 1));
        assert!(!release(0, -1));
        assert!(!release(-1, -1));
        assert!(release(13, 13));
        assert!(!release(11, 11));
        assert_eq!(skin_row(true, true, false), 3);
        assert_eq!(skin_row(false, false, true), 1);
        let pressed = advance_pulse(0, 0.0, true);
        assert_eq!(pulse_ticks(pressed), 2);
        assert_eq!(pulse_ticks(advance(pressed, 0.125)), 1);
        assert_eq!(pulse_ticks(advance(pressed, 0.25)), 0);
    }

    #[test]
    fn artwork_is_bounded_and_alive() {
        let mut a = vec![0; WIDTH * HEIGHT * 4];
        let mut b = a.clone();
        background(0, 2.2, &mut a);
        background(0, 2.2, &mut b);
        assert_eq!(a, b);
        background(9, 2.2, &mut b);
        assert_ne!(a, b);
        assert!(b.chunks_exact(4).all(|p| p[3] == 255));
        let mut skin = vec![0; SKIN_W * SKIN_H * 4];
        skins(&mut skin);
        assert_eq!(skin[3], 0);
        assert_ne!(
            &skin[0..SKIN_W * 32 * 4],
            &skin[SKIN_W * 32 * 4..SKIN_W * 64 * 4]
        );
    }
}
