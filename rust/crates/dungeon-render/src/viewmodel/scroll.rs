//! Bounded model-space consumable presentation for unskinned wolf viewmodels.
//! The simulation supplies progress and paper samples; no cast logic lives here.

use super::{ViewmodelError, GPU_VIEWMODEL_VERTEX_STRIDE};

pub const PAPER_WIDTH: usize = 15;
pub const PAPER_HEIGHT: usize = 14;
pub const PAPER_CELLS: usize = PAPER_WIDTH * PAPER_HEIGHT;
pub const MAX_ASH: usize = 24;
pub const EXTRA_TRIANGLES: usize = 2 * (PAPER_CELLS + MAX_ASH);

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
    /// Original ordinary scroll appearance (atlas row 20, columns 1–12).
    pub appearance: u8,
    pub paper: [PaperCell; PAPER_CELLS],
    pub ash: [Ash; MAX_ASH],
}

impl ScrollVisual {
    pub(super) fn validate(&self) -> Result<(), ViewmodelError> {
        let unit = |value: f32| value.is_finite() && (0.0..=1.0).contains(&value);
        if self.appearance >= 12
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
        [-0.24 * t, 0.32 * t, -0.36 * t]
    }

    pub(super) fn write_geometry(&self, anchor: [f32; 3], output: &mut [f32]) -> usize {
        let shift = self.offset();
        let center = [
            anchor[0] + shift[0] + 0.04,
            anchor[1] + shift[1] + 0.20,
            anchor[2] + shift[2],
        ];
        let width = 0.28 * self.unfold.max(0.05);
        let height = 0.25;
        let dy = height / PAPER_HEIGHT as f32;
        let dz = width / PAPER_WIDTH as f32;
        let mut triangles = 0;
        for (index, cell) in self.paper.iter().enumerate() {
            // Real holes, not transparent fragments in the opaque weapon pass.
            if cell.alpha < 0.5 || self.reach == 0.0 {
                continue;
            }
            let row = index / PAPER_WIDTH;
            let col = index % PAPER_WIDTH;
            let y = center[1] + height * 0.5 - (row + 1) as f32 * dy;
            let z = center[2] - width * 0.5 + col as f32 * dz;
            let heat = cell.glow.max(cell.heat);
            write_quad(output, triangles, [center[0], y, z], dy, dz, self.tint);
            // Each mesh cell samples one exact original pixel. Nearest atlas
            // filtering and a center UV keep the rune mask and artwork aligned.
            let uv = [
                (f32::from(self.appearance) * 16.0 + col as f32 + 0.5) / 256.0,
                (304.0 + row as f32 + 0.5) / 512.0,
            ];
            for i in 0..6 {
                let start = (triangles * 3 + i) * GPU_VIEWMODEL_VERTEX_STRIDE;
                output[start + 6..start + 8].copy_from_slice(&uv);
                // Foreground material tag: .85..=.95 encodes emissive amount.
                output[start + 11] = 0.85 + 0.10 * heat;
            }
            triangles += 2;
        }
        for ash in &self.ash {
            if ash.alpha <= 0.0 || ash.size <= 0.0 {
                continue;
            }
            // Ash stays at the original cast location as the paw returns.
            let p = [
                anchor[0] - 0.20 + ash.position[2] * 0.3,
                anchor[1] + 0.52 + ash.position[1] * 0.3,
                anchor[2] - 0.36 + ash.position[0] * 0.3,
            ];
            let color = self.tint.map(|value| value * ash.alpha);
            write_quad(output, triangles, p, ash.size, ash.size, color);
            for i in 0..6 {
                output[(triangles * 3 + i) * GPU_VIEWMODEL_VERTEX_STRIDE + 11] = 0.97;
            }
            triangles += 2;
        }
        triangles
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
