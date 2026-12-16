//! Immutable, platform-independent field HUD geometry and colors.
//! Normalized top-left coordinates are shared by input and presentation.
//! Android reads this packet once per layout, never on the render path.

pub const RECT_COUNT: usize = 16;
pub const FIELD_HUD_FLOATS: usize = RECT_COUNT * 4 + 16;

// ABI order: status, pack, exit, lean L/R, swap, light, jump, grenade,
// reset, interact, parry, primary, secondary, feedback, tactical.
const STANDARD: [[f32; 4]; RECT_COUNT] = [
    [0.024, 0.025, 0.270, 0.145],
    [0.780, 0.024, 0.095, 0.100],
    [0.885, 0.024, 0.091, 0.100],
    [0.026, 0.585, 0.104, 0.105],
    [0.141, 0.585, 0.104, 0.105],
    [0.740, 0.530, 0.123, 0.103],
    [0.875, 0.530, 0.101, 0.103],
    [0.875, 0.416, 0.101, 0.103],
    [0.875, 0.303, 0.101, 0.103],
    [0.740, 0.303, 0.123, 0.103],
    [0.740, 0.640, 0.123, 0.103],
    [0.740, 0.416, 0.123, 0.103],
    [0.875, 0.640, 0.101, 0.214],
    [0.740, 0.750, 0.123, 0.104],
    [0.250, 0.175, 0.500, 0.085],
    [0.612, 0.735, 0.116, 0.122],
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

pub fn field_hud_layout(blade: bool) -> [f32; FIELD_HUD_FLOATS] {
    let rects = if blade { &BLADE } else { &STANDARD };
    let mut out = [0.0; FIELD_HUD_FLOATS];
    for (dst, rect) in out[..RECT_COUNT * 4].chunks_exact_mut(4).zip(rects) {
        dst.copy_from_slice(rect);
    }
    out[RECT_COUNT * 4..].copy_from_slice(&THEME);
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
        let quick_slots = [0.252, 0.875, 0.496, 0.100];
        let interactive = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15];
        for rects in [STANDARD, BLADE] {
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
    fn packet_order_and_theme_are_stable() {
        for (blade, rects) in [(false, STANDARD), (true, BLADE)] {
            let packet = field_hud_layout(blade);
            for (i, rect) in rects.iter().enumerate() {
                assert_eq!(&packet[i * 4..i * 4 + 4], rect);
            }
            assert_eq!(&packet[RECT_COUNT * 4..], &THEME);
            assert!(THEME.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }
}
