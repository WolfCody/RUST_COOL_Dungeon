// SPDX-License-Identifier: GPL-3.0-or-later
//! One RGB888 surface for both Red Moon weapons and the player's Berserk.
//! The imports share 8x3 swatches. Only their lower steel islands differ.
const WIDTH: usize = 640;
const HEIGHT: usize = 512;
pub const BYTES: usize = WIDTH * HEIGHT * 3;
const SWATCHES: [u32; 24] = [
    0x3a3a42, 0x212126, 0x0e0e10, 0x3d3d43, 0x28282d, 0x151518, 0x4a4b50, 0x313232, 0x212123,
    0xd41c14, 0xa30000, 0x5c0000, 0x3f3739, 0x292325, 0x161214, 0xa81a2b, 0x751322, 0x450a13,
    0x8c8c94, 0x64646c, 0x3f3f45, 0, 0, 0,
];

pub(crate) fn berserk_u(u: f32) -> f32 {
    (u * 512.).clamp(0.5, 511.5) / WIDTH as f32
}

pub(crate) fn katana_u(u: f32, v: f32) -> f32 {
    if v <= 0.375 {
        berserk_u(u)
    } else {
        (512. + (u * 512.).max(0.5)) / WIDTH as f32
    }
}

fn grain(x: usize, y: usize) -> i32 {
    let s = (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
    ((s ^ (s >> 16)).wrapping_mul(0x7feb352d) >> 28) as i32 - 8
}

fn steel(x: usize, y: usize) -> [u8; 3] {
    let noise = grain(x, y);
    if x >= 512 {
        let u = (x - 512) % 48;
        // Red fuller, blue-black spine and a wavy polished cutting edge.
        if (13..=14).contains(&u) {
            return [164, 16, 27];
        }
        let wave = (y % 28).abs_diff(14) / 4;
        let level = match u {
            0..=4 => 27,
            5..=26 => 50,
            _ if u < 34 + wave => 82,
            _ if u == 34 + wave => 192,
            _ => 132,
        } + noise;
        return [level as u8, (level + 4) as u8, (level + 16) as u8];
    }
    // Dark forged flats with longitudinal brush marks and sparse cross scratches.
    let band = 64 - (x % 128).abs_diff(64);
    let scratch = if (x * 5 + y * 2) % 173 == 0 || (x * 3 + y * 7) % 337 == 0 {
        31
    } else {
        0
    };
    let l = 29 + band as i32 / 2 + grain(x, y / 44) + noise / 2 + scratch;
    [l as u8, (l - 1) as u8, (l + 6) as u8]
}

pub fn paint(dst: &mut [u8]) -> bool {
    if dst.len() != BYTES {
        return false;
    }
    for (i, px) in dst.chunks_exact_mut(3).enumerate() {
        let (x, y) = (i % WIDTH, i / WIDTH);
        if x < 512 && y < 192 {
            px.copy_from_slice(&SWATCHES[(y / 64) * 8 + x / 64].to_be_bytes()[1..]);
        } else {
            px.copy_from_slice(&steel(x, y));
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_materials_and_island_boundaries() {
        let mut p = vec![0; BYTES];
        assert!(!paint(&mut p[1..]));
        assert!(paint(&mut p));
        assert_eq!(&p[..3], &[58, 58, 66]);
        assert_eq!(katana_u(0.25, 0.25), berserk_u(0.25));
        assert!(katana_u(0., 0.5) > berserk_u(1.));
        let mut q = vec![255; BYTES];
        assert!(paint(&mut q));
        assert_eq!(p, q);
        let vertices = crate::moon_avatar::weapon_vertices(0).unwrap();
        for tri in vertices.chunks_exact(36) {
            let steel = tri[6] > 0.8;
            for v in tri.chunks_exact(12) {
                assert!((0.0..1.0).contains(&v[6]));
                assert_eq!(v[6] > 0.8, steel);
                assert_eq!(steel, v[7] > 0.375);
            }
        }
    }
}
