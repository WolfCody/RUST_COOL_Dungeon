//! Segmented wolf paper doll. Geometry and damage presentation are pure Rust.
//! Segments reflect overall HP, not fictional per-limb damage.

pub const MESH_CAPACITY: usize = 4096;
pub const TRIANGLE_STRIDE: usize = 7;

// Normalized top-left silhouette: tail, ears, muzzle/head, chest, pelvis,
// left/right upper and lower arms, thighs, digitigrade shins and paws.
const PARTS: &[&[[f32; 2]]] = &[
    &[
        [0.65, 0.52],
        [0.77, 0.55],
        [0.86, 0.47],
        [0.95, 0.34],
        [0.98, 0.46],
        [0.93, 0.59],
        [0.83, 0.66],
        [0.73, 0.65],
        [0.65, 0.60],
    ],
    &[[0.25, 0.035], [0.39, 0.15], [0.245, 0.155]],
    &[[0.57, 0.025], [0.63, 0.17], [0.455, 0.145]],
    &[
        [0.255, 0.165],
        [0.405, 0.135],
        [0.54, 0.165],
        [0.62, 0.215],
        [0.72, 0.25],
        [0.67, 0.29],
        [0.51, 0.305],
        [0.33, 0.285],
        [0.245, 0.225],
    ],
    &[
        [0.325, 0.325],
        [0.55, 0.325],
        [0.625, 0.385],
        [0.585, 0.515],
        [0.335, 0.515],
        [0.265, 0.39],
    ],
    &[
        [0.335, 0.535],
        [0.58, 0.535],
        [0.62, 0.625],
        [0.55, 0.67],
        [0.36, 0.67],
        [0.29, 0.625],
    ],
    &[
        [0.265, 0.345],
        [0.30, 0.405],
        [0.235, 0.50],
        [0.115, 0.48],
        [0.16, 0.385],
    ],
    &[
        [0.105, 0.50],
        [0.225, 0.52],
        [0.18, 0.615],
        [0.10, 0.64],
        [0.065, 0.59],
    ],
    &[
        [0.635, 0.345],
        [0.735, 0.39],
        [0.78, 0.48],
        [0.66, 0.50],
        [0.59, 0.405],
    ],
    &[
        [0.67, 0.52],
        [0.79, 0.50],
        [0.83, 0.59],
        [0.795, 0.64],
        [0.715, 0.615],
    ],
    &[
        [0.31, 0.65],
        [0.435, 0.69],
        [0.405, 0.77],
        [0.29, 0.79],
        [0.27, 0.73],
    ],
    &[
        [0.48, 0.69],
        [0.605, 0.65],
        [0.645, 0.73],
        [0.63, 0.79],
        [0.515, 0.77],
    ],
    &[
        [0.295, 0.805],
        [0.41, 0.79],
        [0.39, 0.865],
        [0.335, 0.91],
        [0.265, 0.89],
    ],
    &[
        [0.515, 0.79],
        [0.63, 0.805],
        [0.66, 0.89],
        [0.59, 0.91],
        [0.535, 0.865],
    ],
    &[
        [0.265, 0.905],
        [0.335, 0.93],
        [0.315, 0.97],
        [0.16, 0.975],
        [0.17, 0.94],
    ],
    &[
        [0.59, 0.93],
        [0.66, 0.905],
        [0.755, 0.94],
        [0.765, 0.975],
        [0.61, 0.97],
    ],
];

fn tri(out: &mut Vec<f32>, outline: bool, a: [f32; 2], b: [f32; 2], c: [f32; 2]) {
    out.push(if outline { 1.0 } else { 0.0 });
    out.extend(a);
    out.extend(b);
    out.extend(c);
}

/// Immutable triangles. A center fan fills each star-shaped segment, then
/// explicit edge quads form a bright contour with no platform-specific stroke.
pub fn mesh() -> Vec<f32> {
    operator_mesh(7)
}

