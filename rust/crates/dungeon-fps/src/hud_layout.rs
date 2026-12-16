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
