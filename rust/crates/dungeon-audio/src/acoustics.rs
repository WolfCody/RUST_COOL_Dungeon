//! Grid-based sound propagation for the pseudo-3D dungeon.
//!
//! Cells are supplied by the authoritative Rust world snapshot. Closed doors
//! are opaque; open doors are traversable. The model is deterministic and
//! allocation-free per query after the cell grid has been built.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcousticCell {
    Open,
    StoneWall,
    WoodWall,
    ClosedStoneDoor,
    ClosedWoodDoor,
    OpenDoor,
}

impl AcousticCell {
    fn material(self) -> Option<WallMaterial> {
        match self {
            Self::Open | Self::OpenDoor => None,
            Self::StoneWall | Self::ClosedStoneDoor => Some(WallMaterial::Stone),
            Self::WoodWall | Self::ClosedWoodDoor => Some(WallMaterial::Wood),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallMaterial {
    Stone,
    Wood,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomKind {
    Outdoor,
    Corridor,
    SmallRoom,
    Hall,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomProfile {
    pub kind: RoomKind,
    pub rt60_seconds: f32,
    pub wet_gain: f32,
    pub first_reflection_seconds: f32,
    pub reflection_gain: f32,
}

impl RoomProfile {
    pub const OUTDOOR: Self = Self {
        kind: RoomKind::Outdoor,
        rt60_seconds: 0.0,
        wet_gain: 0.0,
        first_reflection_seconds: 0.0,
        reflection_gain: 0.0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundPath {
    pub distance_cells: f32,
    pub blocked_cells: u16,
    pub attenuation: f32,
    pub low_pass_hz: f32,
    pub transmission_delay_seconds: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcousticError {
    EmptyGrid,
    CellCountMismatch,
    InvalidCoordinate,
    InvalidSampleRate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticGrid<'a> {
    width: usize,
    height: usize,
    cells: &'a [AcousticCell],
}

impl<'a> AcousticGrid<'a> {
    pub fn new(
        width: usize,
        height: usize,
        cells: &'a [AcousticCell],
    ) -> Result<Self, AcousticError> {
        if width == 0 || height == 0 {
            return Err(AcousticError::EmptyGrid);
        }
        if width.checked_mul(height) != Some(cells.len()) {
            return Err(AcousticError::CellCountMismatch);
        }
        Ok(Self {
            width,
            height,
            cells,
        })
    }

    fn cell(&self, x: i32, y: i32) -> Option<AcousticCell> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        self.cells
            .get(y as usize * self.width + x as usize)
            .copied()
    }

    /// Trace source-to-listener through the level grid. Each crossed wall cell
    /// contributes material-dependent transmission loss and spectral damping.
    pub fn trace(
        &self,
        source: [f32; 2],
        listener: [f32; 2],
    ) -> Result<SoundPath, AcousticError> {
        if !source.iter().chain(listener.iter()).all(|v| v.is_finite())
            || source[0] < 0.0
            || source[1] < 0.0
            || listener[0] < 0.0
            || listener[1] < 0.0
            || source[0] >= self.width as f32
            || source[1] >= self.height as f32
            || listener[0] >= self.width as f32
            || listener[1] >= self.height as f32
        {
            return Err(AcousticError::InvalidCoordinate);
        }

        let dx = listener[0] - source[0];
        let dy = listener[1] - source[1];
        let distance = dx.hypot(dy);
        if distance <= f32::EPSILON {
            return Ok(SoundPath {
                distance_cells: 0.0,
                blocked_cells: 0,
                attenuation: 1.0,
                low_pass_hz: 20_000.0,
                transmission_delay_seconds: 0.0,
            });
        }

        let steps = (distance * 4.0).ceil().max(1.0) as usize;
        let mut previous = (-1_i32, -1_i32);
        let mut blocked = 0_u16;
        let mut gain = 1.0_f32;
        let mut cutoff = 20_000.0_f32;
        for step in 1..steps {
            let t = step as f32 / steps as f32;
            let x = (source[0] + dx * t).floor() as i32;
            let y = (source[1] + dy * t).floor() as i32;
            if (x, y) == previous {
                continue;
            }
            previous = (x, y);
            let Some(cell) = self.cell(x, y) else {
                continue;
            };
            if let Some(material) = cell.material() {
                blocked = blocked.saturating_add(1);
                match material {
                    WallMaterial::Stone => {
                        gain *= 0.22;
                        cutoff = cutoff.min(520.0);
                    }
                    WallMaterial::Wood => {
                        gain *= 0.42;
                        cutoff = cutoff.min(1_100.0);
                    }
                }
            }
        }

        Ok(SoundPath {
            distance_cells: distance,
            blocked_cells: blocked,
            attenuation: gain,
            low_pass_hz: cutoff,
            // One logical tile is not assumed to be one metre. The caller must
            // supply a calibrated world scale before using this as a real delay.
            transmission_delay_seconds: 0.0,
        })
    }

    /// Estimate the local enclosure by measuring clear spans from the source
    /// cell to the nearest opaque cell on four cardinal axes.
    pub fn room_profile(&self, source: [f32; 2]) -> Result<RoomProfile, AcousticError> {
        if !source.iter().all(|v| v.is_finite())
            || source[0] < 0.0
            || source[1] < 0.0
            || source[0] >= self.width as f32
            || source[1] >= self.height as f32
        {
            return Err(AcousticError::InvalidCoordinate);
        }

        let sx = source[0].floor() as i32;
        let sy = source[1].floor() as i32;
        let mut spans = [0_u16; 4];
        let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let mut open_boundary = false;
        for (index, (dx, dy)) in dirs.iter().enumerate() {
            for distance in 1..=64_i32 {
                match self.cell(sx + dx * distance, sy + dy * distance) {
                    Some(cell) if cell.material().is_some() => {
                        spans[index] = distance as u16;
                        break;
                    }
                    Some(_) => {}
                    None => {
                        open_boundary = true;
                        break;
                    }
                }
            }
        }

        if open_boundary || spans.contains(&0) {
            return Ok(RoomProfile::OUTDOOR);
        }

        let horizontal = f32::from(spans[0] + spans[1]);
        let vertical = f32::from(spans[2] + spans[3]);
        let narrow = horizontal.min(vertical);
        let area = horizontal * vertical;
        let (kind, rt60, wet, reflection, gain) =
            if narrow <= 4.0 && horizontal.max(vertical) >= 7.0 {
                (RoomKind::Corridor, 0.48, 0.18, 0.035, 0.24)
            } else if area >= 90.0 {
                (RoomKind::Hall, 1.65, 0.32, 0.075, 0.34)
            } else {
                (RoomKind::SmallRoom, 0.82, 0.22, 0.045, 0.27)
            };

        Ok(RoomProfile {
            kind,
            rt60_seconds: rt60,
            wet_gain: wet,
            first_reflection_seconds: reflection,
            reflection_gain: gain,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(width: usize, height: usize) -> Vec<AcousticCell> {
        let mut cells = vec![AcousticCell::Open; width * height];
        for x in 0..width {
            cells[x] = AcousticCell::StoneWall;
            cells[(height - 1) * width + x] = AcousticCell::StoneWall;
        }
        for y in 0..height {
            cells[y * width] = AcousticCell::StoneWall;
            cells[y * width + width - 1] = AcousticCell::StoneWall;
        }
        cells
    }

    #[test]
    fn clear_path_is_not_muffled() {
        let cells = grid(9, 7);
        let scene = AcousticGrid::new(9, 7, &cells).unwrap();
        let path = scene.trace([2.5, 3.5], [6.5, 3.5]).unwrap();
        assert_eq!(path.blocked_cells, 0);
        assert_eq!(path.low_pass_hz, 20_000.0);
        assert_eq!(path.attenuation, 1.0);
    }

    #[test]
    fn stone_wall_muffles_more_than_wood_and_open_door_does_not_block() {
        let mut cells = grid(9, 7);
        cells[3 * 9 + 4] = AcousticCell::StoneWall;
        let stone = AcousticGrid::new(9, 7, &cells)
            .unwrap()
            .trace([2.5, 3.5], [6.5, 3.5])
            .unwrap();
        cells[3 * 9 + 4] = AcousticCell::WoodWall;
        let wood = AcousticGrid::new(9, 7, &cells)
            .unwrap()
            .trace([2.5, 3.5], [6.5, 3.5])
            .unwrap();
        cells[3 * 9 + 4] = AcousticCell::OpenDoor;
        let open = AcousticGrid::new(9, 7, &cells)
            .unwrap()
            .trace([2.5, 3.5], [6.5, 3.5])
            .unwrap();
        assert!(stone.attenuation < wood.attenuation);
        assert!(stone.low_pass_hz < wood.low_pass_hz);
        assert_eq!(open.blocked_cells, 0);
    }

    #[test]
    fn closed_doors_are_occluders() {
        let mut cells = grid(9, 7);
        cells[3 * 9 + 4] = AcousticCell::ClosedWoodDoor;
        let scene = AcousticGrid::new(9, 7, &cells).unwrap();
        let path = scene.trace([2.5, 3.5], [6.5, 3.5]).unwrap();
        assert_eq!(path.blocked_cells, 1);
        assert!(path.attenuation < 1.0);
    }

    #[test]
    fn room_profile_distinguishes_small_room_and_hall() {
        let small = grid(9, 9);
        let profile = AcousticGrid::new(9, 9, &small)
            .unwrap()
            .room_profile([4.5, 4.5])
            .unwrap();
        assert_eq!(profile.kind, RoomKind::SmallRoom);

        let hall = grid(16, 16);
        let profile = AcousticGrid::new(16, 16, &hall)
            .unwrap()
            .room_profile([8.5, 8.5])
            .unwrap();
        assert_eq!(profile.kind, RoomKind::Hall);
    }

    #[test]
    fn malformed_grid_and_coordinates_are_rejected() {
        assert_eq!(
            AcousticGrid::new(2, 2, &[AcousticCell::Open]),
            Err(AcousticError::CellCountMismatch)
        );
        let cells = grid(5, 5);
        let scene = AcousticGrid::new(5, 5, &cells).unwrap();
        assert_eq!(
            scene.trace([-1.0, 1.0], [2.0, 2.0]),
            Err(AcousticError::InvalidCoordinate)
        );
    }
}