/// Same normalized skeleton and damage palette as the original wolf HUD.
/// The headgear and tails use broad planes that survive at phone scale.
pub fn operator_mesh(id: i32) -> Vec<f32> {
    let mut out = Vec::with_capacity(MESH_CAPACITY);
    for (index, &original) in PARTS.iter().enumerate() {
        let part: &[[f32; 2]] = match (id, index) {
            // Bear: round ears and broad shoulder plates.
            (1, 0) => continue,
            (1, 1) => &[
                [0.20, 0.09],
                [0.26, 0.05],
                [0.35, 0.08],
                [0.36, 0.15],
                [0.23, 0.17],
            ],
            (1, 2) => &[
                [0.49, 0.10],
                [0.57, 0.05],
                [0.65, 0.08],
                [0.65, 0.17],
                [0.52, 0.16],
            ],
            (1, 6) => &[[0.06, 0.36], [0.24, 0.31], [0.29, 0.46], [0.05, 0.49]],
            (1, 8) => &[[0.62, 0.32], [0.81, 0.33], [0.88, 0.47], [0.66, 0.49]],
            // Fox: long ears, headset and a brush.
            (2, 1) => &[[0.14, 0.02], [0.41, 0.14], [0.24, 0.17]],
            (2, 2) => &[[0.64, 0.02], [0.62, 0.19], [0.46, 0.14]],
            // Lynx: night vision and a bobtail.
            (3, 0) => &[[0.65, 0.57], [0.77, 0.55], [0.81, 0.64], [0.69, 0.66]],
            (3, 3) => &[
                [0.23, 0.16],
                [0.63, 0.16],
                [0.63, 0.22],
                [0.72, 0.26],
                [0.50, 0.30],
                [0.26, 0.27],
            ],
            // Owl: fan of feathers, round face and hooked beak.
            (4, 0) => &[[0.65, 0.43], [0.83, 0.32], [0.97, 0.71], [0.74, 0.62]],
            (4, 1 | 2) => continue,
            (4, 3) => &[
                [0.21, 0.12],
                [0.32, 0.05],
                [0.53, 0.05],
                [0.66, 0.12],
                [0.64, 0.20],
                [0.71, 0.23],
                [0.53, 0.30],
                [0.31, 0.28],
                [0.20, 0.20],
            ],
            // Panther: thin tail and short ears.
            (5, 0) => &[
                [0.66, 0.59],
                [0.83, 0.63],
                [0.93, 0.55],
                [0.96, 0.61],
                [0.84, 0.69],
                [0.66, 0.64],
            ],
            (5, 1) => &[[0.22, 0.08], [0.38, 0.14], [0.24, 0.17]],
            (5, 2) => &[[0.59, 0.08], [0.62, 0.17], [0.48, 0.14]],
            (5, 3) => &[
                [0.24, 0.17],
                [0.43, 0.14],
                [0.61, 0.18],
                [0.64, 0.26],
                [0.43, 0.31],
                [0.26, 0.26],
            ],
            // Medic's hood.
            (6, 3) => &[
                [0.19, 0.19],
                [0.28, 0.12],
                [0.50, 0.13],
                [0.72, 0.24],
                [0.56, 0.31],
                [0.22, 0.30],
            ],
            _ => original,
        };
        segment(&mut out, part);
    }
    match id {
        2 => segment(
            &mut out,
            &[[0.14, 0.16], [0.25, 0.16], [0.25, 0.26], [0.14, 0.26]],
        ),
        3 => {
            for x in [0.26, 0.41, 0.56] {
                segment(
                    &mut out,
                    &[[x - 0.055, 0.115], [x, 0.08], [x + 0.055, 0.115], [x, 0.15]],
                );
            }
        }
        6 => segment(
            &mut out,
            &[
                [0.40, 0.35],
                [0.49, 0.35],
                [0.49, 0.39],
                [0.55, 0.39],
                [0.55, 0.45],
                [0.49, 0.45],
                [0.49, 0.49],
                [0.40, 0.49],
                [0.40, 0.45],
                [0.34, 0.45],
                [0.34, 0.39],
                [0.40, 0.39],
            ],
        ),
        _ => {}
    }
    out
}

