//! Bounded model-space consumable presentation for unskinned wolf viewmodels.
//! The simulation supplies progress and paper samples; no cast logic lives here.

use super::{ViewmodelError, GPU_VIEWMODEL_VERTEX_STRIDE};

pub const PAPER_WIDTH: usize = 15;
pub const PAPER_HEIGHT: usize = 14;
pub const PAPER_CELLS: usize = PAPER_WIDTH * PAPER_HEIGHT;
pub const MAX_ASH: usize = 24;
const SCROLL_WIDTH: f32 = 0.54;
const SCROLL_HEIGHT: f32 = 0.50;
const CAST_PAW_SHIFT: [f32; 3] = [-0.52, 0.43, -0.47];
const PAPER_GRIP_SHIFT: [f32; 3] = [-0.045, 0.35, 0.0];
pub const EXTRA_TRIANGLES: usize = 2 * (PAPER_CELLS + MAX_ASH);

type PaperVertex = ([f32; 3], [f32; 3]);
type PaperLattice = [[PaperVertex; PAPER_WIDTH + 1]; PAPER_HEIGHT + 1];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PaperCell {
    pub alpha: f32,
    pub glow: f32,
    pub heat: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ash {
    pub position: [f32; 3],
    pub alpha: f32,
    pub size: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScrollVisual {
    /// Normalized left-paw reach, including return after combustion.
    pub reach: f32,
    pub unfold: f32,
    pub tint: [f32; 3],
    /// Original sprite: 0–11 ordinary row, 12–23 exotic row.
    pub appearance: u8,
    pub paper: [PaperCell; PAPER_CELLS],
    pub ash: [Ash; MAX_ASH],
}

impl ScrollVisual {
    pub(super) fn validate(&self) -> Result<(), ViewmodelError> {
        let unit = |value: f32| value.is_finite() && (0.0..=1.0).contains(&value);
        if self.appearance >= 24
            || !unit(self.reach)
            || !unit(self.unfold)
            || !self.tint.iter().copied().all(unit)
            || self
                .paper
                .iter()
                .any(|cell| !unit(cell.alpha) || !unit(cell.glow) || !unit(cell.heat))
            || self.ash.iter().any(|ash| {
                !unit(ash.alpha)
                    || !unit(ash.size)
                    || !ash.position.iter().all(|value| value.is_finite())
            })
        {
            return Err(ViewmodelError::NonFinitePose);
        }
        Ok(())
    }

    pub(super) fn offset(&self) -> [f32; 3] {
        let t = self.reach * self.reach * (3.0 - 2.0 * self.reach);
        CAST_PAW_SHIFT.map(|axis| axis * t)
    }

    pub(super) fn center(&self, anchor: [f32; 3]) -> [f32; 3] {
        let shift = self.offset();
        core::array::from_fn(|axis| anchor[axis] + shift[axis] + PAPER_GRIP_SHIFT[axis])
    }

    pub(super) fn write_geometry(&self, anchor: [f32; 3], output: &mut [f32]) -> usize {
        let center = self.center(anchor);
        let surface = PaperSurface::new(center, self.unfold);
        let lattice: PaperLattice =
            core::array::from_fn(|row| core::array::from_fn(|col| surface.vertex(col, row)));
        let mut triangles = 0;
        for (index, cell) in self.paper.iter().enumerate() {
            // Real holes, not transparent fragments in the opaque weapon pass.
            if cell.alpha < 0.5 || self.reach == 0.0 {
                continue;
            }
            let row = index / PAPER_WIDTH;
            let col = index % PAPER_WIDTH;
            let material = paper_material(*cell);
            let corners = [
                lattice[row + 1][col],
                lattice[row + 1][col + 1],
                lattice[row][col + 1],
                lattice[row][col],
            ];
            // UVs follow the same lattice as the curved paper. Nearest sampling
            // preserves each original atlas pixel and its matching rune cell.
            let uv = [
                paper_uv(self.appearance, col, row + 1),
                paper_uv(self.appearance, col + 1, row + 1),
                paper_uv(self.appearance, col + 1, row),
                paper_uv(self.appearance, col, row),
            ];
            for (i, corner) in [0, 1, 2, 0, 2, 3].into_iter().enumerate() {
                let start = (triangles * 3 + i) * GPU_VIEWMODEL_VERTEX_STRIDE;
                let vertex = &mut output[start..start + GPU_VIEWMODEL_VERTEX_STRIDE];
                vertex[..3].copy_from_slice(&corners[corner].0);
                vertex[3..6].copy_from_slice(&corners[corner].1);
                vertex[6..8].copy_from_slice(&uv[corner]);
                vertex[8..11].copy_from_slice(&self.tint);
                // Separate rune and combustion tags preserve dark scorch edges.
                vertex[11] = material;
            }
            triangles += 2;
        }
        for ash in &self.ash {
            if ash.alpha <= 0.0 || ash.size <= 0.0 {
                continue;
            }
            // Ash stays at the original cast location as the paw returns.
            let cast: [f32; 3] = core::array::from_fn(|axis| {
                anchor[axis] + CAST_PAW_SHIFT[axis] + PAPER_GRIP_SHIFT[axis]
            });
            let p = [
                cast[0] + ash.position[2] * 0.3,
                cast[1] + ash.position[1] * SCROLL_HEIGHT,
                cast[2] + ash.position[0] * SCROLL_WIDTH,
            ];
            let color = ember_color(self.tint, ash.alpha);
            let size = ash.size * (0.35 + 0.65 * ash.alpha.sqrt());
            write_quad(output, triangles, p, size, size, color);
            for i in 0..6 {
                output[(triangles * 3 + i) * GPU_VIEWMODEL_VERTEX_STRIDE + 11] = 0.97;
            }
            triangles += 2;
        }
        triangles
    }
}

/// Shared atlas coordinates for all 24 appearances. Adjacent intact cells
/// share UVs as well as positions; missing cells still create actual holes.
fn paper_uv(appearance: u8, col: usize, row: usize) -> [f32; 2] {
    [
        (f32::from(appearance % 12) * 16.0 + col as f32) / 256.0,
        (304.0 + f32::from(appearance / 12) * 16.0 + row as f32) / 512.0,
    ]
}

// Material alpha is a foreground shader tag, not transparency. The two
// ranges are disjoint: ordinary ink glow, then a darkening combustion front.
fn paper_material(cell: PaperCell) -> f32 {
    if cell.alpha < 1.0 || cell.heat > cell.glow {
        0.901 + 0.049 * cell.heat.max(cell.glow)
    } else {
        0.85 + 0.049 * cell.glow
    }
}

fn ember_color(tint: [f32; 3], life: f32) -> [f32; 3] {
    let hot = life * life;
    let soot = [0.19, 0.15, 0.12];
    core::array::from_fn(|i| (soot[i] * (1.0 - hot) + tint[i] * hot) * life)
}

/// Constant-length cylindrical paper with a residual curl. A single shared
/// parametric lattice avoids cracks between independently destroyed cells.
#[derive(Clone, Copy)]
struct PaperSurface {
    center: [f32; 3],
    angle: f32,
    radius: f32,
    curl: f32,
}

impl PaperSurface {
    fn new(center: [f32; 3], unfold: f32) -> Self {
        let t = unfold * unfold * (3.0 - 2.0 * unfold);
        // Nearly one turn at rest, opening into a gently curved sheet.
        let angle = 5.4 - 4.75 * t;
        Self {
            center,
            angle,
            radius: SCROLL_WIDTH / angle,
            curl: 0.012 + 0.016 * t,
        }
    }

    fn vertex(self, col: usize, row: usize) -> PaperVertex {
        let u = col as f32 / PAPER_WIDTH as f32 - 0.5;
        let v = 0.5 - row as f32 / PAPER_HEIGHT as f32;
        let angle = self.angle * u;
        let (sin, cos) = angle.sin_cos();
        // A small longitudinal curl keeps the parchment from looking rigid.
        let x = self.radius * (1.0 - cos) + self.curl * 4.0 * v * v;
        let slope = self.curl * 8.0 * v / SCROLL_HEIGHT;
        let normal = [-cos, slope * cos, sin];
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        (
            [
                self.center[0] + x,
                self.center[1] + SCROLL_HEIGHT * v,
                self.center[2] + self.radius * sin,
            ],
            normal.map(|component| component / length),
        )
    }
}

fn write_quad(
    output: &mut [f32],
    first_triangle: usize,
    origin: [f32; 3],
    dy: f32,
    dz: f32,
    color: [f32; 3],
) {
    let [x, y, z] = origin;
    let corners = [
        [x, y, z],
        [x, y, z + dz],
        [x, y + dy, z + dz],
        [x, y + dy, z],
    ];
    for (i, corner) in [0, 1, 2, 0, 2, 3].into_iter().enumerate() {
        let start = (first_triangle * 3 + i) * GPU_VIEWMODEL_VERTEX_STRIDE;
        let vertex = &mut output[start..start + GPU_VIEWMODEL_VERTEX_STRIDE];
        vertex[..3].copy_from_slice(&corners[corner]);
        vertex[3..6].copy_from_slice(&[-1.0, 0.0, 0.0]);
        vertex[8..11].copy_from_slice(&color);
        vertex[11] = 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_and_scorch_tags_do_not_overlap_and_embers_cool() {
        let cold = PaperCell {
            alpha: 1.0,
            glow: 0.0,
            heat: 0.0,
        };
        assert_eq!(paper_material(cold), 0.85);
        let lit = PaperCell { glow: 1.0, ..cold };
        assert!(paper_material(lit) < 0.9);
        let burning = PaperCell {
            alpha: 0.7,
            heat: 0.5,
            ..cold
        };
        assert!(paper_material(burning) > 0.9);
        let tint = [1.0, 0.35, 0.08];
        assert_eq!(ember_color(tint, 1.0), tint);
        assert_eq!(ember_color(tint, 0.0), [0.0; 3]);
        assert!(ember_color(tint, 0.5)[0] < 0.5);
    }

    #[test]
    fn scroll_unrolls_without_stretching_or_degenerate_cells() {
        for unfold in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let surface = PaperSurface::new([0.0; 3], unfold);
            let mut width = 0.0;
            for col in 0..PAPER_WIDTH {
                let (a, normal) = surface.vertex(col, PAPER_HEIGHT / 2);
                let (b, _) = surface.vertex(col + 1, PAPER_HEIGHT / 2);
                let delta = core::array::from_fn::<_, 3, _>(|i| b[i] - a[i]);
                let length = delta.iter().map(|v| v * v).sum::<f32>().sqrt();
                assert!(length > 0.01);
                width += length;
                assert!((normal.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 0.001);
            }
            assert!((width - SCROLL_WIDTH).abs() < 0.004);
        }
        let rolled = PaperSurface::new([0.0; 3], 0.0);
        let open = PaperSurface::new([0.0; 3], 1.0);
        assert!(open.vertex(PAPER_WIDTH, 7).0[2] - open.vertex(0, 7).0[2] > 0.50);
        assert_eq!(
            open.vertex(7, 0).0[1] - open.vertex(7, PAPER_HEIGHT).0[1],
            SCROLL_HEIGHT
        );
        assert!(rolled.vertex(0, 7).0[2].abs() < open.vertex(0, 7).0[2].abs());
        assert!(rolled.vertex(0, 7).0[0] > open.vertex(0, 7).0[0]);
    }

    #[test]
    fn adjacent_pixels_share_geometry_and_removed_cell_is_a_real_hole() {
        let mut visual = ScrollVisual {
            reach: 1.0,
            unfold: 0.5,
            tint: [1.0, 0.5, 0.1],
            appearance: 2,
            paper: [PaperCell {
                alpha: 1.0,
                glow: 0.0,
                heat: 0.0,
            }; PAPER_CELLS],
            ash: [Ash::default(); MAX_ASH],
        };
        let stride = GPU_VIEWMODEL_VERTEX_STRIDE;
        let mut buffer = vec![0.0; EXTRA_TRIANGLES * 3 * stride];
        let count = visual.write_geometry([0.0; 3], &mut buffer);
        assert_eq!(count, PAPER_CELLS * 2);
        assert_eq!(
            buffer[stride..stride + 6],
            buffer[6 * stride..6 * stride + 6]
        );
        assert_ne!(buffer[6..8], buffer[6 * stride + 6..6 * stride + 8]);
        assert_eq!(
            buffer[stride + 6..stride + 8],
            buffer[6 * stride + 6..6 * stride + 8]
        );
        for appearance in 0..24 {
            let top = paper_uv(appearance, 0, 0);
            let bottom = paper_uv(appearance, PAPER_WIDTH, PAPER_HEIGHT);
            assert_eq!(bottom[0] - top[0], PAPER_WIDTH as f32 / 256.0);
            assert_eq!(bottom[1] - top[1], PAPER_HEIGHT as f32 / 512.0);
        }
        // The same mesh serves all ordinary and exotic sprites; only UV changes.
        let reference = buffer.clone();
        for label in 0..24 {
            visual.appearance = label;
            visual.write_geometry([0.0; 3], &mut buffer);
            for (a, b) in buffer
                .chunks_exact(stride)
                .zip(reference.chunks_exact(stride))
                .take(count * 3)
            {
                assert_eq!(&a[..6], &b[..6]);
                assert_eq!(&a[8..], &b[8..]);
                assert!((a[6] - b[6] - (f32::from(label % 12) - 2.0) / 16.0).abs() < 0.00001);
                assert!((a[7] - b[7] - f32::from(label / 12) / 32.0).abs() < 0.00001);
            }
        }
        visual.paper[0].alpha = 0.0;
        assert_eq!(visual.write_geometry([0.0; 3], &mut buffer), count - 2);
    }
}
