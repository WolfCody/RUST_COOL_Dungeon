//! RGBA8888 nine-patches for the campaign UI. Coordinates match Chrome.java.
//! Only the outer, non-stretching margins carry detail.
const WIDTH: usize = 64;
const HEIGHT: usize = 74;
const MINT: u32 = 0x70efda;
const PANEL: u32 = 0x102124;

pub const SKIN_BYTES: usize = WIDTH * HEIGHT * 4;
pub const NIGHT_BYTES: usize = 192 * 128 * 4;

pub fn atlas(pixels: &mut [u8]) -> bool {
    if pixels.len() != SKIN_BYTES {
        return false;
    }
    pixels.fill(0);
    {
        let mut tile =
            |x: usize, y: usize, w: usize, h: usize, paint: &dyn Fn(usize, usize) -> u32| {
                for j in 0..h {
                    for i in 0..w {
                        let at = ((y + j) * WIDTH + x + i) * 4;
                        pixels[at..at + 4]
                            .copy_from_slice(&((paint(i, j) << 8) | 255).to_be_bytes());
                    }
                }
            };
        // Twin corner brackets, a recessed keyline and a quiet reading surface.
        for (x, size, accent) in [(0, 20, MINT), (20, 22, 0x95cffa), (42, 20, MINT)] {
            tile(x, 0, size, size, &|i, j| {
                let dx = i.min(size - 1 - i);
                let dy = j.min(size - 1 - j);
                match dx.min(dy) {
                    0 if dx.max(dy) < 5 => accent,
                    0 => 0x39716f,
                    1 => 0x081417,
                    2 if j == 2 => 0x24474a,
                    _ => PANEL,
                }
            });
        }
        // Primary, secondary and destructive actions retain the two-pixel inset.
        for (x, edge, face, base) in [
            (0, MINT, 0x185050, 0x286e68),
            (6, 0x538985, 0x193438, 0x31565b),
            (12, 0xff8278, 0x57272e, 0x914750),
        ] {
            tile(x, 22, 6, 6, &|i, j| match (i, j) {
                (_, 0) | (0, _) => edge,
                (_, 5) | (5, _) => base,
                _ => face,
            });
        }
        for (x, active) in [(18, true), (26, false)] {
            tile(x, 22, 8, 13, &|i, j| match (i, j) {
                (_, 11..=12) if active => MINT,
                (0 | 7, _) | (_, 12) => 0x345459,
                _ if active => 0x1a4849,
                _ => 0x0b191d,
            });
        }
        // Translucent controls and toast backgrounds share a four-pixel inset.
        for (x, face) in [(34, 0x173034), (43, 0x102124), (52, 0x0b191d)] {
            tile(x, 22, 9, 9, &|i, j| {
                if i == 0 || i == 8 || j == 0 || j == 8 {
                    0x416e70
                } else {
                    face
                }
            });
        }
        // Tag is multiplied by the action colour. Keep the highlight neutral.
        tile(0, 28, 16, 14, &|i, j| match (i, j) {
            (0, _) | (_, 0) => 0xffffff,
            (15, _) | (_, 13) => 0x363636,
            _ => 0x979797,
        });
        // TextField uses black glyphs and a dark caret. The last column
        // stays transparent for image-only buttons and the radial menu.
        tile(34, 31, 9, 9, &|i, j| match (i, j) {
            (0 | 8, _) | (_, 0 | 8) => 0x427873,
            (_, 7) => MINT,
            _ => 0xd5f6ed,
        });
        for x in [0, 32] {
            tile(x, 42, 32, 32, &|i, j| {
                let dx = i.min(31 - i);
                let dy = j.min(31 - j);
                match (dx, dy) {
                    (0, _) | (_, 0) => 0x345459,
                    (1, 1..=3) | (1..=3, 1) => MINT,
                    (_, 5) if x == 32 => 0x285354,
                    (4, 4) if x == 0 => MINT,
                    _ => PANEL,
                }
            });
        }
    }
    for (x, alpha) in [(43, 212), (52, 238)] {
        for y in 22..31 {
            for i in x..x + 9 {
                pixels[(y * WIDTH + i) * 4 + 3] = alpha;
            }
        }
    }
    true
}

