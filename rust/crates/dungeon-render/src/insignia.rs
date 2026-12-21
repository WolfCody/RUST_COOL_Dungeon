//! Field insignia. The campaign persists badge names and addresses art by its
//! original 16px frame number. Keep holes transparent for older save layouts.
pub const BYTES: usize = 256 * 128 * 4;

type Mark = [u8; 7];
const SIGHT: Mark = [8, 62, 65, 107, 65, 62, 8];
const SKULL: Mark = [62, 127, 127, 73, 119, 62, 42];
const COIN: Mark = [28, 34, 73, 85, 73, 34, 28];
const BLADE: Mark = [3, 7, 14, 92, 56, 48, 72];
const STEP: Mark = [8, 28, 54, 99, 8, 28, 54];
const FIST: Mark = [20, 54, 119, 119, 79, 62, 28];
const FOOD: Mark = [20, 40, 0, 127, 62, 28, 62];
const FLASK: Mark = [28, 20, 20, 34, 95, 127, 62];
const CROWN: Mark = [8, 73, 107, 127, 62, 0, 62];
const BOOK: Mark = [99, 93, 73, 73, 73, 93, 99];
const LENS: Mark = [28, 34, 42, 34, 30, 6, 3];
const RADIO: Mark = [2, 2, 62, 34, 62, 42, 62];
const STAR: Mark = [8, 28, 127, 62, 28, 54, 34];
const MOON: Mark = [14, 28, 56, 56, 57, 62, 28];
const FLAG: Mark = [120, 79, 127, 71, 64, 64, 64];
const HOME: Mark = [8, 28, 54, 99, 62, 54, 54];
const WOLF: Mark = [65, 99, 127, 93, 54, 28, 8];
const SHIELD: Mark = [8, 62, 107, 73, 62, 28, 8];

// Mark and number of lit notches. Five divisions use the Wolf UI palette.
fn insignia(id: usize) -> Option<(Mark, usize)> {
    Some(match id {
        1..=5 => (WOLF, id),
        6 | 7 | 34 | 35 | 69 => (SKULL, rank(id, &[6, 7, 34, 35, 69])),
        8 | 9 | 36 | 37 | 70 => (COIN, rank(id, &[8, 9, 36, 37, 70])),
        10 | 38 | 39 | 71 | 97 => (BLADE, rank(id, &[10, 38, 39, 71, 97])),
        11 | 40 | 41 | 72 | 98 => (STEP, rank(id, &[11, 40, 41, 72, 98])),
        12 | 42 | 43 | 73 | 74 => (FIST, rank(id, &[12, 42, 43, 73, 74])),
        13 | 44 | 45 | 75 | 76 => (FOOD, rank(id, &[13, 44, 45, 75, 76])),
        14 | 46 | 47 | 77 | 78 => (FLASK, rank(id, &[14, 46, 47, 77, 78])),
        15 | 48 | 49 | 79 => (CROWN, rank(id, &[15, 48, 49, 79])),
        16 | 50 => (BOOK, if id == 16 { 1 } else { 2 }),
        17 => ([4, 12, 28, 93, 127, 119, 54], 1),
        18 => (FLASK, 2),
        19 => ([28, 34, 73, 127, 42, 20, 8], 1),
        20 => (FOOD, 2),
        21 => ([8, 8, 8, 42, 28, 8, 127], 1),
        22 | 55 | 85 | 108 | 123 => (LENS, rank(id, &[22, 55, 85, 108, 123])),
        23 | 56 | 86 | 109 | 124 => (RADIO, rank(id, &[23, 56, 86, 109, 124])),
        24 | 57 | 87 | 110 | 125 => (STAR, rank(id, &[24, 57, 87, 110, 125])),
        25 => (SIGHT, 3),
        32 | 120 => ([1, 7, 78, 124, 56, 16, 32], if id == 32 { 1 } else { 2 }),
        33 | 101 => ([62, 34, 28, 8, 28, 34, 62], 1),
        51..=53 => ([7, 14, 28, 62, 14, 28, 48], id - 50),
        54 | 103 | 105 => (WOLF, rank(id, &[54, 103, 105])),
        64 => ([8, 20, 42, 42, 65, 73, 127], 1),
        65 => ([0, 29, 63, 115, 63, 29, 0], 1),
        66 => (BLADE, 5),
        67 => ([28, 20, 62, 127, 65, 93, 127], 1),
        68 => ([65, 99, 54, 28, 42, 119, 34], 1),
        80 => (SIGHT, 4),
        81 => ([8, 42, 28, 119, 28, 42, 8], 1),
        82 => (FLAG, 1),
        83 | 84 | 106 | 107 | 122 => (MOON, rank(id, &[83, 84, 106, 107, 122])),
        96 => ([8, 28, 28, 127, 28, 28, 8], 1),
        99 => (HOME, 1),
        100 => ([127, 97, 67, 73, 97, 67, 127], 1),
        102 => (CROWN, 5),
        104 => (SKULL, 5),
        111 | 126 | 127 => (SHIELD, rank(id, &[111, 126, 127])),
        121 => ([60, 10, 9, 17, 33, 64, 0], 1),
        _ => return None,
    })
}
fn rank(id: usize, series: &[usize]) -> usize {
    series.partition_point(|&frame| frame <= id)
}

pub fn paint(pixels: &mut [u8]) -> bool {
    if pixels.len() != BYTES {
        return false;
    }
    pixels.fill(0);
    for id in 0..128 {
        let Some((mark, level)) = insignia(id) else {
            continue;
        };
        let accent: u32 = match id {
            0..=31 => 0x70efda,
            32..=63 => 0x95cffa,
            64..=95 => 0xffc878,
            96..=119 => 0xd1adff,
            _ => 0xff7886,
        };
        for y in 0..16 {
            for x in 0..16 {
                let dx = x.min(15 - x);
                let dy = y.min(15 - y);
                let color = match (dx.min(dy), dx.max(dy)) {
                    (0, 0) => continue,
                    (0, 1..=3) => accent,
                    (0, _) => 0x31565b,
                    (1, _) => 0x081417,
                    _ if y == 12 && (3..13).contains(&x) && x % 2 == 1 => {
                        if x < 3 + level * 2 {
                            accent
                        } else {
                            0x345459
                        }
                    }
                    _ if (3..10).contains(&y)
                        && (4..11).contains(&x)
                        && mark[y - 3] & (64 >> (x - 4)) != 0 =>
                    {
                        if y < 6 {
                            0xe4fffa
                        } else {
                            accent
                        }
                    }
                    _ if y < 7 => 0x193438,
                    _ => 0x102124,
                };
                let offset = ((id / 16 * 16 + y) * 256 + id % 16 * 16 + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&((color << 8) | 255).to_be_bytes());
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_visible_frame_is_distinct() {
        let mut buf = vec![0; BYTES];
        assert!(!paint(&mut buf[1..]));
        assert!(paint(&mut buf));
        let mut frames = std::collections::HashSet::new();
        for id in (1..=25)
            .chain(32..=57)
            .chain(64..=87)
            .chain(96..=111)
            .chain(120..=127)
        {
            let mut frame = Vec::new();
            for y in 0..16 {
                let at = ((id / 16 * 16 + y) * 256 + id % 16 * 16) * 4;
                frame.extend_from_slice(&buf[at..at + 64]);
            }
            assert!(
                frame[7 * 64 + 7 * 4 + 3] == 255 && frames.insert(frame),
                "frame {id}"
            );
        }
    }
}
