// SPDX-License-Identifier: GPL-3.0-or-later
//! Campaign web lifetime and terrain overlays. No diffusion or area expansion.
use crate::geometry::RectI;
use std::ops::Range;

pub struct WebArea {
    span: Range<usize>,
    stride: usize,
    columns: usize,
}

impl WebArea {
    pub fn new(len: usize, width: usize, rect: RectI) -> Option<Self> {
        if width == 0
            || len > i32::MAX as usize
            || len % width != 0
            || rect.left < 0
            || rect.top < 0
            || rect.left >= rect.right
            || rect.top >= rect.bottom
            || rect.right as usize > width
            || rect.bottom as usize > len / width
        {
            return None;
        }
        let start = rect.top as usize * width + rect.left as usize;
        let end = (rect.bottom as usize - 1) * width + rect.right as usize;
        Some(Self {
            span: start..end,
            stride: width,
            columns: (rect.right - rect.left) as usize,
        })
    }

    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// Only copy the contiguous span intersecting the active rectangle.
    /// Preserve gaps in next, and return absolute cell IDs in Java callback order.
    pub fn tick(
        &self,
        current: &[i32],
        next: &mut [i32],
        expired: &mut [i32],
    ) -> Option<(i32, usize)> {
        let n = self.span.len();
        if current.len() != n
            || next.len() != n
            || expired.len() < self.columns * n.div_ceil(self.stride)
        {
            return None;
        }
        let mut volume = 0i32;
        let mut count = 0;
        for x in 0..self.columns {
            for i in (x..n).step_by(self.stride) {
                next[i] = current[i].max(1) - 1;
                volume = volume.wrapping_add(next[i]);
                if current[i] == 1 {
                    expired[count] = (self.span.start + i) as i32;
                    count += 1;
                }
            }
        }
        Some((volume, count))
    }
}

pub fn overlay(current: &[i32], solid: &mut [u8], flammable: &mut [u8]) -> Option<()> {
    if solid.len() != current.len() || flammable.len() != current.len() {
        return None;
    }
    for (i, &v) in current.iter().enumerate() {
        if v > 0 {
            solid[i] = 1;
            flammable[i] = 1;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_tick_preserves_gaps_and_wraps_volume() {
        let a = WebArea::new(20, 5, RectI::new(1, 1, 4, 3)).unwrap();
        assert_eq!(a.span(), 6..14);
        let mut next = [99; 8];
        let mut ids = [0; 6];
        assert_eq!(
            a.tick(&[1, i32::MAX, 1, 1, 1, 1, i32::MIN, 4], &mut next, &mut ids),
            Some((i32::MIN + 1, 3))
        );
        assert_eq!(next, [0, i32::MAX - 1, 0, 99, 99, 0, 0, 3]);
        assert_eq!(&ids[..3], &[6, 11, 8]);
    }
    #[test]
    fn rejects_bad_bounds_or_short_buffers_before_writes() {
        for rect in [
            RectI::new(-1, 0, 1, 1),
            RectI::new(0, 0, 3, 1),
            RectI::new(0, 0, 1, 3),
        ] {
            assert!(WebArea::new(4, 2, rect).is_none());
        }
        let a = WebArea::new(4, 2, RectI::new(0, 0, 2, 2)).unwrap();
        let mut next = [42; 4];
        assert!(a.tick(&[1; 4], &mut next, &mut [0; 3]).is_none());
        assert_eq!(next, [42; 4]);
    }
    #[test]
    fn overlay_only_adds_flags() {
        let mut solid = [1, 0, 0];
        let mut fire = [0, 1, 0];
        overlay(&[0, -1, 1], &mut solid, &mut fire).unwrap();
        assert_eq!(solid, [1, 0, 1]);
        assert_eq!(fire, [0, 1, 1]);
    }
}