fn segment(out: &mut Vec<f32>, part: &[[f32; 2]]) {
    let center = part
        .iter()
        .fold([0.0, 0.0], |acc, p| [acc[0] + p[0], acc[1] + p[1]]);
    let center = [center[0] / part.len() as f32, center[1] / part.len() as f32];
    for i in 0..part.len() {
        let a = part[i];
        let b = part[(i + 1) % part.len()];
        tri(out, false, center, a, b);
    }
    for i in 0..part.len() {
        let a = part[i];
        let b = part[(i + 1) % part.len()];
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = d[0].hypot(d[1]).max(0.0001);
        let n = [-d[1] / len * 0.009, d[0] / len * 0.006];
        let p = [a[0] + n[0], a[1] + n[1]];
        let q = [b[0] + n[0], b[1] + n[1]];
        let s = [a[0] - n[0], a[1] - n[1]];
        let t = [b[0] - n[0], b[1] - n[1]];
        tri(out, true, p, q, t);
        tri(out, true, p, t, s);
    }
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

/// Low 24 bits RGB; next two signed bytes encode shake in thousandths of
/// figure height. The platform supplies the existing damage clock in seconds.
pub fn style(hp_ratio: f32, flash_seconds: f32) -> u64 {
    let hp = if hp_ratio.is_finite() {
        hp_ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let flash = if flash_seconds.is_finite() {
        (flash_seconds / 0.42).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let black = [0.035, 0.04, 0.045];
    let yellow = [0.95, 0.77, 0.16];
    let orange = [1.0, 0.36, 0.05];
    let red = [0.98, 0.045, 0.09];
    let color = if hp >= 0.70 {
        lerp(yellow, black, (hp - 0.70) / 0.30)
    } else if hp >= 0.35 {
        lerp(orange, yellow, (hp - 0.35) / 0.35)
    } else {
        lerp(red, orange, hp / 0.35)
    };
    let color = lerp(color, [1.0, 0.015, 0.04], flash.sqrt());
    let rgb = color.map(|v| (v * 255.0).round() as u64);
    let dx = ((flash * 49.0).sin() * flash * 22.0).round() as i8 as u8;
    let dy = ((flash * 37.0).cos() * flash * 12.0).round() as i8 as u8;
    rgb[0] | (rgb[1] << 8) | (rgb[2] << 16) | (u64::from(dx) << 24) | (u64::from(dy) << 32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wolf_mesh_is_bounded_and_segmented() {
        let m = mesh();
        assert!(m.len() < MESH_CAPACITY);
        assert_eq!(m.len() % TRIANGLE_STRIDE, 0);
        let mut outlines = 0;
        let mut fills = 0;
        for t in m.chunks_exact(TRIANGLE_STRIDE) {
            if t[0] == 0.0 {
                fills += 1;
            } else {
                outlines += 1;
            }
            assert!(t[1..].iter().all(|v| (0.0..=1.0).contains(v)));
        }
        assert_eq!(outlines, fills * 2);
        assert!(fills > 65);
    }

    #[test]
    fn health_colors_and_flash_are_deterministic() {
        let full = style(1.0, 0.0);
        assert!(full & 255 < 20);
        assert_eq!(full >> 24, 0);
        let hurt = style(0.7, 0.0);
        assert!(hurt & 255 > 200);
        assert!((hurt >> 8) & 255 > 160);
        let critical = style(0.02, 0.0);
        assert!((critical >> 8) & 255 < 35);
        let flash = style(1.0, 0.42);
        assert_eq!(flash & 255, 255);
        assert!(flash >> 24 != 0);
        assert_eq!(style(1.0, 0.0), full);
    }
}
