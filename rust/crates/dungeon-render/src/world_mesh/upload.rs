// SPDX-License-Identifier: GPL-3.0-or-later
//! Map campaign tile indices to GLES UVs while streaming the immutable world.
//! WorldMesh appends the movable car last. Keep that suffix in the same array
//! so the renderer can fill two VBOs without splitting or cloning the level.
use super::chunks::{CAR, CHUNK_VERTICES};
use super::{WorldMesh, MAX_WORLD_VERTICES, WORLD_VERTEX_STRIDE as S};

const TRI: usize = 3 * S;
const PAGE: usize = CHUNK_VERTICES * S;

struct Tiles<'a> {
    width: usize,
    floors: &'a [i32],
    walls: &'a [i32],
}

impl Tiles<'_> {
    fn at(&self, tiles: &[i32], x: i32, y: i32) -> Option<i32> {
        let (x, y) = (x as usize, y as usize);
        if x >= self.width || y >= tiles.len() / self.width {
            return None;
        }
        let id = tiles[y * self.width + x];
        (0..256).contains(&id).then_some(id)
    }

    fn paint(&self, tri: &mut [f32]) {
        let material = tri[11];
        if material == 0.75 {
            for v in tri.chunks_exact_mut(S) {
                v[11] = 1.;
            }
            return;
        }
        // Sky, town features, doors, shelves, flames and rooftop parts own their UVs.
        if self.floors.is_empty()
            || matches!(
                material,
                0.60 | 0.62
                    | 0.69
                    | 0.71
                    | 0.76
                    | super::regional_props::FLAME
                    | 0.79
                    | 0.80
                    | 0.81
            )
            || (2.0..18.0).contains(&material)
        {
            return;
        }
        let (nx, ny, nz) = (tri[3], tri[4], tri[5]);
        let floor = nz > 0.80;
        if !(floor || nz.abs() < 0.30 && nx.abs() + ny.abs() > 0.80) {
            return;
        }

        // Preserve the old renderer's divide-before-add rounding at cell edges.
        let center = |k: usize| tri[k] / 3. + tri[S + k] / 3. + tri[2 * S + k] / 3.;
        let (x, y) = (center(0), center(1));
        if floor {
            let (x, y) = (x.floor() as i32, y.floor() as i32);
            if let Some(id) = self.at(self.floors, x, y) {
                for v in tri.chunks_exact_mut(S) {
                    let (u, t) = (v[0] - x as f32, v[1] - y as f32);
                    atlas(v, id, u, t);
                }
            }
        } else {
            // The wall normal points into the room. Step into the solid tile.
            let x = (x - nx * 0.02).floor() as i32;
            let y = (y - ny * 0.02).floor() as i32;
            if let Some(id) = self.at(self.walls, x, y) {
                let lo = tri[7].min(tri[S + 7]).min(tri[2 * S + 7]);
                let hi = tri[7].max(tri[S + 7]).max(tri[2 * S + 7]);
                let span = (hi - lo).max(0.0001);
                for v in tri.chunks_exact_mut(S) {
                    let (u, t) = (v[6], 1. - (v[7] - lo) / span);
                    atlas(v, id, u, t);
                }
            }
        }
    }
}

// 16x16 top-down tile sheet. Inset half a texel to avoid adjacent tiles.
fn atlas(v: &mut [f32], id: i32, u: f32, t: f32) {
    let coord = |tile: i32, local: f32| {
        let inset = 0.5 / 16. + local.clamp(0., 1.) * (15. / 16.);
        (tile as f32 + inset) / 16.
    };
    v[6] = coord(id & 15, u);
    v[7] = coord(id >> 4, t);
    v[11] = 0.5;
}

// Both the legacy page writer and the direct renderer use the same triangle
// conversion. A car must be a contiguous suffix of whole triangles.
fn paint_upload(tiles: &Tiles<'_>, data: &mut [f32], car: &mut usize) -> Option<()> {
    for tri in data.chunks_exact_mut(TRI) {
        let moving = tri[11] == CAR;
        if (tri[S + 11] == CAR) != moving || (tri[2 * S + 11] == CAR) != moving {
            return None;
        }
        if moving {
            *car += 3;
            for v in tri.chunks_exact_mut(S) {
                v[11] = 1.;
            }
        } else if *car != 0 {
            return None;
        } else {
            tiles.paint(tri);
        }
    }
    Some(())
}

