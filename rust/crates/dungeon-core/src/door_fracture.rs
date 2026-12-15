// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Fracture Engine: deterministic clipped Voronoi prisms for thin panels.
//! Local coordinates match the shared door mesh, X [-0.5, 0.5], Z [0, 1].

use crate::destruction::Stage;

pub const COLS: usize = 8;
pub const ROWS: usize = 12;
pub const COUNT: usize = COLS * ROWS;
pub const HALF_THICKNESS: f32 = 0.08;
/// Two bits per stable piece index, independent of the legacy terrain map.
pub const STATE_BYTES: usize = COUNT / 4;
pub const PROJECTION_WIDTH: usize = 12;
pub const PROJECTION_HEIGHT: usize = 14;
const EPS: f64 = 1e-10;
// Short sliver edges meet almost at a corner; they must not transmit a split
// into a whole neighbouring prism. Scale by the nominal row spacing.
const MIN_GRAIN_BOND: f64 = 0.18 / ROWS as f64;
const GRAIN_CROSS_RATIO: f64 = 0.65;

type Point = [f64; 2];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Piece {
    pub col: usize,
    pub row: usize,
}

impl Piece {
    fn index(self) -> Option<usize> {
        (self.col < COLS && self.row < ROWS).then(|| self.row * COLS + self.col)
    }

