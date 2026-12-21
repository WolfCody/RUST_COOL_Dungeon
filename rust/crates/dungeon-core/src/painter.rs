// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded raster operations on a campaign grid, with no heap allocation.
#[derive(Clone, Copy)]
pub enum Shape {
    Line(i32, i32),
    Ellipse(i32, i32),
    Diamond(i32, i32),
}

pub fn paint(map: &mut [i32], stride: usize, x: i32, y: i32, shape: Shape, value: i32) -> bool {
    if stride == 0 || stride > 16384 || map.len() % stride != 0 || map.len() / stride > 16384 {
        return false;
    }
    let height = (map.len() / stride) as i32;
    let inside = |a: i32, b: i32| (0..stride as i32).contains(&a) && (0..height).contains(&b);
    if !inside(x, y) {
        return false;
    }
    let (w, h) = match shape {
        Shape::Line(tx, ty) => {
            if !inside(tx, ty) {
                return false;
            }
            let steps = (tx - x).abs().max((ty - y).abs());
            let divisor = steps.max(1) as f32;
            let (dx, dy) = ((tx - x) as f32 / divisor, (ty - y) as f32 / divisor);
            let (mut a, mut b) = (x as f32, y as f32);
            // Preserve incremental Java float rounding, including reversed diagonals.
            for _ in 0..=steps {
                let col = (a.round() as usize).min(stride - 1);
                let row = (b.round() as usize).min(height as usize - 1);
                map[row * stride + col] = value;
                a += dx;
                b += dy;
            }
            return true;
        }
        Shape::Ellipse(w, h) | Shape::Diamond(w, h) => (w, h),
    };
    if w <= 0 || h <= 0 {
        return true;
    }
    if w > stride as i32 - x || h > height - y {
        return false;
    }
    let first = (w - (h - 2 - h % 2)).max(2 + w % 2);
    // For h=1 or w=1 the original nested fill extends one cell on
    // either side. Validate the linear span before touching any row.
    if matches!(shape, Shape::Diamond(..)) && first > w {
        let left = x + (w - first) / 2;
        if y * stride as i32 + left < 0
            || (y + h - 1) * stride as i32 + left + first > map.len() as i32
        {
            return false;
        }
    }
    let rx = f64::from(w) / 2.;
    let ry = f64::from(h) / 2.;
    for row in 0..h {
        let width = match shape {
            Shape::Ellipse(..) => {
                let dy = f64::from(row) + 0.5 - ry;
                let half = (rx * rx * (1. - dy * dy / (ry * ry))).sqrt();
                if w % 2 == 0 {
                    2 * half.round() as i32
                } else {
                    2 * half.floor() as i32 + 1
                }
            }
            // Collapse the old overlapping nested rectangles to one span per row.
            _ => (first + 2 * row.min(h - 1 - row)).min(w.max(first)),
        };
        let offset = ((y + row) * stride as i32 + x + (w - width) / 2) as usize;
        map[offset..offset + width as usize].fill(value);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_outside_without_partial_paint() {
        for shape in [
            Shape::Line(9, 1),
            Shape::Ellipse(4, 5),
            Shape::Diamond(5, 4),
        ] {
            let mut map = [0; 16];
            assert!(!paint(&mut map, 4, 0, 0, shape, 1));
            assert_eq!(map, [0; 16]);
        }
    }
}
