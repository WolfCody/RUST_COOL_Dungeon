//! Immutable, platform-independent field HUD geometry and colors.
//! Normalized top-left coordinates are shared by input and presentation.
//! Android reads this packet once per layout, never on the render path.

pub const RECT_COUNT: usize = 16;
pub const FIELD_HUD_FLOATS: usize = RECT_COUNT * 4 + 16;
pub const EXTENDED_HUD_FLOATS: usize = FIELD_HUD_FLOATS + 4;
pub const BLADE_STYLE_HUD_FLOATS: usize = EXTENDED_HUD_FLOATS + 4;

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

/// Reuse the modern support palette without changing any combat/input bounds.
/// The last rectangle only places the resting movement indicator.
pub fn styled_blade_hud() -> [f32; BLADE_STYLE_HUD_FLOATS] {
    let mut out = [0.0; BLADE_STYLE_HUD_FLOATS];
    out[..EXTENDED_HUD_FLOATS].copy_from_slice(&extended_hud_layout(true));
    out[RECT_COUNT * 4..FIELD_HUD_FLOATS].copy_from_slice(&CLAW_THEME);
    out[EXTENDED_HUD_FLOATS..].copy_from_slice(&[0.066, 0.707, 0.078, 0.156]);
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

/// The first 112 floats contain all hit targets and the safe area. The
/// 116-float variant adds the wolf. Subsequent fields are display-only.
pub const CLAW_INPUT_FLOATS: usize = 112;
pub const CLAW_WOLF_FLOATS: usize = 116;
pub const CLAW_READOUT_FLOATS: usize = 140;
pub const CLAW_FLOATS: usize = 144;

pub fn valid_claw_length(len: usize) -> bool {
    matches!(
        len,
        CLAW_INPUT_FLOATS | CLAW_WOLF_FLOATS | CLAW_READOUT_FLOATS | CLAW_FLOATS
    )
}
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
    // Reach is measured in short-edge units. Width caps leave space for
    // the readout on compact screens, including asymmetric display cutouts.
    let jump = (0.235 / aspect).min(0.132);
    let lean = (0.164 / aspect).min(0.079);
    let guard = (0.205 / aspect).min(0.130);
    let fire = (0.250 / aspect).min(0.150);
    let aux = (0.206 / aspect).min(0.107);
    let fx = 0.976 - fire;
    let ax = fx - 0.012 - aux;
    let lx = 0.037 + jump;

    // A held item opens around the left index finger, above the stick.
    // Keep the whole starting pad within the neutral center, even when
    // diagonal cells are present. A stationary hold must never pick an item.
    let cx = 0.037 + guard * 1.5;
    let cy = 0.376;
    let wheel_rx = (0.234 / aspect).min(0.17);
    let wheel_ry = wheel_rx * aspect;
    let item_rx = wheel_rx * 0.33;
    let item_ry = wheel_ry * 0.33;

    // PACK, six slots and a separated exit sit below the backpack. Keep
    // both outside corners available for dragging, even on a 4:3 display.
    let row_w = (1.31 / aspect).clamp(0.50, 0.66);
    let row_x = (1.0 - row_w) * 0.5;
    let gap = 0.006;
    let exit_gap = 0.018;
    let slot = (row_w - 6.0 * gap - exit_gap) / 8.0;
    let strip = [row_x + slot + gap, 0.872, 6.0 * slot + 5.0 * gap, 0.106];
    let rects = [
        [0.348, 0.076, 0.350, 0.132], // health, counter, contacts
        [row_x, strip[1], slot, strip[3]],
        [row_x + row_w - slot, strip[1], slot, strip[3]],
        [lx, 0.076, lean, 0.164],
        [lx + lean + 0.010, 0.076, lean, 0.164],
        [ax, 0.174, aux, 0.130],
        [0.976 - aux, 0.324, aux, 0.120],
        [0.025, 0.040, jump, 0.235],
        [0.025, 0.478, 0.104, 0.104], // optional dev key on this layout
        [0.141, 0.478, 0.115, 0.104],
        [0.850, 0.475, 0.126, 0.140],
        [0.025, 0.295, guard, 0.162],
        [fx, 0.040, fire, 0.250],
        [ax, 0.028, aux, 0.130],
        [0.300, 0.250, 0.400, 0.060], // one line for urgent feedback
        [cx - item_rx, cy - item_ry, 2.0 * item_rx, 2.0 * item_ry],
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
    // Keep the floating stick's travel independent of the screen density.
    // Only its resting position and visible radius are constrained here.
    let stick_w = (0.250 / aspect).min(0.190);
    let stick_h = stick_w * aspect;
    let stick_x = 0.103;
    // On narrow screens the stick can extend into PACK's column. Keep its
    // entire visible circle clear of the row without shrinking it.
    let stick_y = if stick_x + stick_w * 0.5 > row_x {
        0.778_f32.min(strip[1] - stick_h * 0.5 - 0.004)
    } else {
        0.778
    };
    let readouts = [
        [0.351, 0.081, 0.054, 0.122], // wolf
        [0.407, 0.081, 0.104, 0.122], // counter
        [0.516, 0.084, 0.178, 0.055], // contacts
        [0.516, 0.143, 0.178, 0.055], // nearest
        [0.260, 0.760, 0.480, 0.044], // debuffs
        [0.260, 0.810, 0.480, 0.044], // temporary effects
        [
            stick_x - stick_w * 0.5,
            stick_y - stick_h * 0.5,
            stick_w,
            stick_h,
        ],
        [cx - wheel_rx, cy - wheel_ry, 2.0 * wheel_rx, 2.0 * wheel_ry],
    ];
    for (dst, bounds) in out[CLAW_INPUT_FLOATS..].chunks_exact_mut(4).zip(readouts) {
        dst.copy_from_slice(&transform(bounds, 1.0));
    }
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
    let safe = &packet[108..112];
    if !hit(safe, x, y, false) {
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
    let split = safe[0] + safe[2] * 0.38;
    let top = safe[1] + safe[3] * 0.38;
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
    fn modern_blade_style_does_not_change_any_touch_rectangle() {
        let packet = styled_blade_hud();
        let legacy = extended_hud_layout(true);
        assert_eq!(&packet[..RECT_COUNT * 4], &legacy[..RECT_COUNT * 4]);
        assert_eq!(&packet[FIELD_HUD_FLOATS..EXTENDED_HUD_FLOATS], &BLADE_SLOTS);
        assert_eq!(&packet[RECT_COUNT * 4..FIELD_HUD_FLOATS], &CLAW_THEME);
        let stick: [f32; 4] = packet[EXTENDED_HUD_FLOATS..].try_into().unwrap();
        for aspect in [4.0 / 3.0, 16.0 / 9.0, 20.0 / 9.0] {
            let width = stick[3] / aspect;
            let painted = [
                stick[0] + (stick[2] - width) * 0.5,
                stick[1],
                width,
                stick[3],
            ];
            assert!(painted[0] >= 0.0 && painted[0] + width < 0.38 && painted[1] >= 0.38);
            assert!(!overlaps(painted, BLADE_SLOTS));
            for rect in BLADE {
                assert!(!overlaps(painted, rect));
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
    fn disabled_lean_does_not_consume_a_touch() {
        let packet = claw_layout([1536.0, 691.0], [0.0; 4], 1.0, 0.8).unwrap();
        for index in [3, 4] {
            let p = &packet[index * 4..index * 4 + 4];
            let (x, y) = (p[0] + p[2] * 0.5, p[1] + p[3] * 0.5);
            assert_eq!(claw_touch(&packet, x, y, 1 << index, 0), index as i32);
            let normal_route = if x >= 0.38 { LOOK_TOUCH } else { -1 };
            assert_eq!(claw_touch(&packet, x, y, 0, 0), normal_route);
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
    fn adaptive_hud_keeps_the_camera_and_reticle_clear() {
        // The reticle belongs to the physical screen, even on a phone with
        // the camera cutout on only one side. The other lanes follow safe bounds.
        for (size, insets) in [
            ([1536., 691.], [60., 0., 0., 0.]),
            ([1536., 691.], [0., 0., 60., 24.]),
            ([1280., 720.], [0.; 4]),
            ([480., 360.], [0.; 4]),
            ([960., 720.], [54., 24., 40., 50.]),
            ([2520., 1080.], [100., 8., 16., 42.]),
        ] {
            for scale in [0.75, 0.85, 1.0] {
                let p = claw_layout(size, insets, scale, 0.8).unwrap();
                let rect = |offset| -> [f32; 4] { p[offset..offset + 4].try_into().unwrap() };
                let [x, y, w, h] = rect(108);
                let mut boxes: Vec<_> = (0..16).map(|i| rect(i * 4)).collect();
                boxes.extend((84..108).step_by(4).map(rect));
                boxes.extend((128..CLAW_READOUT_FLOATS).step_by(4).map(rect));
                for (rank, &a) in boxes.iter().enumerate() {
                    assert!(a[0] >= x && a[1] >= y && a[0] + a[2] <= x + w && a[1] + a[3] <= y + h);
                    assert!(!overlaps(a, [0.34, 0.34, 0.32, 0.34]), "aim {a:?}");
                    assert!(
                        !overlaps(a, [x + 0.48 * w, y + 0.34 * h, 0.36 * w, 0.40 * h]),
                        "look {a:?}"
                    );
                    for &b in &boxes[rank + 1..] {
                        assert!(!overlaps(a, b), "overlap {a:?} {b:?}");
                    }
                }
                let plate = rect(0);
                for i in (112..128).step_by(4) {
                    let a = rect(i);
                    assert!(a[0] >= plate[0] && a[0] + a[2] <= plate[0] + plate[2]);
                    assert!(a[1] >= plate[1] && a[1] + a[3] <= plate[1] + plate[3]);
                    for j in (i + 4..128).step_by(4) {
                        assert!(!overlaps(a, rect(j)));
                    }
                }
                for id in [3, 4, 7, 12, 13] {
                    let a = rect(id * 4);
                    assert!(a[1] + a[3] <= y + 0.30 * h);
                    assert_eq!(a[0] < 0.5, id < 12);
                }
                // The wheel temporarily replaces the left action cluster.
                let wheel = rect(CLAW_READOUT_FLOATS);
                let item = rect(60);
                assert!((wheel[0] + wheel[2] * 0.5 - item[0] - item[2] * 0.5).abs() < 0.00001);
                assert!((wheel[1] + wheel[3] * 0.5 - item[1] - item[3] * 0.5).abs() < 0.00001);
                assert!((wheel[2] * size[0] - wheel[3] * size[1]).abs() < 0.001);
                assert!(wheel[0] >= x && wheel[1] >= y && wheel[0] + wheel[2] < 0.45);
                assert!(!overlaps(wheel, rect(136)) && !overlaps(wheel, rect(48)));
                let stick = rect(136);
                assert!((stick[2] * size[0] - stick[3] * size[1]).abs() < 0.001);
                let stick_x = stick[0] + stick[2] * 0.5;
                let stick_y = stick[1] + stick[3] * 0.5;
                assert!((stick_x - (x + 0.103 * w)).abs() < 0.00001);
                assert!(stick_y > y + 0.736 * h);
                if w * size[0] >= 2.0 * h * size[1] {
                    assert!((stick_y - (y + 0.778 * h)).abs() < 0.00001);
                }
                assert_eq!(claw_touch(&p, stick_x, stick_y, u32::MAX, 0), MOVE_TOUCH);
                assert_eq!(claw_touch(&p, 0.5, 0.5, u32::MAX, 0), LOOK_TOUCH);
                if x > 0.0 {
                    assert_eq!(claw_touch(&p, x * 0.5, 0.72, u32::MAX, 0), -1);
                }
            }
        }
    }

    #[test]
    fn stationary_hold_cannot_pick_a_neighbor_in_the_wheel() {
        for size in [[480., 360.], [1536., 691.], [2520., 1080.]] {
            let p = claw_layout(size, [0.; 4], 1., 1.).unwrap();
            for count in 1..=8 {
                let mask = ((1u16 << count) - 1) as u8;
                for degree in 0..360 {
                    let (sin, cos) = (degree as f32).to_radians().sin_cos();
                    let x = p[62] * 0.5 * cos / (p[142] / 0.66);
                    let y = p[63] * 0.5 * sin / (p[143] / 0.66);
                    assert_eq!(crate::tactical_slot::wheel_choice(mask, x, y), None);
                }
            }
        }
    }

    #[test]
    fn index_and_thumb_touches_are_order_independent() {
        let p = claw_layout([1536., 691.], [60., 0., 0., 0.], 1., 0.8).unwrap();
        for left in [3, 4, 7, 11, 15] {
            let ids = [MOVE_TOUCH, LOOK_TOUCH, 12, left];
            for a in ids {
                for b in ids.into_iter().filter(|&i| i != a) {
                    for c in ids.into_iter().filter(|&i| i != a && i != b) {
                        let d = ids.into_iter().find(|i| ![a, b, c].contains(i)).unwrap();
                        let mut held = 0;
                        for id in [a, b, c, d] {
                            let (x, y) = match id {
                                MOVE_TOUCH => (0.15, 0.75),
                                LOOK_TOUCH => (0.77, 0.62),
                                _ => {
                                    let off = id as usize * 4;
                                    (p[off] + p[off + 2] * 0.5, p[off + 1] + p[off + 3] * 0.5)
                                }
                            };
                            assert_eq!(claw_touch(&p, x, y, u32::MAX, held), id);
                            held |= 1 << id;
                            assert_eq!(claw_touch(&p, x, y, u32::MAX, held), -1);
                        }
                    }
                }
            }
        }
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
