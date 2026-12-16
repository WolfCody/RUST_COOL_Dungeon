//! Immutable, platform-independent field HUD geometry and colors.
//! Normalized top-left coordinates are shared by input and presentation.
//! Android reads this packet once per layout, never on the render path.

pub const RECT_COUNT: usize = 16;
pub const FIELD_HUD_FLOATS: usize = RECT_COUNT * 4 + 16;
pub const EXTENDED_HUD_FLOATS: usize = FIELD_HUD_FLOATS + 4;

// ABI order: status, pack, exit, lean L/R, swap, light, jump, grenade,
// reset, interact, parry, primary, secondary, feedback, tactical.
const STANDARD: [[f32; 4]; RECT_COUNT] = [
    [0.024, 0.250, 0.270, 0.145],
    [0.024, 0.865, 0.138, 0.115],
    [0.838, 0.865, 0.138, 0.115],
    [0.024, 0.480, 0.104, 0.112],
    [0.141, 0.480, 0.104, 0.112],
    [0.720, 0.250, 0.108, 0.105],
    [0.860, 0.250, 0.116, 0.105],
    [0.860, 0.690, 0.116, 0.145],
    [0.860, 0.370, 0.116, 0.105],
    [0.720, 0.370, 0.108, 0.105],
    [0.860, 0.490, 0.116, 0.110],
    [0.024, 0.035, 0.130, 0.180],
    [0.840, 0.035, 0.136, 0.180],
    [0.720, 0.035, 0.108, 0.180],
    [0.310, 0.175, 0.388, 0.085],
    [0.168, 0.035, 0.128, 0.180],
];

// Preserve the four-finger Berserk control arrangement.
const BLADE: [[f32; 4]; RECT_COUNT] = [
    [0.170, 0.046, 0.136, 0.198],
    [0.134, 0.875, 0.106, 0.100],
    [0.024, 0.875, 0.098, 0.100],
    [0.026, 0.520, 0.104, 0.108],
    [0.143, 0.520, 0.104, 0.108],
    [0.760, 0.875, 0.106, 0.100],
    [0.878, 0.875, 0.098, 0.100],
    [0.860, 0.705, 0.116, 0.145],
    [0.865, 0.322, 0.111, 0.107],
    [0.742, 0.322, 0.111, 0.107],
    [0.842, 0.575, 0.134, 0.110],
    [0.032, 0.046, 0.124, 0.198],
    [0.844, 0.046, 0.124, 0.198],
    [0.718, 0.046, 0.112, 0.198],
    [0.316, 0.175, 0.388, 0.085],
    [0.612, 0.735, 0.116, 0.122],
];

// Straight-alpha RGBA: idle slate, emphasized, pressed bronze, brass edge.
const THEME: [f32; 16] = [
    0.035, 0.044, 0.047, 0.60, 0.055, 0.060, 0.050, 0.80, 0.23, 0.17, 0.09, 0.92, 0.65, 0.52, 0.31,
    0.75,
];

const CLAW_THEME: [f32; 16] = [
    0.025, 0.040, 0.044, 0.48, 0.045, 0.080, 0.081, 0.76, 0.12, 0.28, 0.25, 0.92, 0.40, 0.69, 0.62,
    0.85,
];
const CLAW_SLOTS: [f32; 4] = [0.180, 0.865, 0.640, 0.115];
const BLADE_SLOTS: [f32; 4] = [0.252, 0.875, 0.496, 0.100];

pub fn extended_hud_layout(blade: bool) -> [f32; EXTENDED_HUD_FLOATS] {
    let mut out = [0.0; EXTENDED_HUD_FLOATS];
    out[..FIELD_HUD_FLOATS].copy_from_slice(&field_hud_layout(blade));
    out[FIELD_HUD_FLOATS..].copy_from_slice(if blade { &BLADE_SLOTS } else { &CLAW_SLOTS });
    out
}