impl WorldMesh {
    /// Vertex count of the trailing moving car, independent of atlas changes.
    pub fn upload_car_vertices(&self) -> Option<usize> {
        let total = self.vertex_count();
        if total == 0 || total > MAX_WORLD_VERTICES || self.vertices.len() % TRI != 0 {
            return None;
        }
        let car = self
            .vertices
            .rchunks_exact(S)
            .take_while(|v| v[11] == CAR)
            .count();
        (car < total && car % 3 == 0).then_some(car)
    }

    fn upload_tiles<'a>(
        &self,
        width: usize,
        floors: &'a [i32],
        walls: &'a [i32],
    ) -> Option<Tiles<'a>> {
        if width == 0 || floors.len() != walls.len() || floors.len() % width != 0 {
            return None;
        }
        self.upload_car_vertices()?;
        Some(Tiles {
            width,
            floors,
            walls,
        })
    }

    /// Write directly to the renderer's two existing CPU-side mesh buffers.
    /// No intermediate geometry allocation. Discard output on rejection.
    pub fn write_upload_into(
        &self,
        width: usize,
        floors: &[i32],
        walls: &[i32],
        terrain: &mut [f32],
        car: &mut [f32],
    ) -> Option<()> {
        let tiles = self.upload_tiles(width, floors, walls)?;
        let car_floats = self.upload_car_vertices()? * S;
        let terrain_floats = self.vertices.len() - car_floats;
        if terrain.len() != terrain_floats || car.len() != car_floats {
            return None;
        }
        let (terrain_src, car_src) = self.vertices.split_at(terrain_floats);
        terrain.copy_from_slice(terrain_src);
        car.copy_from_slice(car_src);
        let mut painted_car = 0;
        paint_upload(&tiles, terrain, &mut painted_car)?;
        if painted_car != 0 {
            return None;
        }
        paint_upload(&tiles, car, &mut painted_car)?;
        (painted_car * S == car_floats).then_some(())
    }

    /// Write whole triangles in source order. Offsets are floats, the result
    /// is the number of trailing car vertices. Discard partial output on error.
    pub fn write_upload(
        &self,
        width: usize,
        floors: &[i32],
        walls: &[i32],
        mut write: impl FnMut(usize, &[f32]) -> bool,
    ) -> Option<usize> {
        let tiles = self.upload_tiles(width, floors, walls)?;
        let mut car = 0;
        let mut scratch = Vec::with_capacity(PAGE.min(self.vertices.len()));
        for (i, src) in self.vertices.chunks(PAGE).enumerate() {
            scratch.clear();
            scratch.extend_from_slice(src);
            paint_upload(&tiles, &mut scratch, &mut car)?;
            if !write(i * PAGE, &scratch) {
                return None;
            }
        }
        (car < self.vertex_count()).then_some(car)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(vertices: Vec<f32>) -> WorldMesh {
        WorldMesh {
            vertices,
            door_panels: Vec::new(),
        }
    }

    #[test]
    fn direct_upload_matches_pages_and_rejects_invalid_layouts() {
        let mut data = vec![0.0; PAGE + TRI * 2];
        for v in data[PAGE + TRI..].chunks_exact_mut(S) {
            v[11] = CAR;
        }
        let mut world = mesh(data);
        let mut pages = vec![0.; world.vertices.len()];
        let mut terrain = vec![0.; PAGE + TRI];
        let mut car = vec![0.; TRI];
        assert_eq!(world.upload_car_vertices(), Some(3));
        assert_eq!(
            world.write_upload(1, &[17], &[21], |offset, page| {
                pages[offset..offset + page.len()].copy_from_slice(page);
                true
            }),
            Some(3)
        );
        assert_eq!(
            world.write_upload_into(1, &[17], &[21], &mut terrain, &mut car),
            Some(())
        );
        assert_eq!(&pages[..terrain.len()], terrain);
        assert_eq!(&pages[terrain.len()..], car);
        assert_eq!(
            world.write_upload_into(1, &[], &[], &mut terrain[1..], &mut car),
            None
        );
        // An earlier car triangle, or a split/mixed triangle, must be rejected.
        for v in world.vertices[..TRI].chunks_exact_mut(S) {
            v[11] = CAR;
        }
        assert_eq!(
            world.write_upload_into(1, &[], &[], &mut terrain, &mut car),
            None
        );
        world.vertices[11] = 0.;
        assert_eq!(
            world.write_upload_into(1, &[], &[], &mut terrain, &mut car),
            None
        );
    }

    #[test]
    fn upload_matches_legacy_android_uvs_bit_for_bit() {
        // Golden hash from FpsGpuRenderer.textureWorldVertices at 97618b1.
        // Exercise both wall normals, a flat V span, atlas corners, invalid
        // tiles, negative coordinates and every reserved material family.
        let mut data = Vec::new();
        let materials = [
            1., 0.75, 0.60, 0.62, 0.71, 0.76, 0.79, 0.80, 0.81, 2., 17., 18.,
        ];
        for m in materials {
            for face in 0..8 {
                for k in 0..3 {
                    let mut v = [0.; S];
                    v[0] = match face {
                        1 | 2 => 1.,
                        _ if k == 1 => 0.875,
                        _ => 0.125,
                    };
                    if face == 3 || face == 6 {
                        v[0] += 1.;
                    } else if face == 4 {
                        v[0] -= 1.;
                    }
                    v[1] = if k == 2 { 0.75 } else { 0.25 };
                    if face == 5 || face == 6 {
                        v[1] += 1.;
                    }
                    match face {
                        1 | 7 => v[3] = 1.,
                        2 => v[3] = -1.,
                        _ => v[5] = 1.,
                    }
                    v[6] = k as f32 - 0.25;
                    v[7] = 0.5;
                    if face != 7 {
                        v[7] += (2 * k) as f32;
                    }
                    v[11] = m;
                    data.extend(v);
                }
            }
        }
        let world = mesh(data);
        let mut hash = 0xcbf29ce484222325_u64;
        let result = world.write_upload(2, &[17, 255, -1, 256], &[32, 15, 20, 10], |_, page| {
            for value in page {
                hash = (hash ^ u64::from(value.to_bits())).wrapping_mul(0x100000001b3);
            }
            true
        });
        assert_eq!(result, Some(0));
        assert_eq!(hash, 0x0e1721133e73fb25);
    }

    #[test]
    fn upload_preserves_source_and_splits_car_across_pages() {
        let mut world = mesh(vec![0.; PAGE + TRI]);
        for v in world.vertices[PAGE - TRI..].chunks_exact_mut(S) {
            v[11] = CAR;
        }
        let original = world.clone();
        let mut packed = Vec::new();
        let result = world.write_upload(1, &[], &[], |offset, page| {
            assert_eq!(offset, packed.len());
            assert!(page.len() <= PAGE);
            packed.extend_from_slice(page);
            true
        });
        assert_eq!(result, Some(6));
        assert_eq!(world, original);
        assert_eq!(packed.len(), PAGE + TRI);
        assert_eq!(world.draw_bounds()[0] as usize, CHUNK_VERTICES - 3);
        assert_eq!(packed[..PAGE - TRI], original.vertices[..PAGE - TRI]);
        assert!(packed[PAGE - TRI..].chunks_exact(S).all(|v| v[11] == 1.));
        assert_eq!(world.write_upload(1, &[], &[], |i, _| i == 0), None);
    }

    #[test]
    fn upload_rejects_bad_tables_and_broken_triangle_boundaries() {
        let mut world = mesh(vec![0.; TRI * 2]);
        assert_eq!(world.write_upload(0, &[], &[], |_, _| true), None);
        assert_eq!(world.write_upload(1, &[0], &[], |_, _| true), None);
        assert_eq!(world.write_upload(2, &[0], &[0], |_, _| true), None);
        world.vertices[11] = CAR;
        assert_eq!(world.write_upload(1, &[], &[], |_, _| true), None);
        world.vertices[S + 11] = CAR;
        world.vertices[2 * S + 11] = CAR;
        assert_eq!(world.write_upload(1, &[], &[], |_, _| true), None);
        world.vertices.pop();
        assert_eq!(world.write_upload(1, &[], &[], |_, _| true), None);
    }

    #[test]
    #[ignore = "release-mode packing only, no JNI or GLES"]
    fn world_upload_bench() {
        use std::hint::black_box;
        let mut world = mesh(vec![0.; 90_000 * S]);
        for v in world.vertices.chunks_exact_mut(S) {
            v[5] = 1.;
            v[11] = 1.;
        }
        let mut output = vec![0.; world.vertices.len()];
        let start = std::time::Instant::now();
        for _ in 0..100 {
            let result = world.write_upload(1, &[17], &[0], |offset, page| {
                output[offset..offset + page.len()].copy_from_slice(page);
                true
            });
            assert_eq!(result, Some(0));
            black_box(&output);
        }
        eprintln!("CPU per 90k upload: {:?}", start.elapsed() / 100);
    }
}