    fn from_index(index: usize) -> Self {
        Self {
            col: index % COLS,
            row: index / COLS,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub site: Point,
    /// Counterclockwise X/Z polygon, with one neighbour per outgoing edge.
    pub polygon: Vec<Point>,
    pub neighbours: Vec<Option<Piece>>,
    bounds: [Point; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct DoorFracture {
    cells: Vec<Cell>,
    stages: [Stage; COUNT],
    revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelHit {
    pub piece: Piece,
    /// Ray parameter in the caller's direction units.
    pub t: f32,
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn distance2(a: Point, b: Point) -> f64 {
    let d = sub(a, b);
    dot(d, d)
}

fn random_unit(mut n: u64) -> f64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((n ^ (n >> 31)) >> 40) as f64 / 16_777_216.0
}

/// Sutherland-Hodgman clip against n dot p <= limit.
fn clip(poly: &[Point], n: Point, limit: f64, out: &mut Vec<Point>) {
    out.clear();
    for (a, b) in poly
        .iter()
        .zip(poly.iter().cycle().skip(1))
        .take(poly.len())
    {
        let da = dot(n, *a) - limit;
        let db = dot(n, *b) - limit;
        if da <= EPS {
            out.push(*a);
        }
        if (da <= EPS) != (db <= EPS) {
            let t = (da / (da - db)).clamp(0.0, 1.0);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out.dedup_by(|a, b| distance2(*a, *b) < EPS * EPS);
    if out.len() > 1 && distance2(out[0], out[out.len() - 1]) < EPS * EPS {
        out.pop();
    }
}

fn edge_neighbour(sites: &[Point], own: usize, a: Point, b: Point) -> Option<Piece> {
    let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    if (mid[0].abs() - 0.5).abs() < EPS || mid[1] < EPS || mid[1] > 1.0 - EPS {
        return None;
    }
    let d = distance2(mid, sites[own]);
    sites
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != own)
        .min_by(|(_, a), (_, b)| {
            (distance2(mid, **a) - d)
                .abs()
                .total_cmp(&(distance2(mid, **b) - d).abs())
        })
        .filter(|(_, p)| (distance2(mid, **p) - d).abs() < 1e-8)
        .map(|(i, _)| Piece::from_index(i))
}

fn seeded_sites(seed: u64) -> [Point; COUNT] {
    std::array::from_fn(|i| {
        let key = seed.wrapping_add((i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let jx = 0.15 + 0.70 * random_unit(key);
        let jz = 0.15 + 0.70 * random_unit(key ^ 0xd1b5_4a32_d192_ed03);
        [
            (i % COLS) as f64 / COLS as f64 + jx / COLS as f64 - 0.5,
            (i / COLS) as f64 / ROWS as f64 + jz / ROWS as f64,
        ]
    })
}

fn decode_stages(bytes: &[u8]) -> Option<[Stage; COUNT]> {
    if bytes.len() != STATE_BYTES {
        return None;
    }
    let mut stages = [Stage::Intact; COUNT];
    for (i, stage) in stages.iter_mut().enumerate() {
        *stage = match (bytes[i / 4] >> (2 * (i % 4))) & 3 {
            0 => Stage::Intact,
            1 => Stage::Dented,
            2 => Stage::Gone,
            _ => return None,
        };
    }
    Some(stages)
}

/// 2D projection needs only the sites and saved stages, not polygon meshes.
pub fn project_saved_stages(
    seed: u64,
    bytes: &[u8],
) -> Option<[u8; PROJECTION_WIDTH * PROJECTION_HEIGHT]> {
    let stages = decode_stages(bytes)?;
    let sites = seeded_sites(seed);
    Some(project_sites(&stages, sites))
}

fn project_sites(
    stages: &[Stage; COUNT],
    sites: [Point; COUNT],
) -> [u8; PROJECTION_WIDTH * PROJECTION_HEIGHT] {
    std::array::from_fn(|i| {
        let point = [
            ((i % PROJECTION_WIDTH) as f64 + 0.5) / PROJECTION_WIDTH as f64 - 0.5,
            1.0 - ((i / PROJECTION_WIDTH) as f64 + 0.5) / PROJECTION_HEIGHT as f64,
        ];
        let mut nearest = 0;
        let mut distance = f64::INFINITY;
        for (i, &site) in sites.iter().enumerate() {
            let candidate = distance2(point, site);
            if candidate < distance {
                distance = candidate;
                nearest = i;
            }
        }
        stages[nearest] as u8
    })
}

impl Default for DoorFracture {
    fn default() -> Self {
        Self::new(0)
    }
}

impl DoorFracture {
    /// Precompute once per seed. Jittered sites guarantee distinct seeds in
    /// each bin, while the actual polygons are nearest-site Voronoi regions.
    pub fn new(seed: u64) -> Self {
        let sites = seeded_sites(seed);
        // One scratch buffer for all half-plane clips, rather than one heap
        // allocation per site pair. Preserve clipping order and arithmetic.
        let mut scratch = Vec::with_capacity(12);
        let cells = sites
            .iter()
            .enumerate()
            .map(|(i, &site)| {
                let mut polygon = vec![[-0.5, 0.0], [0.5, 0.0], [0.5, 1.0], [-0.5, 1.0]];
                for (j, &other) in sites.iter().enumerate() {
                    if i != j {
                        let n = sub(other, site);
                        let limit = (dot(other, other) - dot(site, site)) * 0.5;
                        clip(&polygon, n, limit, &mut scratch);
                        std::mem::swap(&mut polygon, &mut scratch);
                    }
                }
                let neighbours = polygon
                    .iter()
                    .zip(polygon.iter().cycle().skip(1))
                    .take(polygon.len())
                    .map(|(&a, &b)| edge_neighbour(&sites, i, a, b))
                    .collect();
                let mut bounds = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
                for point in &polygon {
                    for (axis, &value) in point.iter().enumerate() {
                        bounds[0][axis] = bounds[0][axis].min(value);
                        bounds[1][axis] = bounds[1][axis].max(value);
                    }
                }
                Cell {
                    site,
                    polygon,
                    neighbours,
                    bounds,
                }
            })
            .collect();
        Self {
            cells,
            stages: [Stage::Intact; COUNT],
            revision: 0,
        }
    }

    /// Compact, version-independent payload; the owner stores the layout
    /// seed and a version separately. Reserved two-bit code 3 is rejected.
    pub fn encode_stages(&self) -> [u8; STATE_BYTES] {
        let mut bytes = [0; STATE_BYTES];
        for (i, stage) in self.stages.iter().enumerate() {
            bytes[i / 4] |= (*stage as u8) << (2 * (i % 4));
        }
        bytes
    }

    /// Decode atomically: a corrupt record cannot partially mutate a panel.
    pub fn restore_stages(&mut self, bytes: &[u8]) -> bool {
        let Some(stages) = decode_stages(bytes) else {
            return false;
        };
        if stages != self.stages {
            self.stages = stages;
            self.revision = self.revision.wrapping_add(1);
        }
        true
    }

    /// Pixel-centre sampling of the actual Voronoi partition, top row first.
    /// A nearest-site query is equivalent to the clipped cell in the panel.
    pub fn project_stages(&self) -> [u8; PROJECTION_WIDTH * PROJECTION_HEIGHT] {
        project_sites(&self.stages, std::array::from_fn(|i| self.cells[i].site))
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn cells(&self) -> impl Iterator<Item = (Piece, &Cell)> {
        self.cells
            .iter()
            .enumerate()
            .map(|(i, cell)| (Piece::from_index(i), cell))
    }

    pub fn cell(&self, piece: Piece) -> Option<&Cell> {
        self.cells.get(piece.index()?)
    }

    pub fn stage(&self, piece: Piece) -> Option<Stage> {
        Some(self.stages[piece.index()?])
    }

    pub fn occupied(&self, piece: Piece) -> bool {
        self.stage(piece).is_some_and(|stage| stage != Stage::Gone)
    }

    pub fn cleared(&self) -> bool {
        self.stages.iter().all(|&stage| stage == Stage::Gone)
    }

    /// Break the contacted prism and weaken only edge-sharing neighbours.
    pub fn apply_contact(&mut self, piece: Piece) -> Vec<Piece> {
        let mut removed = Vec::new();
        self.append_contact(piece, &mut removed);
        removed
    }

    // Area damage appends to one reusable list instead of allocating a
    // separate result for every individual hit. Keep the stable event order.
    fn append_contact(&mut self, piece: Piece, removed: &mut Vec<Piece>) {
        let Some(index) = piece.index() else {
            return;
        };
        if self.stages[index] == Stage::Gone {
            return;
        }
        self.stages[index] = Stage::Gone;
        removed.reserve(self.cells[index].neighbours.len() + 1);
        removed.push(piece);
        let mut visited = [false; COUNT];
        let cell = &self.cells[index];
        for (edge, neighbour) in cell.neighbours.iter().enumerate() {
            let Some(neighbour) = *neighbour else {
                continue;
            };
            let Some(i) = neighbour.index() else { continue };
            if visited[i] {
                continue;
            }
            visited[i] = true;
            match self.stages[i] {
                Stage::Intact => self.stages[i] = Stage::Dented,
                Stage::Dented => {
                    // Vertical wood fibres split more readily along their
                    // length. Across-grain neighbours need direct contact.
                    // Require a real shared bond as well: otherwise a jittered
                    // diagonal can tear away a whole shard through a hairline edge.
                    let delta = sub(self.cells[i].site, cell.site);
                    let a = cell.polygon[edge];
                    let b = cell.polygon[(edge + 1) % cell.polygon.len()];
                    if delta[1].abs() >= delta[0].abs() * GRAIN_CROSS_RATIO
                        && distance2(a, b) >= MIN_GRAIN_BOND * MIN_GRAIN_BOND
                    {
                        self.stages[i] = Stage::Gone;
                        removed.push(neighbour);
                    }
                }
                Stage::Gone => {}
            }
        }
        self.detach_unsupported(removed);
        self.revision = self.revision.wrapping_add(1);
    }

    /// A bounded area event in normalized panel coordinates. The owner can
    /// use it for scripted breakage or a blast; no terrain mutation here.
    pub fn apply_area(&mut self, center: [f32; 2], radius: f32) -> Vec<Piece> {
        if !center.iter().all(|v| v.is_finite()) || !radius.is_finite() || radius <= 0.0 {
            return Vec::new();
        }
        let center = center.map(f64::from);
        let radius2 = f64::from(radius).powi(2);
        let mut removed = Vec::with_capacity(COUNT);
        for i in 0..COUNT {
            if distance2(self.cells[i].site, center) <= radius2 {
                self.append_contact(Piece::from_index(i), &mut removed);
            }
        }
        removed
    }

    /// Conservative support: remaining prisms connected to a panel boundary
    /// stay attached; isolated islands fall as a group. No recursive flood.
    fn detach_unsupported(&mut self, removed: &mut Vec<Piece>) {
        let mut supported = [false; COUNT];
        let mut queue = [0usize; COUNT];
        let mut tail = 0;
        for (i, cell) in self.cells.iter().enumerate() {
            if self.stages[i] != Stage::Gone && cell.neighbours.contains(&None) {
                supported[i] = true;
                queue[tail] = i;
                tail += 1;
            }
        }
        let mut head = 0;
        while head < tail {
            let current = queue[head];
            head += 1;
            for neighbour in self.cells[current].neighbours.iter().flatten() {
                let Some(i) = neighbour.index() else {
                    continue;
                };
                if !supported[i] && self.stages[i] != Stage::Gone {
                    supported[i] = true;
                    queue[tail] = i;
                    tail += 1;
                }
            }
        }
        for (i, (stage, supported)) in self.stages.iter_mut().zip(supported).enumerate() {
            if *stage != Stage::Gone && !supported {
                *stage = Stage::Gone;
                removed.push(Piece::from_index(i));
            }
        }
    }

    /// Nearest occupied convex prism; a hole and its side walls use the
    /// same polygons as the renderer, not an approximate square hitbox.
    pub fn first_hit(&self, origin: [f32; 3], direction: [f32; 3], max_t: f32) -> Option<PanelHit> {
        self.first_hit_impl::<true>(origin, direction, max_t)
    }

    fn first_hit_impl<const BROAD_PHASE: bool>(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_t: f32,
    ) -> Option<PanelHit> {
        if !origin.iter().chain(&direction).all(|v| v.is_finite())
            || !max_t.is_finite()
            || max_t < 0.0
            || direction.iter().all(|&v| v == 0.0)
        {
            return None;
        }
        let o = origin.map(f64::from);
        let d = direction.map(f64::from);
        let mut interval = [0.0, f64::from(max_t)];
        for (axis, min, max) in [
            (0, -0.5, 0.5),
            (1, -f64::from(HALF_THICKNESS), f64::from(HALF_THICKNESS)),
            (2, 0.0, 1.0),
        ] {
            constrain(&mut interval, d[axis], max - o[axis])?;
            constrain(&mut interval, -d[axis], o[axis] - min)?;
        }
        // Compute the projected ray's conservative bounding rectangle once.
        // Reject cells before their more expensive convex half-plane tests.
        let range = [0, 2].map(|axis| {
            let a = o[axis] + interval[0] * d[axis];
            let b = o[axis] + interval[1] * d[axis];
            // Include rounding error from distant origins and near-edge hits.
            let margin =
                1e-7 + 8.0 * f64::EPSILON * (o[axis].abs() + (interval[1] * d[axis]).abs());
            [a.min(b) - margin, a.max(b) + margin]
        });
        let mut best: Option<PanelHit> = None;
        for (piece, cell) in self.cells() {
            if !self.occupied(piece) {
                continue;
            }
            if BROAD_PHASE
                && range
                    .iter()
                    .enumerate()
                    .any(|(axis, r)| r[1] < cell.bounds[0][axis] || r[0] > cell.bounds[1][axis])
            {
                continue;
            }
            let mut span = interval;
            if let Some(hit) = best {
                span[1] = span[1].min(f64::from(hit.t));
            }
            if let Some(t) = prism_hit(cell, o, d, span) {
                let t = t as f32;
                if best.map_or(true, |hit| t < hit.t) {
                    best = Some(PanelHit { piece, t });
                }
            }
        }
        best
    }
}

/// Clip t to slope*t <= limit.
fn constrain(span: &mut [f64; 2], slope: f64, limit: f64) -> Option<()> {
    if slope == 0.0 {
        if limit < -EPS {
            return None;
        }
    } else if slope > 0.0 {
        span[1] = span[1].min(limit / slope);
    } else {
        span[0] = span[0].max(limit / slope);
    }
    (span[0] <= span[1]).then_some(())
}

fn prism_hit(cell: &Cell, o: [f64; 3], d: [f64; 3], mut span: [f64; 2]) -> Option<f64> {
    for (&a, &b) in cell
        .polygon
        .iter()
        .zip(cell.polygon.iter().cycle().skip(1))
        .take(cell.polygon.len())
    {
        let edge = sub(b, a);
        let n = [edge[1], -edge[0]];
        constrain(
            &mut span,
            dot(n, [d[0], d[2]]),
            dot(n, sub(a, [o[0], o[2]])),
        )?;
    }
    Some(span[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broad_phase_matches_unfiltered_convex_ray_queries() {
        for seed in [0, 1, 42, 99, u64::MAX] {
            let mut door = DoorFracture::new(seed);
            for phase in 0..3 {
                if phase > 0 {
                    door.apply_area([0.0, 0.5], phase as f32 * 0.18);
                }
                for i in 0..400 {
                    let x = (i % 20) as f32 / 19.0 - 0.5;
                    let z = (i / 20) as f32 / 19.0;
                    for direction in [[0.0, 1.0, 0.0], [0.2, 1.0, -0.15], [-0.3, 1.0, 0.3]] {
                        let origin = [x, -0.2, z];
                        assert_eq!(
                            door.first_hit(origin, direction, 2.0),
                            door.first_hit_impl::<false>(origin, direction, 2.0)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn seeded_polygons_cover_the_panel_with_reciprocal_neighbours() {
        for seed in [0, 42, u64::MAX] {
            let door = DoorFracture::new(seed);
            assert_eq!(door, DoorFracture::new(seed));
            let mut area = 0.0;
            for (piece, cell) in door.cells() {
                assert!(cell.polygon.len() >= 3);
                assert_eq!(cell.polygon.len(), cell.neighbours.len());
                for (&a, &b) in cell
                    .polygon
                    .iter()
                    .zip(cell.polygon.iter().cycle().skip(1))
                    .take(cell.polygon.len())
                {
                    area += (a[0] * b[1] - a[1] * b[0]) * 0.5;
                }
                for neighbour in cell.neighbours.iter().flatten() {
                    assert!(door
                        .cell(*neighbour)
                        .unwrap()
                        .neighbours
                        .contains(&Some(piece)));
                }
            }
            assert!((area - 1.0).abs() < 1e-7);
        }
        assert_ne!(DoorFracture::new(0), DoorFracture::new(42));
    }

    #[test]
    fn contact_only_affects_the_actual_neighbour_graph() {
        let mut door = DoorFracture::new(42);
        let center = Piece { col: 3, row: 5 };
        let neighbours = door.cell(center).unwrap().neighbours.clone();
        assert_eq!(door.apply_contact(center), vec![center]);
        for (piece, _) in door.cells() {
            let expected = if piece == center {
                Stage::Gone
            } else if neighbours.contains(&Some(piece)) {
                Stage::Dented
            } else {
                Stage::Intact
            };
            assert_eq!(door.stage(piece), Some(expected));
        }
        assert!(door.apply_contact(center).is_empty());
        assert_eq!(door.revision(), 1);
    }

    #[test]
    fn weakened_wood_splits_along_substantial_grain_bonds_not_corner_slivers() {
        let mut cases = [0; 3];
        for seed in 0..12 {
            let layout = DoorFracture::new(seed);
            let center = Piece { col: 3, row: 5 };
            let cell = layout.cell(center).unwrap();
            for (edge, neighbour) in cell.neighbours.iter().enumerate() {
                let Some(neighbour) = neighbour else { continue };
                let delta = sub(layout.cell(*neighbour).unwrap().site, cell.site);
                let a = cell.polygon[edge];
                let b = cell.polygon[(edge + 1) % cell.polygon.len()];
                let length = distance2(a, b).sqrt();
                let mut door = layout.clone();
                let i = neighbour.index().unwrap();
                door.stages[i] = Stage::Dented;
                let persisted = door.encode_stages();
                let mut restored = DoorFracture::new(seed);
                assert!(restored.restore_stages(&persisted));
                let removed = door.apply_contact(center);
                assert_eq!(restored.apply_contact(center), removed);
                assert_eq!(restored.encode_stages(), door.encode_stages());
                let path = if delta[1].abs() < delta[0].abs() * GRAIN_CROSS_RATIO {
                    1 // across grain
                } else if length < MIN_GRAIN_BOND {
                    2 // ends almost meet at a corner
                } else {
                    0 // substantial bond along grain
                };
                cases[path] += 1;
                assert_eq!(removed.contains(neighbour), path == 0);
                if path != 0 {
                    assert_eq!(door.stage(*neighbour), Some(Stage::Dented));
                }
            }
        }
        assert!(cases.iter().all(|&count| count > 0), "cases: {cases:?}");
    }

    #[test]
    fn compact_state_round_trips_and_rejects_corruption_atomically() {
        let mut door = DoorFracture::new(42);
        door.apply_contact(Piece { col: 3, row: 5 });
        let bytes = door.encode_stages();
        assert_eq!(bytes.len(), 24);
        let mut restored = DoorFracture::new(42);
        assert!(restored.restore_stages(&bytes));
        assert_eq!(restored, door);
        assert!(restored.restore_stages(&bytes));
        assert_eq!(restored.revision(), 1);
        let mut corrupt = bytes;
        corrupt[23] = 0xff;
        assert!(!restored.restore_stages(&corrupt));
        assert!(!restored.restore_stages(&bytes[..23]));
        assert_eq!(restored, door);
    }

    #[test]
    fn area_damage_matches_ordered_individual_contacts() {
        for seed in [0, 42, u64::MAX] {
            let mut batch = DoorFracture::new(seed);
            let mut sequential = batch.clone();
            for (center, radius) in [([0.0, 0.5], 0.2), ([-0.2, 0.8], 0.3), ([0.0, 0.5], 2.0)] {
                let center = center.map(f64::from);
                let radius2 = f64::from(radius).powi(2);
                let mut expected = Vec::new();
                for i in 0..COUNT {
                    if distance2(sequential.cells[i].site, center) <= radius2 {
                        expected.extend(sequential.apply_contact(Piece::from_index(i)));
                    }
                }
                let actual = batch.apply_area(center.map(|v| v as f32), radius);
                assert_eq!(actual, expected);
                assert_eq!(batch, sequential);
            }
        }
    }

    #[test]
    fn saved_projection_matches_full_geometry_without_constructing_polygons() {
        for seed in [0, 42, 99, u64::MAX] {
            let mut door = DoorFracture::new(seed);
            for i in 0..COUNT {
                assert_eq!(
                    project_saved_stages(seed, &door.encode_stages()),
                    Some(door.project_stages())
                );
                door.apply_contact(Piece::from_index(i));
            }
        }
        assert!(project_saved_stages(0, &[255; STATE_BYTES]).is_none());
        assert!(project_saved_stages(0, &[]).is_none());
    }

    #[test]
    fn projection_samples_match_ray_occlusion_and_restore() {
        let mut door = DoorFracture::new(42);
        assert!(door.project_stages().iter().all(|&stage| stage == 0));
        door.apply_area([0.0, 0.5], 0.2);
        let projection = door.project_stages();
        assert!(projection.contains(&2));
        for (i, &stage) in projection.iter().enumerate() {
            let x = ((i % PROJECTION_WIDTH) as f32 + 0.5) / PROJECTION_WIDTH as f32 - 0.5;
            let z = 1.0 - ((i / PROJECTION_WIDTH) as f32 + 0.5) / PROJECTION_HEIGHT as f32;
            assert_eq!(
                door.first_hit([x, -1.0, z], [0.0, 1.0, 0.0], 2.0).is_none(),
                stage == 2
            );
        }
        let mut restored = DoorFracture::new(42);
        assert!(restored.restore_stages(&door.encode_stages()));
        assert_eq!(restored.project_stages(), projection);
    }

    #[test]
    fn isolated_island_falls_after_last_support_breaks() {
        let mut door = DoorFracture::new(42);
        let center = Piece { col: 3, row: 5 };
        let neighbours: Vec<_> = door
            .cell(center)
            .unwrap()
            .neighbours
            .iter()
            .flatten()
            .copied()
            .collect();
        assert!(neighbours.len() >= 3);
        for &piece in &neighbours[1..] {
            door.stages[piece.index().unwrap()] = Stage::Gone;
        }
        let removed = door.apply_contact(neighbours[0]);
        assert!(removed.contains(&center));
        assert!(!door.occupied(center));
        assert!(door.apply_contact(center).is_empty());
    }

    #[test]
    fn repeated_area_events_are_bounded_deterministic_and_restore_exactly() {
        for seed in [0, 1, 42, 99, u64::MAX] {
            let mut door = DoorFracture::new(seed);
            let mut seen = [false; COUNT];
            for step in 0..48 {
                let x = (step % 8) as f32 / 7.0 - 0.5;
                let z = (step % 12) as f32 / 11.0;
                let removed = door.apply_area([x, z], 0.21);
                for piece in removed {
                    let i = piece.index().unwrap();
                    assert!(!seen[i]);
                    seen[i] = true;
                    assert_eq!(door.stage(piece), Some(Stage::Gone));
                }
                let mut restored = DoorFracture::new(seed);
                assert!(restored.restore_stages(&door.encode_stages()));
                assert_eq!(restored.encode_stages(), door.encode_stages());
                for (piece, cell) in door.cells() {
                    let [x, z] = cell.site.map(|v| v as f32);
                    let hit = restored.first_hit([x, -1.0, z], [0.0, 1.0, 0.0], 2.0);
                    assert_eq!(hit.map(|h| h.piece), door.occupied(piece).then_some(piece));
                }
            }
            for piece in door.apply_area([0.0, 0.5], 2.0) {
                let i = piece.index().unwrap();
                assert!(!seen[i]);
                seen[i] = true;
            }
            assert!(door.cleared() && seen.iter().all(|v| *v));
            assert!(door.apply_area([0.0, 0.5], 2.0).is_empty());
            assert!(door.apply_area([f32::NAN, 0.0], 1.0).is_empty());
        }
    }

    #[test]
    #[ignore = "release CPU microbenchmark; not a device FPS measurement"]
    fn fracture_workload_bench() {
        use std::{hint::black_box, time::Instant};
        let start = Instant::now();
        let mut panels: Vec<_> = (0..64).map(DoorFracture::new).collect();
        let layout = start.elapsed();
        let start = Instant::now();
        for panel in &mut panels {
            for i in 0..24 {
                let x = (i % 8) as f32 / 7.0 - 0.5;
                let z = (i % 12) as f32 / 11.0;
                black_box(panel.apply_area([x, z], 0.12));
                black_box(panel.first_hit([x, -1.0, z], [0.0, 1.0, 0.0], 2.0));
            }
            black_box(panel.project_stages());
            black_box(panel.encode_stages());
        }
        eprintln!(
            "wolf-fracture: 64 layouts {layout:?}; 1536 area/ray events + projections {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn true_hole_passes_normal_rays_but_remaining_prisms_block() {
        let mut door = DoorFracture::new(42);
        let center = Piece { col: 3, row: 5 };
        let [x, z] = door.cell(center).unwrap().site.map(|v| v as f32);
        let origin = [x, -1.0, z];
        let direction = [0.0, 1.0, 0.0];
        assert_eq!(
            door.first_hit(origin, direction, 2.0).unwrap().piece,
            center
        );
        door.apply_contact(center);
        assert!(door.first_hit(origin, direction, 2.0).is_none());
        assert!(door.first_hit([x, 1.0, z], [0.0, -1.0, 0.0], 2.0).is_none());
        assert!(door
            .first_hit([x, -HALF_THICKNESS, z], [1.0, 1.0, 0.0], 1.0)
            .is_some());
        for i in 0..COUNT {
            door.apply_contact(Piece::from_index(i));
        }
        assert!(door.cleared());
        assert!(door.first_hit(origin, direction, 2.0).is_none());
    }
}