pub fn field_hud_layout(blade: bool) -> [f32; FIELD_HUD_FLOATS] {
    let rects = if blade { &BLADE } else { &STANDARD };
    let mut out = [0.0; FIELD_HUD_FLOATS];
    for (dst, rect) in out[..RECT_COUNT * 4].chunks_exact_mut(4).zip(rects) {
        dst.copy_from_slice(rect);
    }
    out[RECT_COUNT * 4..].copy_from_slice(if blade { &THEME } else { &CLAW_THEME });
    out
}

/// Adaptive firearm packet: legacy layout, six explicit slots, safe area.
pub const CLAW_FLOATS: usize = 116;
pub const MOVE_TOUCH: i32 = 22;
pub const LOOK_TOUCH: i32 = 23;

pub fn claw_layout(
    size: [f32; 2],
    insets: [f32; 4],
    scale: f32,
    alpha: f32,
) -> Option<[f32; CLAW_FLOATS]> {
    let [w, h] = size;
    if !w.is_finite()
        || !h.is_finite()
        || w <= 0.0
        || h <= 0.0
        || !insets.iter().all(|v| v.is_finite() && *v >= 0.0)
        || !scale.is_finite()
        || !alpha.is_finite()
    {
        return None;
    }
    let [l, t, r, b] = insets;
    let sw = w - l - r;
    let sh = h - t - b;
    if sw < w * 0.5 || sh < h * 0.5 {
        return None;
    }
    let safe = [l / w, t / h, sw / w, sh / h];
    let aspect = sw / sh;
    let guard = (0.23 / aspect).min(0.145);
    let fire = (0.34 / aspect).min(0.220);
    let aux = (0.19 / aspect).min(0.110);
    let fx = 0.975 - fire;
    let ax = fx - 0.018 - aux;
    let row_w = (1.35 / aspect).clamp(0.59, 0.72);
    let row_x = (1.0 - row_w) * 0.5;
    let gap = 0.008;
    let slot = (row_w - 6.0 * gap) / 7.0;
    let strip = [row_x + slot + gap, 0.865, 6.0 * slot + 5.0 * gap, 0.115];
    let rects = [
        [0.35, 0.720, 0.30, 0.125],
        [row_x, 0.865, slot, 0.115],
        [0.455, 0.145, 0.090, 0.085],
        [0.200, 0.585, 0.105, 0.115],
        [0.320, 0.585, 0.105, 0.115],
        [ax, 0.230, aux, 0.135],
        [0.025, 0.310, 0.100, 0.105],
        [0.865, 0.715, 0.110, 0.130],
        [0.025, 0.435, 0.100, 0.105],
        [0.140, 0.310, 0.100, 0.105],
        [0.735, 0.510, 0.135, 0.115],
        [0.025, 0.025, guard, 0.225],
        [fx, 0.025, fire, 0.320],
        [ax, 0.075, aux, 0.135],
        [0.455, 0.385, 0.280, 0.075],
        [0.043 + guard, 0.045, guard, 0.205],
    ];
    let scale = scale.clamp(0.75, 1.0);
    let transform = |[x, y, rw, rh]: [f32; 4], factor: f32| {
        [
            safe[0] + (x + rw * (1.0 - factor) * 0.5) * safe[2],
            safe[1] + (y + rh * (1.0 - factor) * 0.5) * safe[3],
            rw * factor * safe[2],
            rh * factor * safe[3],
        ]
    };
    let mut out = [0.0; CLAW_FLOATS];
    for (i, rect) in rects.into_iter().enumerate() {
        let factor = if i == 0 || i == 14 { 1.0 } else { scale };
        out[i * 4..i * 4 + 4].copy_from_slice(&transform(rect, factor));
    }
    let mut theme = CLAW_THEME;
    for i in [3, 7, 15] {
        theme[i] *= alpha.clamp(0.35, 1.0);
    }
    out[64..80].copy_from_slice(&theme);
    out[80..84].copy_from_slice(&transform(strip, 1.0));
    for i in 0..6 {
        let cell = [strip[0] + i as f32 * (slot + gap), strip[1], slot, strip[3]];
        out[84 + i * 4..88 + i * 4].copy_from_slice(&transform(cell, scale));
    }
    out[108..112].copy_from_slice(&safe);
    out[112..116].copy_from_slice(&transform([0.345, 0.145, 0.10, 0.29], 1.0));
    Some(out)
}

