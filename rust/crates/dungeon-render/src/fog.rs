// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from FogOfWar.java (Oleg Dolya 2012-2015, Evan Debenham 2014-2026).
//! Campaign fog rasterization. All input and texture storage belongs to the caller.
pub struct Fog<'a> {
    pub width: usize,
    pub tiles: &'a [i32],
    pub visible: &'a [u8],
    pub visited: &'a [u8],
    pub mapped: &'a [u8],
    pub discoverable: &'a [u8],
}

impl Fog<'_> {
    fn wall(&self, i: usize) -> bool {
        matches!(self.tiles[i], -1 | 4 | 12 | 16 | 21 | 22 | 27)
    }

    fn shade(&self, i: usize) -> usize {
        if self.visible[i] != 0 {
            0
        } else if self.visited[i] != 0 {
            1
        } else if self.mapped[i] != 0 {
            2
        } else {
            3
        }
    }

    fn side(&self, side: usize, shade: usize) -> usize {
        let darkest = shade.max(self.shade(side));
        if !self.wall(side) {
            darkest
        } else if self.wall(side + self.width) {
            3
        } else {
            darkest.max(self.shade(side + self.width))
        }
    }

    /// Dirty regions are half-open. Validate the entire batch before touching any pixels.
    pub fn paint(
        &self,
        rects: &[i32],
        bright: bool,
        stride: usize,
        pixels: &mut [u8],
    ) -> Option<()> {
        let w = self.width;
        let n = self.tiles.len();
        if w == 0
            || n == 0
            || n % w != 0
            || rects.len() % 4 != 0
            || [self.visible, self.visited, self.mapped, self.discoverable]
                .iter()
                .any(|v| v.len() != n)
            || stride < w.checked_mul(2)?
            || pixels.len() < stride.checked_mul(n / w)?.checked_mul(8)?
        {
            return None;
        }
        let h = n / w;
        if rects.chunks_exact(4).any(|r| {
            r[0] < 0
                || r[1] < 0
                || r[2] < r[0]
                || r[3] < r[1]
                || r[2] as usize > w
                || r[3] as usize > h
        }) {
            return None;
        }
        let full = rects.len() == 4
            && rects[2] as usize == w
            && rects[3] as usize == h
            && rects[0] == 0
            && rects[1] == 0;
        let alpha = if bright { 0x77 } else { 0x99 };
        let palette = [
            [0; 4],
            [0, 0, 0, alpha],
            [0x19, 0x33, if bright { 0x88 } else { 0x66 }, alpha],
            [0, 0, 0, 255],
        ];
        for r in rects.chunks_exact(4) {
            for y in r[1] as usize..r[3] as usize {
                for x in r[0] as usize..r[2] as usize {
                    let i = y * w + x;
                    let shade = self.shade(i);
                    let [left, right] = if self.discoverable[i] == 0 || shade == 3 {
                        if !full {
                            continue;
                        }
                        [3; 2]
                    } else if !self.wall(i) {
                        [shade; 2]
                    } else if y + 1 == h {
                        [3; 2]
                    } else if !self.wall(i + w) {
                        [shade.max(self.shade(i + w)); 2]
                    } else {
                        [
                            if x == 0 { 3 } else { self.side(i - 1, shade) },
                            if x + 1 == w {
                                3
                            } else {
                                self.side(i + 1, shade)
                            },
                        ]
                    };
                    let p = (y * stride + x) * 8;
                    for offset in [p, p + stride * 4] {
                        pixels[offset..offset + 4].copy_from_slice(&palette[left]);
                        pixels[offset + 4..offset + 8].copy_from_slice(&palette[right]);
                    }
                }
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_wall_and_atomic_rejection() {
        let fog = Fog {
            width: 3,
            tiles: &[1, 4, 1, 1, 4, 1],
            visible: &[1, 1, 0, 1, 1, 1],
            visited: &[0; 6],
            mapped: &[1; 6],
            discoverable: &[1; 6],
        };
        let mut pixels = [42; 128];
        assert_eq!(
            fog.paint(&[0, 0, 3, 2, 0, 0, 4, 1], true, 8, &mut pixels),
            None
        );
        assert_eq!(pixels, [42; 128]);
        assert_eq!(fog.paint(&[0, 0, 3, 2], true, 8, &mut pixels[..127]), None);
        fog.paint(&[1, 0, 2, 1], true, 8, &mut pixels).unwrap();
        assert_eq!(&pixels[8..16], &[0, 0, 0, 0, 25, 51, 136, 119]);
        assert_eq!(&pixels[40..48], &pixels[8..16]);
        assert_eq!(pixels[16], 42);
    }
}