/// A single pixel-art night pass for secondary menus. No simulation RNG,
/// per-frame work or screen-sized intermediate texture.
pub fn night(pixels: &mut [u8]) -> bool {
    if pixels.len() != NIGHT_BYTES {
        return false;
    }
    for y in 0i32..128 {
        for x in 0i32..192 {
            let seed = (x * 7919 + y * 104729) as u32;
            let noise = seed.wrapping_mul(0x9e3779b9).rotate_left(11) ^ seed;
            let d2 = (x - 143).pow(2) + (y - 35).pow(2);
            let halo = (3600 - d2).max(0) / 160;
            let fog = (84 - (y - 84).abs()) / 3 + halo;
            let mut rgb = [6 + fog / 4, 15 + fog, 20 + fog];
            if d2 <= 14 * 14 {
                rgb = if (x - 138).pow(2) + (y - 31).pow(2) < 13 * 13 {
                    [18, 48, 51]
                } else {
                    [97, 167, 155]
                };
            } else if noise % 211 == 1 && y < 65 {
                rgb = [72, 111, 110];
            }
            // Broken ridgelines with a saddle behind the reading area.
            let peak = |period: i32, offset: i32| ((x + offset) % period - period / 2).abs();
            let ridge = 56 + peak(73, 16) / 2 + peak(23, 3) / 2 + peak(9, 1) / 2;
            if y >= ridge {
                rgb = [13, 35 + (y - ridge) / 3, 40 + (y - ridge) / 3];
            }
            if y >= 71 + peak(77, 44) / 2 + peak(19, 5) / 2 {
                rgb = [9, 26, 31];
            }
            let tree = (x / 9 * 31) % 19;
            let h = y - 83 - tree;
            if y >= 105 + peak(81, 18) / 3
                || (h >= 0 && (x % 9 - 4).abs() <= (h / 5 + h % 6 / 3).min(4))
            {
                rgb = [6, 17, 21];
            }
            // Keep the center quiet under text. Quantize the mist to two-tone steps.
            let at = ((y * 192 + x) * 4) as usize;
            for (i, c) in rgb.into_iter().enumerate() {
                pixels[at + i] = (c - (c + x + y) % 2) as u8;
            }
            pixels[at + 3] = 255;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backdrop_has_an_opaque_horizon() {
        let mut p = vec![0; NIGHT_BYTES];
        assert!(!atlas(&mut p));
        assert!(night(&mut p));
        assert_eq!(p.len(), 192 * 128 * 4);
        assert!(p.chunks_exact(4).all(|px| px[3] == 255));
        assert!(p[(35 * 192 + 155) * 4 + 1] > p[(125 * 192 + 155) * 4 + 1]);
    }

    #[test]
    fn skin_preserves_reading_surfaces_and_action_cues() {
        let mut data = vec![255; SKIN_BYTES];
        assert!(!night(&mut data));
        assert!(atlas(&mut data));
        assert_eq!(data.len(), 64 * 74 * 4);
        let rgba = |x: usize, y: usize| {
            let start = (y * WIDTH + x) * 4;
            u32::from_be_bytes(data[start..start + 4].try_into().unwrap())
        };
        for x in [0, 20, 42] {
            assert_eq!(rgba(x + 10, 10), 0x102124ff);
        }
        assert_eq!(rgba(1, 22), 0x70efdaff);
        assert_eq!(rgba(13, 22), 0xff8278ff);
        assert_ne!(rgba(21, 34), rgba(29, 34));
        assert_eq!(rgba(47, 26) & 255, 212);
        assert_eq!(rgba(63, 40), 0);
        assert_eq!(rgba(38, 35), 0xd5f6edff);
        assert_eq!(rgba(48, 58), 0x102124ff);
        assert_eq!(rgba(0, 28), 0xffffffff);
    }
}
