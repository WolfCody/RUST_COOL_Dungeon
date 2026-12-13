//! Port of `mechanics/ConeAOE.java`: a cone made of ballistic rays.

use std::collections::BTreeSet;

use crate::ballistics::{Ballistica, BallisticaError, BallisticaParams, ProjectileMap};
use crate::geometry::PointI;
use crate::grid::GridSize;

// Same literals as Java's PointF, so rounding matches.
#[allow(clippy::approx_constant)]
const G2R: f32 = 3.1415926_f32 / 180.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConeAoe {
    /// Rays in clockwise scan order.
    pub rays: Vec<Ballistica>,
    /// The subset of `rays` that targets the outer arc.
    pub outer_rays: Vec<Ballistica>,
    /// Indices into rays, preserving outer membership even for identical paths.
    pub outer_ray_indices: Vec<usize>,
    /// Every cell covered by the cone, excluding the source.
    pub cells: BTreeSet<usize>,
}

impl ConeAoe {
    /// Build a cone around `core`. Pass `f32::INFINITY` for no distance limit.
    pub fn build(
        grid: GridSize,
        core: &Ballistica,
        max_dist: f32,
        degrees: f32,
        map: ProjectileMap<'_>,
        params: BallisticaParams,
    ) -> Result<Self, BallisticaError> {
        let width = grid.width();
        let height = grid.area() / width;
        let point = |cell: usize| PointI {
            x: (cell % width) as i32,
            y: (cell / width) as i32,
        };

        let source = point(core.source_pos);
        let target = point(core.collision_pos);
        let from = (source.x as f32 + 0.5, source.y as f32 + 0.5);
        let mut to = (target.x as f32 + 0.5, target.y as f32 + 0.5);

        let distance = |a: (f32, f32), b: (f32, f32)| {
            let (dx, dy) = (a.0 - b.0, a.1 - b.1);
            f64::from(dx * dx + dy * dy).sqrt() as f32
        };

        if distance(from, to) > max_dist {
            let d = max_dist / distance(from, to);
            to = (from.0 + (to.0 - from.0) * d, from.1 + (to.1 - from.1) * d);
        }
        let radius = distance(from, to) + 0.5;
        let initial = f64::from(to.1 - from.1).atan2(f64::from(to.0 - from.0)) as f32 / G2R;

        let scan = |angle: f32, length: f32| {
            let a = f64::from(angle * G2R);
            let mut x = length * a.cos() as f32 + from.0;
            let mut y = length * a.sin() as f32 + from.1;
            x += if from.0 > x { 0.5 } else { -0.5 };
            y += if from.1 > y { 0.5 } else { -0.5 };
            let x = (x.floor() as i32).clamp(0, width as i32 - 1) as usize;
            let y = (y.floor() as i32).clamp(0, height as i32 - 1) as usize;
            x + y * width
        };

        let mut targets = Vec::new();
        let mut outer = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut angle = initial + degrees / 2.0;
        while angle >= initial - degrees / 2.0 {
            let cell = scan(angle, radius);
            outer.insert(cell);
            if seen.insert(cell) {
                targets.push(cell);
            }
            if radius >= 4.0 {
                let inner = scan(angle, radius - 1.0);
                if seen.insert(inner) {
                    targets.push(inner);
                }
            }
            angle -= 0.5;
        }

        let mut cone = Self {
            rays: Vec::new(),
            outer_rays: Vec::new(),
            outer_ray_indices: Vec::new(),
            cells: BTreeSet::new(),
        };
        for cell in targets {
            let ray = Ballistica::build(grid, source, point(cell), map, params)?;
            cone.cells.extend(ray.sub_path(1, ray.distance));
            if outer.contains(&cell) {
                cone.outer_ray_indices.push(cone.rays.len());
                cone.outer_rays.push(ray.clone());
            }
            cone.rays.push(ray);
        }
        Ok(cone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_field_cone_points_forward() {
        let grid = GridSize::new(11, 11).unwrap();
        let (open, none) = ([true; 121], [false; 121]);
        let map = ProjectileMap::new(&open, &none, &none, &none);
        let params = BallisticaParams::STOP_TARGET;
        let from = PointI { x: 3, y: 5 };
        let to = PointI { x: 7, y: 5 };
        let core = Ballistica::build(grid, from, to, map, params).unwrap();
        let cone = ConeAoe::build(grid, &core, f32::INFINITY, 60.0, map, params).unwrap();
        assert!(cone.cells.contains(&(5 * 11 + 6)));
        assert!(!cone.cells.contains(&(5 * 11 + 2)));
    }
}
