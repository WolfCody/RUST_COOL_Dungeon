//! The moving elevator is a foreground 3D pass. The aperture reveals the
//! actual campaign world on either side of the interlevel handoff.
use super::{append_solid_box as block, WorldMeshError};
use dungeon_core::lift_lab::CampaignRide;

const STEEL: [f32; 4] = [0.27, 0.32, 0.34, 1.];
const SEAM: [f32; 4] = [0.045, 0.055, 0.06, 1.];
const AMBER: [f32; 4] = [1.0, 0.55, 0.09, 1.];
const LIGHT: [f32; 4] = [0.62, 0.94, 0.96, 1.];

pub(super) fn landing(v: &mut Vec<f32>, x: usize, y: usize, z: f32) -> Result<(), WorldMeshError> {
    let (x, y) = (x as f32, y as f32);
    // Two steel deck plates with a central seam and inset guide lights.
    block(
        v,
        [x + 0.01, y + 0.01, z],
        [x + 0.99, y + 0.99, z + 0.015],
        SEAM,
    )?;
    for left in [x + 0.04, x + 0.51] {
        block(
            v,
            [left, y + 0.12, z + 0.015],
            [left + 0.45, y + 0.88, z + 0.021],
            STEEL,
        )?;
        for h in [0.17, 0.79] {
            block(
                v,
                [left + 0.08, y + h, z + 0.021],
                [left + 0.37, y + h + 0.035, z + 0.024],
                LIGHT,
            )?;
        }
    }
    for i in 0..4 {
        let a = x + 0.045 + i as f32 * 0.23;
        for b in [y + 0.035, y + 0.91] {
            block(
                v,
                [a, b, z + 0.015],
                [a + 0.20, b + 0.055, z + 0.023],
                if i % 2 == 0 { AMBER } else { STEEL },
            )?;
        }
    }
    Ok(())
}

pub fn cabin(v: &mut Vec<f32>, ride: CampaignRide) -> Result<(), WorldMeshError> {
    let z = ride.height();
    let gap = ride.aperture() * 0.88;
    // Paired sliding doors. A recessed inspection strip exposes shaft ribs
    // fixed in world Z so the player sees the actual direction of travel.
    for side in [-1., 1.] {
        let edge = side * 0.90;
        // Side walls extend behind the eye on ultra-wide displays.
        block(
            v,
            [edge - 0.04, -0.2, z],
            [edge + 0.04, 1.2, z + 2.64],
            STEEL,
        )?;
        block(
            v,
            [edge - 0.07, -0.2, z + 0.95],
            [edge + 0.07, 1.06, z + 1.02],
            SEAM,
        )?;
        let mut panel = |lo: f32, hi: f32, front: f32, bottom: f32, top: f32, color| {
            let a = side * lo;
            let b = side * hi;
            block(
                v,
                [a.min(b), front, z + bottom],
                [a.max(b), front + 0.04, z + top],
                color,
            )
        };
        panel(0.83, 0.89, 1.05, 0., 2.7, STEEL)?;
        panel(0.838, 0.866, 1.038, 0.35, 2.28, LIGHT)?;
        panel(0., 0.84, 1.05, 0., 0.15, SEAM)?;
        panel(0., 0.84, 1.05, 2.16, 2.7, SEAM)?;
        panel(0.05, 0.56, 1.035, 2.22, 2.26, AMBER)?;
        for (bottom, top) in [(0., 1.41), (1.81, 2.7)] {
            panel(gap, gap + 0.94, 1.14, bottom, top, STEEL)?;
        }
        panel(gap, gap + 0.16, 1.14, 1.41, 1.81, STEEL)?;
        panel(gap + 0.68, gap + 0.94, 1.14, 1.41, 1.81, STEEL)?;
        panel(gap, gap + 0.022, 1.115, 0., 2.7, SEAM)?;
        panel(gap + 0.05, gap + 0.076, 1.108, 0.23, 2.06, AMBER)?;
        panel(gap + 0.12, gap + 0.79, 1.10, 1.04, 1.08, SEAM)?;
        for i in 0..4 {
            let x = gap + 0.18 + 0.13 * i as f32;
            panel(x, x + 0.022, 1.15, 1.41, 1.81, SEAM)?;
        }
        // The backing travels laterally with the door, never across the opening.
        panel(gap + 0.12, gap + 0.87, 1.36, 1.26, 1.98, SEAM)?;
        for i in 0..14 {
            let h = i as f32 * 0.45 - z;
            if (1.21..1.98).contains(&h) {
                panel(
                    gap + 0.16,
                    gap + 0.80,
                    1.29,
                    h,
                    h + 0.09,
                    if i % 3 == 0 { AMBER } else { STEEL },
                )?;
            }
        }
    }
    block(v, [-1., 0., z - 0.06], [1., 1.12, z], STEEL)?;
    block(v, [-1., 0., z + 2.57], [1., 1.12, z + 2.64], STEEL)
}
