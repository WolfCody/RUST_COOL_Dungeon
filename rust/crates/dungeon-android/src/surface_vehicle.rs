// SPDX-License-Identifier: GPL-3.0-or-later
//! Negotiate the Java presentation buffer once per drive. Physics, camera,
//! breakable contacts and interpolation live in platform-independent Rust.
use dungeon_core::drive_sim::DriveSim;
pub(super) use dungeon_core::drive_sim::{EXTENDED_LEN, FRAME_LEN};

pub(super) struct SurfaceVehicle {
    sim: DriveSim,
    extended: Option<bool>,
}

impl SurfaceVehicle {
    pub(super) fn new(
        blocked: Vec<u8>,
        width: usize,
        height: usize,
        car_row: usize,
    ) -> Option<Self> {
        Some(Self {
            sim: DriveSim::new(blocked, width, height, car_row)?,
            extended: None,
        })
    }

    // Legacy clients must never encounter obstacles they cannot see.
    pub(super) fn prepare(&mut self, live: bool, extended: bool) -> Option<&mut DriveSim> {
        match self.extended {
            Some(previous) if previous != extended => return None,
            None => {
                self.extended = Some(extended);
                if live && extended {
                    self.sim.enable_crates();
                }
            }
            _ => {}
        }
        Some(&mut self.sim)
    }
}