fn round_pad(index: usize) -> bool {
    matches!(index, 3 | 4 | 5 | 7 | 11 | 12 | 13 | 15)
}

fn hit(rect: &[f32], x: f32, y: f32, round: bool) -> bool {
    if rect[2] <= 0.0 || rect[3] <= 0.0 {
        return false;
    }
    let u = (x - rect[0]) / rect[2];
    let v = (y - rect[1]) / rect[3];
    if round {
        let dx = 2.0 * u - 1.0;
        let dy = 2.0 * v - 1.0;
        dx * dx + dy * dy <= 1.0
    } else {
        (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v)
    }
}

/// Only visible/available buttons capture touches. Existing owners are
/// independent; duplicate touches cannot steal fire or camera.
pub fn claw_touch(packet: &[f32; CLAW_FLOATS], x: f32, y: f32, enabled: u32, occupied: u32) -> i32 {
    if !x.is_finite() || !y.is_finite() || !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return -1;
    }
    for i in [12, 11, 15, 13, 5, 7, 10, 3, 4, 6, 9, 1, 2] {
        if enabled & (1 << i) != 0 && hit(&packet[i * 4..i * 4 + 4], x, y, round_pad(i)) {
            return if occupied & (1 << i) == 0 {
                i as i32
            } else {
                -1
            };
        }
    }
    for i in 0..6 {
        if enabled & (1 << (16 + i)) != 0 && hit(&packet[84 + i * 4..88 + i * 4], x, y, false) {
            return 16 + i as i32;
        }
    }
    let safe = &packet[108..112];
    let split = safe[0] + safe[2] * 0.46;
    let top = safe[1] + safe[3] * 0.27;
    let lane = if x < split && y >= top {
        MOVE_TOUCH
    } else if x >= split {
        LOOK_TOUCH
    } else {
        return -1;
    };
    if occupied & (1 << lane) != 0 {
        -1
    } else {
        lane
    }
}

/// Radial dead zone and normalized diagonal speed; sprint hysteresis.
pub fn claw_stick(right: f32, forward: f32, sprinting: bool) -> ([f32; 2], bool) {
    if !right.is_finite() || !forward.is_finite() {
        return ([0.0; 2], false);
    }
    let r = right.clamp(-4.0, 4.0);
    let f = forward.clamp(-4.0, 4.0);
    let length = r.hypot(f);
    if length <= 0.12 {
        return ([0.0; 2], false);
    }
    let magnitude = ((length - 0.12) / 0.88).min(1.0);
    let sprint = f >= (if sprinting { 0.86 } else { 0.96 })
        && r.abs() <= (if sprinting { 0.34 } else { 0.27 });
    ([r / length * magnitude, f / length * magnitude], sprint)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
    }

    #[test]
    fn controls_stay_in_view_and_never_overlap_quick_slots() {
        // Both strips are disjoint from combat controls.
        let interactive = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15];
        for (rects, quick_slots) in [(STANDARD, CLAW_SLOTS), (BLADE, BLADE_SLOTS)] {
            for rect in rects {
                assert!(rect.iter().all(|v| (0.0..=1.0).contains(v)));
                assert!(rect[2] > 0.0 && rect[3] > 0.0);
                assert!(rect[0] + rect[2] <= 1.0 && rect[1] + rect[3] <= 1.0);
            }
            for (rank, &index) in interactive.iter().enumerate() {
                assert!(!overlaps(rects[index], quick_slots));
                for &other in &interactive[rank + 1..] {
                    assert!(!overlaps(rects[index], rects[other]));
                }
            }
        }
    }

    #[test]
    fn claw_keeps_index_pads_high_and_thumb_lanes_clear() {
        assert_eq!(&extended_hud_layout(false)[FIELD_HUD_FLOATS..], &CLAW_SLOTS);
        assert_eq!(&extended_hud_layout(true)[FIELD_HUD_FLOATS..], &BLADE_SLOTS);
        for i in [11, 12, 13, 15] {
            assert!(STANDARD[i][1] + STANDARD[i][3] <= 0.25);
            assert!(STANDARD[i][2] * 480.0 >= 50.0);
            assert!(STANDARD[i][3] * 360.0 >= 60.0);
        }
        for rect in STANDARD {
            assert!(!overlaps(rect, [0.05, 0.65, 0.25, 0.18]));
            assert!(!overlaps(rect, [0.51, 0.49, 0.32, 0.35]));
        }
    }

    #[test]
    fn adaptive_four_finger_and_stick() {
        for (size, insets) in [
            ([480.0, 360.0], [0.0; 4]),
            ([1536.0, 691.0], [44.0, 8.0, 22.0, 10.0]),
            ([2400.0, 1080.0], [80.0, 0.0, 0.0, 20.0]),
        ] {
            for scale in [0.75, 1.0] {
                let p = claw_layout(size, insets, scale, 0.8).unwrap();
                let ids = [1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 15];
                let rect = |i: usize| -> [f32; 4] { p[i * 4..i * 4 + 4].try_into().unwrap() };
                for (rank, &i) in ids.iter().enumerate() {
                    let a = rect(i);
                    for &j in &ids[rank + 1..] {
                        assert!(!overlaps(a, rect(j)), "pads {i} and {j}");
                    }
                    for j in 0..6 {
                        let slot = p[84 + j * 4..88 + j * 4].try_into().unwrap();
                        assert!(!overlaps(a, slot));
                    }
                }
                let center = |i: usize| {
                    let a = rect(i);
                    (a[0] + a[2] * 0.5, a[1] + a[3] * 0.5)
                };
                let (fx, fy) = center(12);
                let (tx, ty) = center(15);
                let mut occupied = 0;
                for (x, y, expected) in [
                    (0.10, 0.78, MOVE_TOUCH),
                    (0.92, 0.96, LOOK_TOUCH),
                    (fx, fy, 12),
                    (tx, ty, 15),
                ] {
                    assert_eq!(claw_touch(&p, x, y, u32::MAX, occupied), expected);
                    occupied |= 1 << expected;
                }
                assert_eq!(claw_touch(&p, fx, fy, u32::MAX, occupied), -1);
                let (x, y) = center(10);
                assert_eq!(claw_touch(&p, x, y, 0, 0), LOOK_TOUCH);
                let s = &p[84..88];
                assert_eq!(
                    claw_touch(&p, s[0] + s[2] * 0.5, s[1] + s[3] * 0.5, 1 << 16, occupied),
                    16
                );
            }
        }
        assert_eq!(claw_stick(0.05, 0.05, false), ([0.0; 2], false));
        let (axis, sprint) = claw_stick(1.0, 1.0, false);
        assert!((axis[0].hypot(axis[1]) - 1.0).abs() < 0.0001);
        assert!(!sprint);
        assert!(claw_stick(0.0, 0.98, false).1);
        assert!(claw_stick(0.1, 0.90, true).1);
        assert!(!claw_stick(0.4, 0.99, true).1);
    }

    #[test]
    fn packet_order_and_theme_are_stable() {
        for (blade, rects) in [(false, STANDARD), (true, BLADE)] {
            let packet = field_hud_layout(blade);
            for (i, rect) in rects.iter().enumerate() {
                assert_eq!(&packet[i * 4..i * 4 + 4], rect);
            }
            assert_eq!(
                &packet[RECT_COUNT * 4..],
                if blade { &THEME } else { &CLAW_THEME }
            );
            assert!(THEME.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }
}
