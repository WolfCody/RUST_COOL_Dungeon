// SPDX-License-Identifier: GPL-3.0-or-later
//! Low-poly first-person weapon viewmodel loading and perspective projection.
//!
//! The AK glTF asset is embedded at build time. Rust owns glTF parsing,
//! three-part animation, hierarchical transforms, black-wolf paw generation, flat
//! shading, face culling and per-vertex perspective depth. Android uploads the
//! screen-space mesh to a dedicated depth-tested GLES foreground pass.

#[cfg(test)]
use std::collections::HashSet;
use std::sync::OnceLock;

use crate::camera::{CameraPose, Vec3};

#[cfg(test)]
const AK47_GLB: &[u8] = include_bytes!("../../../../core/src/main/assets/models/ak47_lowpoly.glb");
pub const VIEWMODEL_FLOATS_PER_TRIANGLE: usize = 12;
/// Shared local-axis contract for the AK/Saiga viewmodel and attached wolf paws.
/// +X runs stock-to-muzzle, +Y is up, and +Z is weapon width.
pub const VIEWMODEL_FORWARD_AXIS: [f32; 3] = [1.0, 0.0, 0.0];
pub const VIEWMODEL_UP_AXIS: [f32; 3] = [0.0, 1.0, 0.0];
pub const VIEWMODEL_WIDTH_AXIS: [f32; 3] = [0.0, 0.0, 1.0];
const FLOATS_PER_TRIANGLE: usize = VIEWMODEL_FLOATS_PER_TRIANGLE;
/// Maximum foreground weapon mesh size accepted by the Android JNI/GPU buffer contract.
/// Keep this in sync with RustFpsBridge.MAX_VIEWMODEL_TRIANGLES.
pub const MAX_VIEWMODEL_TRIANGLES: usize = 4_096;
const VIEWMODEL_NEAR_PLANE: f32 = 1.0;
const VIEWMODEL_FAR_PLANE: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MeshPart {
    Receiver,
    Bolt,
    Magazine,
    Paws,
    GripPaw,
    SupportPaw,
    Flashlight,
}

pub const VIEWMODEL_METADATA_FLOATS: usize = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewmodelPose {
    /// Weapon kick from 0 (settled) to 1 (maximum shot impulse).
    pub recoil: f32,
    /// Normalized movement phase in radians.
    pub bob_phase: f32,
    /// Camera pitch in radians.
    pub camera_pitch: f32,
    /// Small horizontal look sway in radians.
    pub camera_yaw_sway: f32,
    /// Normalized reload timeline supplied by the Rust weapon simulation.
    pub reload_progress: f32,
    /// Remaining 50 ms firing bolt cycle, normalized to [0, 1].
    pub bolt_cycle: f32,
    /// Muzzle flash envelope, normalized to [0, 1].
    pub muzzle_flash: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScreenVertex {
    pub x: f32,
    pub y: f32,
    /// Normalized OpenGL depth: 0 is the near plane, 1 is the far plane.
    pub depth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectedTriangle {
    pub vertices: [ScreenVertex; 3],
    pub color: [f32; 3],
    /// Larger values are farther from the camera and are drawn first.
    pub depth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewmodelError {
    InvalidViewport,
    NonFinitePose,
    InvalidGlb,
    MissingGlbBlob,
    InvalidGlbMesh,
    InvalidMaterial,
    OutputBufferTooSmall,
}

impl core::fmt::Display for ViewmodelError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidViewport => f.write_str("viewmodel viewport must be positive"),
            Self::NonFinitePose => f.write_str("viewmodel pose contains a non-finite value"),
            Self::InvalidGlb => f.write_str("AK glTF asset is invalid"),
            Self::MissingGlbBlob => f.write_str("AK glTF asset has no embedded binary buffer"),
            Self::InvalidGlbMesh => f.write_str("AK glTF mesh is missing or malformed"),
            Self::InvalidMaterial => f.write_str("AK glTF contains invalid vertex colors"),
            Self::OutputBufferTooSmall => f.write_str("viewmodel output buffer is too small"),
        }
    }
}

impl std::error::Error for ViewmodelError {}

#[derive(Debug, Clone, Copy)]
struct MeshTriangle {
    points: [[f32; 3]; 3],
    base_color: [f32; 3],
    part: MeshPart,
}

#[derive(Debug, Clone)]
struct ViewmodelMesh {
    triangles: Vec<MeshTriangle>,
    muzzle_socket: [f32; 3],
}

static AK47_MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();
static SAIGA12_MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();

fn ak47_mesh() -> Result<&'static ViewmodelMesh, ViewmodelError> {
    match AK47_MESH.get_or_init(build_ak102_mesh) {
        Ok(mesh) => Ok(mesh),
        Err(error) => Err(*error),
    }
}

/// Build the Saiga-12 from its own receiver, barrel, handguard and box magazine.
fn saiga12_mesh() -> Result<&'static ViewmodelMesh, ViewmodelError> {
    match SAIGA12_MESH.get_or_init(build_saiga12_mesh) {
        Ok(mesh) => Ok(mesh),
        Err(error) => Err(*error),
    }
}


#[cfg(test)]
fn node_part(name: &str) -> Option<MeshPart> {
    match name {
        "Receiver" => Some(MeshPart::Receiver),
        "Bolt" => Some(MeshPart::Bolt),
        "Magazine" => Some(MeshPart::Magazine),
        _ => None,
    }
}

/// Compose glTF column-major transforms as parent * local (T * R * S).
#[cfg(test)]
fn multiply_matrix4(parent: [[f32; 4]; 4], local: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut result = [[0.0_f32; 4]; 4];
    for (result_column, local_column) in result.iter_mut().zip(local.iter()) {
        for (row, result_value) in result_column.iter_mut().enumerate() {
            for (parent_column, local_component) in parent.iter().zip(local_column.iter()) {
                *result_value += parent_column[row] * local_component;
            }
        }
    }
    result
}

#[cfg(test)]
fn transform_point(matrix: [[f32; 4]; 4], point: [f32; 3]) -> [f32; 3] {
    [
        matrix[0][0] * point[0] + matrix[1][0] * point[1] + matrix[2][0] * point[2] + matrix[3][0],
        matrix[0][1] * point[0] + matrix[1][1] * point[1] + matrix[2][1] * point[2] + matrix[3][1],
        matrix[0][2] * point[0] + matrix[1][2] * point[1] + matrix[2][2] * point[2] + matrix[3][2],
    ]
}

#[cfg(test)]
fn visit_glb_node(
    node: gltf::Node<'_>,
    parent_matrix: [[f32; 4]; 4],
    blob: &[u8],
    triangles: &mut Vec<MeshTriangle>,
    muzzle_socket: &mut Option<[f32; 3]>,
    seen_parts: &mut [bool; 3],
    visited_nodes: &mut HashSet<usize>,
) -> Result<(), ViewmodelError> {
    if !visited_nodes.insert(node.index()) {
        return Ok(());
    }

    let matrix = multiply_matrix4(parent_matrix, node.transform().matrix());
    if let Some(part) = node.name().and_then(node_part) {
        let part_index = match part {
            MeshPart::Receiver => 0,
            MeshPart::Bolt => 1,
            MeshPart::Magazine => 2,
            MeshPart::Paws | MeshPart::GripPaw | MeshPart::SupportPaw | MeshPart::Flashlight => {
                unreachable!("procedural viewmodel parts are not glTF nodes")
            }
        };
        let mesh = node.mesh().ok_or(ViewmodelError::InvalidGlbMesh)?;
        seen_parts[part_index] = true;

        if part == MeshPart::Receiver {
            let raw_extras = node
                .extras()
                .as_ref()
                .ok_or(ViewmodelError::InvalidGlbMesh)?;
            let extras: serde_json::Value = serde_json::from_str(raw_extras.get())
                .map_err(|_| ViewmodelError::InvalidGlbMesh)?;
            let socket = extras
                .get("muzzle_socket")
                .and_then(serde_json::Value::as_array)
                .filter(|values| values.len() == 3)
                .ok_or(ViewmodelError::InvalidGlbMesh)?;
            let mut coordinates = [0.0_f32; 3];
            for (index, value) in socket.iter().enumerate() {
                coordinates[index] = value
                    .as_f64()
                    .map(|value| value as f32)
                    .filter(|value| value.is_finite())
                    .ok_or(ViewmodelError::InvalidGlbMesh)?;
            }
            *muzzle_socket = Some(transform_point(matrix, coordinates));
        }

        for primitive in mesh.primitives() {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                return Err(ViewmodelError::InvalidGlbMesh);
            }
            let reader = primitive.reader(|buffer| {
                if buffer.index() == 0 {
                    Some(blob)
                } else {
                    None
                }
            });
            let positions = reader
                .read_positions()
                .ok_or(ViewmodelError::InvalidGlbMesh)?
                .collect::<Vec<_>>();
            if positions.is_empty() {
                return Err(ViewmodelError::InvalidGlbMesh);
            }
            let colors = reader.read_colors(0).map(|values| {
                values
                    .into_rgba_f32()
                    .map(|color| [color[0], color[1], color[2]])
                    .collect::<Vec<_>>()
            });
            let indices = reader
                .read_indices()
                .map(|values| values.into_u32().collect::<Vec<_>>())
                .unwrap_or_else(|| (0..positions.len() as u32).collect());

            if indices.len() % 3 != 0
                || colors
                    .as_ref()
                    .is_some_and(|values| values.len() != positions.len())
                || indices
                    .iter()
                    .any(|index| *index as usize >= positions.len())
            {
                return Err(ViewmodelError::InvalidGlbMesh);
            }

            for face in indices.chunks_exact(3) {
                let mut points = [[0.0; 3]; 3];
                let mut face_colors = [[0.78; 3]; 3];
                for (corner, index) in face.iter().enumerate() {
                    points[corner] = transform_point(matrix, positions[*index as usize]);
                    if let Some(values) = &colors {
                        face_colors[corner] = values[*index as usize];
                    }
                }
                if face_colors
                    .iter()
                    .flatten()
                    .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
                {
                    return Err(ViewmodelError::InvalidMaterial);
                }
                if points.iter().flatten().any(|value| !value.is_finite()) {
                    return Err(ViewmodelError::InvalidGlbMesh);
                }
                let source_color = [
                    (face_colors[0][0] + face_colors[1][0] + face_colors[2][0]) / 3.0,
                    (face_colors[0][1] + face_colors[1][1] + face_colors[2][1]) / 3.0,
                    (face_colors[0][2] + face_colors[1][2] + face_colors[2][2]) / 3.0,
                ];
                // Refinish the inherited AK furniture as matte black AK-102
                // polymer while preserving luminance differences for metal parts.
                let luminance =
                    source_color[0] * 0.299 + source_color[1] * 0.587 + source_color[2] * 0.114;
                let finish = match part {
                    MeshPart::Receiver => [0.34, 0.38, 0.42],
                    MeshPart::Bolt => [0.42, 0.46, 0.50],
                    MeshPart::Magazine => [0.27, 0.31, 0.35],
                    MeshPart::Paws | MeshPart::GripPaw | MeshPart::SupportPaw => [1.0, 1.0, 1.0],
                    MeshPart::Flashlight => [0.72, 0.78, 0.84],
                };
                // Keep every imported receiver/bolt/magazine face inside
                // the matte-black value range; preserve source luminance as
                // shape detail without allowing bright GLB pixels to turn grey.
                let base_color = [
                    (luminance * finish[0]).clamp(0.0, 0.23),
                    (luminance * finish[1]).clamp(0.0, 0.23),
                    (luminance * finish[2]).clamp(0.0, 0.23),
                ];
                triangles.push(MeshTriangle {
                    points,
                    base_color,
                    part,
                });
            }
        }
    }

    for child in node.children() {
        visit_glb_node(
            child,
            matrix,
            blob,
            triangles,
            muzzle_socket,
            seen_parts,
            visited_nodes,
        )?;
    }
    Ok(())
}

/// Append a box using T * Rz * S. The face indices are outward-facing CCW.
#[cfg(test)]
fn append_box(
    triangles: &mut Vec<MeshTriangle>,
    center: [f32; 3],
    half_extents: [f32; 3],
    rotation_z: f32,
    color: [f32; 3],
) {
    let signs = [
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];
    let (sin, cos) = rotation_z.sin_cos();
    let mut corners = [[0.0_f32; 3]; 8];
    for (index, sign) in signs.iter().enumerate() {
        // Scale first, then rotate around Z, then translate: T * R * S.
        let scaled = [
            sign[0] * half_extents[0],
            sign[1] * half_extents[1],
            sign[2] * half_extents[2],
        ];
        corners[index] = [
            center[0] + scaled[0] * cos - scaled[1] * sin,
            center[1] + scaled[0] * sin + scaled[1] * cos,
            center[2] + scaled[2],
        ];
    }

    const FACES: [[usize; 3]; 12] = [
        [0, 2, 1],
        [0, 3, 2], // -Z
        [4, 5, 6],
        [4, 6, 7], // +Z
        [0, 4, 7],
        [0, 7, 3], // -X
        [1, 2, 6],
        [1, 6, 5], // +X
        [0, 1, 5],
        [0, 5, 4], // -Y
        [3, 7, 6],
        [3, 6, 2], // +Y
    ];
    for (index, face) in FACES.iter().enumerate() {
        let shade = if index / 2 == 1 {
            1.08
        } else if index / 2 == 4 {
            0.78
        } else {
            0.92
        };
        let face_color = [
            (color[0] * shade).min(0.18),
            (color[1] * shade).min(0.18),
            (color[2] * shade).min(0.18),
        ];
        triangles.push(MeshTriangle {
            points: [corners[face[0]], corners[face[1]], corners[face[2]]],
            base_color: face_color,
            part: MeshPart::Paws,
        });
    }
}

/// Two articulated-looking, low-poly black-wolf paws built in the weapon's local space.
/// They are deliberately part of the same viewmodel mesh, so every camera/recoil/reload
/// transform is shared with the rifle. No outline or white material is generated.
fn append_part_triangle(
    triangles: &mut Vec<MeshTriangle>,
    mut points: [[f32; 3]; 3],
    color: [f32; 3],
    interior_reference: [f32; 3],
    part: MeshPart,
) {
    let edge_a = [
        points[1][0] - points[0][0],
        points[1][1] - points[0][1],
        points[1][2] - points[0][2],
    ];
    let edge_b = [
        points[2][0] - points[0][0],
        points[2][1] - points[0][1],
        points[2][2] - points[0][2],
    ];
    let normal = cross(edge_a, edge_b);
    let face_center = [
        (points[0][0] + points[1][0] + points[2][0]) / 3.0,
        (points[0][1] + points[1][1] + points[2][1]) / 3.0,
        (points[0][2] + points[1][2] + points[2][2]) / 3.0,
    ];
    let outward = [
        face_center[0] - interior_reference[0],
        face_center[1] - interior_reference[1],
        face_center[2] - interior_reference[2],
    ];
    let dot = normal[0] * outward[0] + normal[1] * outward[1] + normal[2] * outward[2];
    if dot < 0.0 {
        points.swap(1, 2);
    }
    if normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2] <= 1.0e-10 {
        return;
    }
    triangles.push(MeshTriangle {
        points,
        base_color: color,
        part,
    });
}

fn append_oriented_triangle(
    triangles: &mut Vec<MeshTriangle>,
    points: [[f32; 3]; 3],
    color: [f32; 3],
    interior_reference: [f32; 3],
) {
    append_part_triangle(triangles, points, color, interior_reference, MeshPart::Paws);
}

/// Rounded low-poly palm/joint volume. Winding is corrected from the ellipsoid
/// centre so the mesh remains valid under the viewmodel's GL_CCW convention.
/// Add a two-triangle, irregular graphite surface patch to the visible
/// forearm surface. Flat patches keep the operator detail low-poly and bounded.
fn append_surface_patch(
    triangles: &mut Vec<MeshTriangle>,
    center: [f32; 3],
    half_extents: [f32; 2],
    color: [f32; 3],
    interior_reference: [f32; 3],
) {
    let [x, y, z] = center;
    let [half_width, half_height] = half_extents;
    let points = [
        [x - half_width, y - half_height * 0.55, z],
        [x + half_width * 0.72, y - half_height, z],
        [x + half_width, y + half_height * 0.62, z],
        [x - half_width * 0.68, y + half_height, z],
    ];
    append_part_triangle(
        triangles,
        [points[0], points[1], points[2]],
        color,
        interior_reference,
        MeshPart::Paws,
    );
    append_part_triangle(
        triangles,
        [points[0], points[2], points[3]],
        color,
        interior_reference,
        MeshPart::Paws,
    );
}

fn append_ellipsoid(
    triangles: &mut Vec<MeshTriangle>,
    center: [f32; 3],
    radii: [f32; 3],
    color: [f32; 3],
) {
    const LATITUDE_SEGMENTS: usize = 4;
    const LONGITUDE_SEGMENTS: usize = 8;
    let mut rings = vec![[[0.0_f32; 3]; LONGITUDE_SEGMENTS]; LATITUDE_SEGMENTS + 1];

    for (latitude, ring) in rings.iter_mut().enumerate() {
        let phi = core::f32::consts::PI * latitude as f32 / LATITUDE_SEGMENTS as f32;
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();
        for (longitude, vertex) in ring.iter_mut().enumerate() {
            let theta = core::f32::consts::TAU * longitude as f32 / LONGITUDE_SEGMENTS as f32;
            *vertex = [
                center[0] + radii[0] * sin_phi * theta.cos(),
                center[1] + radii[1] * cos_phi,
                center[2] + radii[2] * sin_phi * theta.sin(),
            ];
        }
    }

    for latitude in 0..LATITUDE_SEGMENTS {
        for longitude in 0..LONGITUDE_SEGMENTS {
            let next = (longitude + 1) % LONGITUDE_SEGMENTS;
            let a = rings[latitude][longitude];
            let b = rings[latitude + 1][longitude];
            let c = rings[latitude + 1][next];
            let d = rings[latitude][next];
            append_oriented_triangle(triangles, [a, b, c], color, center);
            append_oriented_triangle(triangles, [a, c, d], color, center);
        }
    }
}

/// A gently tapered, eight-sided low-poly segment with rounded joints.
fn append_tapered_segment(
    triangles: &mut Vec<MeshTriangle>,
    start: [f32; 3],
    end: [f32; 3],
    start_radius: f32,
    end_radius: f32,
    color: [f32; 3],
) {
    const SIDES: usize = 6;
    const RING_T: [f32; 3] = [0.0, 0.5, 1.0];
    let axis = normalize([end[0] - start[0], end[1] - start[1], end[2] - start[2]]);
    let reference = if axis[2].abs() > 0.86 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let basis_u = normalize(cross(axis, reference));
    let basis_v = normalize(cross(axis, basis_u));
    let mut rings = vec![[[0.0_f32; 3]; SIDES]; RING_T.len()];

    for (ring, t) in rings.iter_mut().zip(RING_T.iter().copied()) {
        let radius = start_radius + (end_radius - start_radius) * t;
        let center = [
            start[0] + (end[0] - start[0]) * t,
            start[1] + (end[1] - start[1]) * t,
            start[2] + (end[2] - start[2]) * t,
        ];
        for (side, vertex) in ring.iter_mut().enumerate() {
            let angle = core::f32::consts::TAU * side as f32 / SIDES as f32;
            *vertex = [
                center[0] + (basis_u[0] * angle.cos() + basis_v[0] * angle.sin()) * radius,
                center[1] + (basis_u[1] * angle.cos() + basis_v[1] * angle.sin()) * radius,
                center[2] + (basis_u[2] * angle.cos() + basis_v[2] * angle.sin()) * radius,
            ];
        }
    }

    for (ring, next_ring) in rings.windows(2).enumerate() {
        let middle_t = (RING_T[ring] + RING_T[ring + 1]) * 0.5;
        let interior = [
            start[0] + (end[0] - start[0]) * middle_t,
            start[1] + (end[1] - start[1]) * middle_t,
            start[2] + (end[2] - start[2]) * middle_t,
        ];
        for (side, a) in next_ring[0].iter().copied().enumerate() {
            let next = (side + 1) % SIDES;
            let b = next_ring[1][side];
            let c = next_ring[1][next];
            let d = next_ring[0][next];
            append_oriented_triangle(triangles, [a, b, c], color, interior);
            append_oriented_triangle(triangles, [a, c, d], color, interior);
        }
    }

    let start_inside = [
        start[0] + axis[0] * 0.01,
        start[1] + axis[1] * 0.01,
        start[2] + axis[2] * 0.01,
    ];
    let end_inside = [
        end[0] - axis[0] * 0.01,
        end[1] - axis[1] * 0.01,
        end[2] - axis[2] * 0.01,
    ];
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        append_oriented_triangle(
            triangles,
            [start, rings[0][side], rings[0][next]],
            color,
            start_inside,
        );
        append_oriented_triangle(
            triangles,
            [
                end,
                rings[RING_T.len() - 1][next],
                rings[RING_T.len() - 1][side],
            ],
            color,
            end_inside,
        );
    }
}

/// Add the small, recognizable mechanical features that define a tactical AK:
/// stepped dust cover, receiver pins, ribbed handguard, iron sights, gas tube,
/// front sight block and a vented muzzle brake. The mesh remains intentionally
/// low-poly and authored from the receiver's shared +X/+Y/+Z local axes.
fn append_weapon_box_part(
    triangles: &mut Vec<MeshTriangle>,
    center: [f32; 3],
    half: [f32; 3],
    rotation_z: f32,
    color: [f32; 3],
    part: MeshPart,
) {
    let signs = [
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];
    let (sin, cos) = rotation_z.sin_cos();
    let corners = signs.map(|sign| {
        let x = sign[0] * half[0];
        let y = sign[1] * half[1];
        [
            center[0] + x * cos - y * sin,
            center[1] + x * sin + y * cos,
            center[2] + sign[2] * half[2],
        ]
    });
    const FACES: [[usize; 3]; 12] = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
        [0, 1, 5],
        [0, 5, 4],
        [3, 7, 6],
        [3, 6, 2],
    ];
    for (face_index, face) in FACES.iter().enumerate() {
        let shade = match face_index / 2 {
            1 => 1.14,
            4 => 0.78,
            5 => 0.88,
            _ => 0.98,
        };
        let shaded = [
            (color[0] * shade).clamp(0.0, 1.0),
            (color[1] * shade).clamp(0.0, 1.0),
            (color[2] * shade).clamp(0.0, 1.0),
        ];
        append_part_triangle(
            triangles,
            [corners[face[0]], corners[face[1]], corners[face[2]]],
            shaded,
            center,
            part,
        );
    }
}

/// Append a receiver-detail box using the shared AK local coordinate frame.
fn append_weapon_box(
    triangles: &mut Vec<MeshTriangle>,
    center: [f32; 3],
    half: [f32; 3],
    color: [f32; 3],
) {
    append_weapon_box_part(triangles, center, half, 0.0, color, MeshPart::Receiver);
}


fn append_flashlight_box(
    triangles: &mut Vec<MeshTriangle>,
    center: [f32; 3],
    half: [f32; 3],
    color: [f32; 3],
) {
    let first_triangle = triangles.len();
    append_weapon_box(triangles, center, half, color);
    for triangle in &mut triangles[first_triangle..] {
        triangle.part = MeshPart::Flashlight;
    }
}

#[derive(Clone, Copy)]
struct WeaponTubeX {
    start_x: f32,
    end_x: f32,
    center_y: f32,
    center_z: f32,
    radius_y: f32,
    radius_z: f32,
    color: [f32; 3],
}

fn append_weapon_tube_x(triangles: &mut Vec<MeshTriangle>, tube: WeaponTubeX) {
    let WeaponTubeX {
        start_x,
        end_x,
        center_y,
        center_z,
        radius_y,
        radius_z,
        color,
    } = tube;
    const SIDES: usize = 8;
    let mut start = [[0.0_f32; 3]; SIDES];
    let mut end = [[0.0_f32; 3]; SIDES];
    for side in 0..SIDES {
        let angle = core::f32::consts::TAU * side as f32 / SIDES as f32;
        let y = angle.cos();
        let z = angle.sin();
        start[side] = [start_x, center_y + y * radius_y, center_z + z * radius_z];
        end[side] = [end_x, center_y + y * radius_y, center_z + z * radius_z];
    }
    let center = [(start_x + end_x) * 0.5, center_y, center_z];
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        append_part_triangle(
            triangles,
            [start[side], end[side], end[next]],
            color,
            center,
            MeshPart::Receiver,
        );
        append_part_triangle(
            triangles,
            [start[side], end[next], start[next]],
            color,
            center,
            MeshPart::Receiver,
        );
    }
    let start_inside = [start_x + 0.01, center_y, center_z];
    let end_inside = [end_x - 0.01, center_y, center_z];
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        append_part_triangle(
            triangles,
            [[start_x, center_y, center_z], start[next], start[side]],
            color,
            start_inside,
            MeshPart::Receiver,
        );
        append_part_triangle(
            triangles,
            [[end_x, center_y, center_z], end[side], end[next]],
            color,
            end_inside,
            MeshPart::Receiver,
        );
    }
}

fn append_flashlight_tube_x(triangles: &mut Vec<MeshTriangle>, tube: WeaponTubeX) {
    let first_triangle = triangles.len();
    append_weapon_tube_x(triangles, tube);
    for triangle in &mut triangles[first_triangle..] {
        triangle.part = MeshPart::Flashlight;
    }
}

fn append_ak102_detail_geometry(triangles: &mut Vec<MeshTriangle>) {
    const STEEL: [f32; 3] = [0.105, 0.120, 0.132];
    const DARK_STEEL: [f32; 3] = [0.045, 0.054, 0.061];
    const EDGE_STEEL: [f32; 3] = [0.175, 0.188, 0.196];
    const BLACK: [f32; 3] = [0.024, 0.028, 0.032];
    const POLYMER: [f32; 3] = [0.026, 0.030, 0.035];

    // Dust cover step and the raised top rail.
    append_weapon_box(
        triangles,
        [-0.18, 0.285, 0.0],
        [0.48, 0.035, 0.145],
        DARK_STEEL,
    );
    append_weapon_box(triangles, [-0.08, 0.335, 0.0], [0.42, 0.018, 0.105], STEEL);
    for rib in 0..9 {
        let x = -0.43 + rib as f32 * 0.085;
        append_weapon_box(
            triangles,
            [x, 0.361, 0.0],
            [0.018, 0.012, 0.112],
            EDGE_STEEL,
        );
    }

    // Rear tangent sight: two ears and a narrow central notch.
    append_weapon_box(
        triangles,
        [-0.56, 0.345, -0.105],
        [0.060, 0.105, 0.026],
        DARK_STEEL,
    );
    append_weapon_box(
        triangles,
        [-0.56, 0.345, 0.105],
        [0.060, 0.105, 0.026],
        DARK_STEEL,
    );
    append_weapon_box(triangles, [-0.56, 0.445, 0.0], [0.065, 0.018, 0.13], STEEL);
    append_weapon_box(triangles, [-0.56, 0.455, 0.0], [0.032, 0.008, 0.038], BLACK);

    // Gas tube and upper handguard retain the same axis as the original barrel.
    append_weapon_tube_x(
        triangles,
        WeaponTubeX {
            start_x: 0.40,
            end_x: 1.27,
            center_y: 0.335,
            center_z: 0.0,
            radius_y: 0.035,
            radius_z: 0.044,
            color: DARK_STEEL,
        },
    );
    append_weapon_box(triangles, [0.69, 0.185, 0.0], [0.42, 0.026, 0.128], POLYMER);
    for rib in 0..7 {
        let x = 0.38 + rib as f32 * 0.095;
        append_weapon_box(
            triangles,
            [x, 0.214, 0.0],
            [0.021, 0.012, 0.135],
            [0.052, 0.059, 0.066],
        );
    }

    // Front sight block and protective ears.
    append_weapon_box(
        triangles,
        [1.245, 0.335, 0.0],
        [0.085, 0.125, 0.092],
        DARK_STEEL,
    );
    append_weapon_box(
        triangles,
        [1.245, 0.465, -0.078],
        [0.030, 0.085, 0.024],
        STEEL,
    );
    append_weapon_box(
        triangles,
        [1.245, 0.465, 0.078],
        [0.030, 0.085, 0.024],
        STEEL,
    );
    append_weapon_box(
        triangles,
        [1.245, 0.545, 0.0],
        [0.018, 0.040, 0.018],
        EDGE_STEEL,
    );
    append_weapon_box(triangles, [1.245, 0.579, 0.0], [0.027, 0.009, 0.027], BLACK);

    // A distinct stepped muzzle brake with side ports and a dark bore.
    append_weapon_tube_x(
        triangles,
        WeaponTubeX {
            start_x: 2.13,
            end_x: 2.31,
            center_y: 0.235,
            center_z: 0.0,
            radius_y: 0.073,
            radius_z: 0.073,
            color: DARK_STEEL,
        },
    );
    append_weapon_tube_x(
        triangles,
        WeaponTubeX {
            start_x: 2.31,
            end_x: 2.39,
            center_y: 0.235,
            center_z: 0.0,
            radius_y: 0.061,
            radius_z: 0.061,
            color: EDGE_STEEL,
        },
    );
    append_weapon_tube_x(
        triangles,
        WeaponTubeX {
            start_x: 2.392,
            end_x: 2.397,
            center_y: 0.235,
            center_z: 0.0,
            radius_y: 0.038,
            radius_z: 0.038,
            color: BLACK,
        },
    );
    for side in [-1.0_f32, 1.0_f32] {
        append_weapon_box(
            triangles,
            [2.235, 0.245, side * 0.072],
            [0.052, 0.022, 0.008],
            BLACK,
        );
    }



    // Side-mounted tactical weapon light: clamp, matte tube, bezel and lens.
    append_flashlight_box(triangles, [0.79, 0.255, 0.176], [0.10, 0.032, 0.060], BLACK);
    append_flashlight_box(triangles, [0.93, 0.120, 0.185], [0.19, 0.052, 0.052], BLACK);
    append_flashlight_tube_x(
        triangles,
        WeaponTubeX {
            start_x: 0.99,
            end_x: 1.18,
            center_y: 0.12,
            center_z: 0.185,
            radius_y: 0.048,
            radius_z: 0.048,
            color: DARK_STEEL,
        },
    );
    append_flashlight_tube_x(
        triangles,
        WeaponTubeX {
            start_x: 1.18,
            end_x: 1.225,
            center_y: 0.12,
            center_z: 0.185,
            radius_y: 0.044,
            radius_z: 0.044,
            color: EDGE_STEEL,
        },
    );
    append_flashlight_tube_x(
        triangles,
        WeaponTubeX {
            start_x: 1.226,
            end_x: 1.230,
            center_y: 0.12,
            center_z: 0.185,
            radius_y: 0.031,
            radius_z: 0.031,
            color: [0.23, 0.26, 0.25],
        },
    );

    // Receiver pins, selector lever and safety markings add a readable side profile.
    for z in [-0.164_f32, 0.164_f32] {
        for (x, y, radius) in [
            (-0.39, 0.035, 0.028),
            (0.25, 0.018, 0.026),
            (-0.13, -0.12, 0.021),
        ] {
            append_weapon_tube_x(
                triangles,
                WeaponTubeX {
                    start_x: x - radius,
                    end_x: x + radius,
                    center_y: y,
                    center_z: z,
                    radius_y: radius * 0.42,
                    radius_z: radius * 0.42,
                    color: EDGE_STEEL,
                },
            );
        }
    }
    append_weapon_box(
        triangles,
        [-0.36, -0.015, -0.178],
        [0.085, 0.018, 0.012],
        STEEL,
    );
    append_weapon_box(
        triangles,
        [-0.32, -0.055, -0.185],
        [0.013, 0.060, 0.009],
        EDGE_STEEL,
    );
}

/// Two low-poly black-wolf paws built in the rifle's local space.
/// Rounded forearms and palms replace the block-shaped first pass; all digits
/// and claws are tapered segments, with no white outline or bright materials.
fn append_wolf_paws(triangles: &mut Vec<MeshTriangle>) {
    const FUR: [f32; 3] = [0.032, 0.036, 0.043];
    const FUR_LIGHT: [f32; 3] = [0.050, 0.055, 0.064];
    const FUR_DARK: [f32; 3] = [0.020, 0.023, 0.028];
    const CLAW: [f32; 3] = [0.082, 0.090, 0.102];
    const GRAPHITE_SLEEVE: [f32; 3] = [0.035, 0.041, 0.050];
    const GRAPHITE_MID: [f32; 3] = [0.046, 0.054, 0.065];
    const GRAPHITE_DARK: [f32; 3] = [0.020, 0.024, 0.030];
    const GRAPHITE_LIGHT: [f32; 3] = [0.062, 0.071, 0.084];

    let mut grip_paw = Vec::new();

    // Right forearm: graphite fabric over the forearm, ending in a
    // black-fur wrist and paw that closes around the AK pistol grip.
    append_tapered_segment(
        &mut grip_paw,
        [-0.98, -1.32, -0.16],
        [-0.72, -0.87, -0.22],
        0.180,
        0.148,
        GRAPHITE_SLEEVE,
    );
    append_ellipsoid(
        &mut grip_paw,
        [-0.87, -1.10, -0.19],
        [0.182, 0.245, 0.145],
        GRAPHITE_SLEEVE,
    );
    append_surface_patch(
        &mut grip_paw,
        [-0.94, -1.04, -0.326],
        [0.055, 0.090],
        GRAPHITE_DARK,
        [-0.87, -1.10, -0.19],
    );
    append_surface_patch(
        &mut grip_paw,
        [-0.82, -1.20, -0.326],
        [0.070, 0.050],
        GRAPHITE_MID,
        [-0.87, -1.10, -0.19],
    );
    append_surface_patch(
        &mut grip_paw,
        [-0.78, -0.98, -0.322],
        [0.045, 0.075],
        GRAPHITE_LIGHT,
        [-0.87, -1.10, -0.19],
    );
    append_surface_patch(
        &mut grip_paw,
        [-0.97, -1.24, -0.316],
        [0.040, 0.050],
        GRAPHITE_MID,
        [-0.87, -1.10, -0.19],
    );

    append_tapered_segment(
        &mut grip_paw,
        [-0.72, -0.87, -0.22],
        [-0.57, -0.62, -0.24],
        0.148,
        0.126,
        FUR,
    );
    append_ellipsoid(
        &mut grip_paw,
        [-0.78, -1.05, -0.20],
        [0.17, 0.23, 0.13],
        FUR_DARK,
    );
    append_ellipsoid(
        &mut grip_paw,
        [-0.36, -0.42, -0.30],
        [0.225, 0.170, 0.132],
        FUR_LIGHT,
    );
    // Four curved digits close around the pistol grip. Each digit has two
    // tapered phalanges and a dark pad at the contact surface.
    for digit in 0..4 {
        let x = -0.55 + digit as f32 * 0.092;
        let knuckle = [x, -0.38, -0.405];
        let middle = [x - 0.025, -0.48, -0.432];
        let tip = [x + 0.005, -0.58, -0.425];
        append_tapered_segment(&mut grip_paw, knuckle, middle, 0.047, 0.034, FUR);
        append_tapered_segment(&mut grip_paw, middle, tip, 0.034, 0.018, FUR_LIGHT);
        append_ellipsoid(
            &mut grip_paw,
            [tip[0], tip[1], tip[2] - 0.010],
            [0.022, 0.028, 0.012],
            FUR_DARK,
        );
    }
    append_tapered_segment(
        &mut grip_paw,
        [-0.59, -0.43, -0.39],
        [-0.43, -0.30, -0.425],
        0.075,
        0.052,
        FUR_LIGHT,
    );
    append_tapered_segment(
        &mut grip_paw,
        [-0.43, -0.30, -0.425],
        [-0.39, -0.25, -0.435],
        0.034,
        0.010,
        CLAW,
    );

    // Subtle graphite paw pads on the gripping palm and toe tips.
    append_ellipsoid(
        &mut grip_paw,
        [-0.34, -0.49, -0.432],
        [0.088, 0.050, 0.018],
        FUR_DARK,
    );
    for digit in 0..4 {
        let x = -0.50 + digit as f32 * 0.105;
        append_ellipsoid(
            &mut grip_paw,
            [x + 0.015, -0.715, -0.437],
            [0.021, 0.026, 0.012],
            FUR_DARK,
        );
    }
    for triangle in &mut grip_paw {
        triangle.part = MeshPart::GripPaw;
    }
    triangles.extend(grip_paw);

    let mut support_paw = Vec::new();

    // Left graphite forearm rises from the lower-left and supports the handguard.
    append_tapered_segment(
        &mut support_paw,
        [1.19, -1.30, -0.15],
        [1.03, -0.82, -0.19],
        0.180,
        0.148,
        GRAPHITE_SLEEVE,
    );
    append_ellipsoid(
        &mut support_paw,
        [1.12, -1.07, -0.19],
        [0.185, 0.245, 0.145],
        GRAPHITE_SLEEVE,
    );
    append_surface_patch(
        &mut support_paw,
        [1.08, -1.12, -0.326],
        [0.055, 0.085],
        GRAPHITE_DARK,
        [1.12, -1.07, -0.19],
    );
    append_surface_patch(
        &mut support_paw,
        [1.19, -0.98, -0.326],
        [0.060, 0.055],
        GRAPHITE_MID,
        [1.12, -1.07, -0.19],
    );
    append_surface_patch(
        &mut support_paw,
        [1.20, -1.20, -0.322],
        [0.042, 0.075],
        GRAPHITE_LIGHT,
        [1.12, -1.07, -0.19],
    );
    append_surface_patch(
        &mut support_paw,
        [1.02, -1.00, -0.316],
        [0.038, 0.050],
        GRAPHITE_MID,
        [1.12, -1.07, -0.19],
    );

    append_tapered_segment(
        &mut support_paw,
        [1.03, -0.82, -0.19],
        [0.88, -0.43, -0.23],
        0.148,
        0.126,
        FUR,
    );
    append_ellipsoid(
        &mut support_paw,
        [1.04, -1.02, -0.19],
        [0.17, 0.23, 0.13],
        FUR_DARK,
    );
    append_ellipsoid(
        &mut support_paw,
        [0.65, -0.22, -0.30],
        [0.245, 0.180, 0.135],
        FUR_LIGHT,
    );
    for digit in 0..4 {
        let x = 0.43 + digit as f32 * 0.128;
        let start = [x, -0.30, -0.410];
        let end = [x + 0.012, -0.060, -0.408];
        append_tapered_segment(&mut support_paw, start, end, 0.052, 0.034, FUR);
        append_tapered_segment(
            &mut support_paw,
            end,
            [end[0] + 0.018, end[1] + 0.058, end[2] - 0.010],
            0.029,
            0.010,
            CLAW,
        );
    }
    append_tapered_segment(
        &mut support_paw,
        [0.91, -0.23, -0.40],
        [0.81, -0.055, -0.432],
        0.072,
        0.050,
        FUR_LIGHT,
    );
    append_tapered_segment(
        &mut support_paw,
        [0.81, -0.055, -0.432],
        [0.77, -0.010, -0.442],
        0.032,
        0.010,
        CLAW,
    );
    append_ellipsoid(
        &mut support_paw,
        [0.65, -0.25, -0.435],
        [0.090, 0.048, 0.018],
        FUR_DARK,
    );
    for digit in 0..4 {
        let x = 0.43 + digit as f32 * 0.128;
        append_ellipsoid(
            &mut support_paw,
            [x + 0.012, -0.12, -0.438],
            [0.020, 0.025, 0.012],
            FUR_DARK,
        );
    }
    for triangle in &mut support_paw {
        triangle.part = MeshPart::SupportPaw;
    }
    triangles.extend(support_paw);
}

/// Apply a compact AK-102-style profile and matte-black finish to the imported
/// AK pattern receiver, bolt and magazine before procedural details are attached.
#[cfg(test)]
fn convert_ak102_point(point: &mut [f32; 3]) {
    if point[0] > 0.72 {
        point[0] = 0.72 + (point[0] - 0.72) * 0.76;
    } else if point[0] < -0.62 {
        point[0] = -0.62 + (point[0] + 0.62) * 0.82;
    }
}

/// Apply the compact AK-102 profile to both imported geometry and its muzzle
/// socket, so effects stay attached to the same barrel tip as the rendered mesh.
#[cfg(test)]
fn convert_imported_ak_to_ak102(triangles: &mut [MeshTriangle], muzzle_socket: &mut [f32; 3]) {
    convert_ak102_point(muzzle_socket);
    for triangle in triangles {
        for point in &mut triangle.points {
            convert_ak102_point(point);
        }
        let luminance = triangle.base_color[0] * 0.25
            + triangle.base_color[1] * 0.55
            + triangle.base_color[2] * 0.20;
        let graphite = (0.035 + luminance * 0.15).clamp(0.035, 0.13);
        triangle.base_color = [graphite * 0.72, graphite * 0.84, graphite];
    }
}

/// Read and hierarchically transform the embedded GLB, then attach the wolf paws.

/// Build a self-contained AK-102-style viewmodel from original low-poly primitives.
/// Local +X points from stock to muzzle, +Y is up, and +Z is weapon width.
fn build_ak102_mesh() -> Result<ViewmodelMesh, ViewmodelError> {
    const RECEIVER: [f32; 3] = [0.066, 0.076, 0.083];
    const UPPER_STEEL: [f32; 3] = [0.105, 0.119, 0.130];
    const POLYMER: [f32; 3] = [0.026, 0.030, 0.035];
    const DARK: [f32; 3] = [0.038, 0.045, 0.052];
    const MAGAZINE: [f32; 3] = [0.031, 0.037, 0.043];
    const BOLT: [f32; 3] = [0.112, 0.125, 0.135];

    let mut triangles = Vec::with_capacity(2_600);

    // Forged lower receiver and raised dust-cover shoulder. Overlapping
    // primitives are deliberate: each component has a stable, readable silhouette.
    append_weapon_box_part(
        &mut triangles, [-0.08, 0.055, 0.0], [0.69, 0.165, 0.155],
        0.0, RECEIVER, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-0.10, 0.235, 0.0], [0.57, 0.070, 0.142],
        0.0, UPPER_STEEL, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [0.54, 0.125, 0.0], [0.31, 0.102, 0.145],
        0.0, RECEIVER, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-0.66, 0.105, 0.0], [0.23, 0.155, 0.142],
        0.0, RECEIVER, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-0.10, -0.105, 0.0], [0.45, 0.052, 0.132],
        0.0, DARK, MeshPart::Receiver,
    );

    // Barrel sits on the receiver axis and terminates exactly at the muzzle socket.
    append_weapon_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 0.70, end_x: 2.13, center_y: 0.235, center_z: 0.0,
            radius_y: 0.039, radius_z: 0.039, color: UPPER_STEEL,
        },
    );

    // Pistol grip, stippled side panels and a guarded trigger opening.
    append_weapon_box_part(
        &mut triangles, [-0.405, -0.315, 0.0], [0.118, 0.225, 0.108],
        -0.22, POLYMER, MeshPart::Receiver,
    );
    for side in [-1.0_f32, 1.0_f32] {
        append_weapon_box_part(
            &mut triangles, [-0.405, -0.325, side * 0.111], [0.078, 0.145, 0.009],
            -0.22, DARK, MeshPart::Receiver,
        );
    }
    append_weapon_box_part(
        &mut triangles, [-0.235, -0.205, -0.133], [0.145, 0.018, 0.010],
        0.0, DARK, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-0.105, -0.285, -0.133], [0.018, 0.082, 0.010],
        0.0, DARK, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-0.365, -0.365, -0.133], [0.018, 0.082, 0.010],
        0.0, DARK, MeshPart::Receiver,
    );

    // Continuous stock tang, adjustable polymer stock and butt pad.
    append_weapon_box_part(
        &mut triangles, [-0.98, -0.025, 0.0], [0.33, 0.072, 0.080],
        0.12, DARK, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-1.33, -0.115, 0.0], [0.23, 0.132, 0.132],
        0.0, POLYMER, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-1.575, -0.115, 0.0], [0.045, 0.158, 0.142],
        0.0, DARK, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-1.33, 0.032, 0.0], [0.14, 0.025, 0.105],
        0.0, POLYMER, MeshPart::Receiver,
    );

    // Curved 30-round polymer magazine: three overlapping sections form a
    // shallow rearward curve while remaining one independently animated part.
    append_weapon_box_part(
        &mut triangles, [0.040, -0.365, 0.0], [0.184, 0.112, 0.126],
        -0.015, MAGAZINE, MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles, [0.005, -0.555, 0.0], [0.169, 0.122, 0.116],
        -0.105, POLYMER, MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles, [-0.050, -0.735, 0.0], [0.145, 0.052, 0.109],
        -0.105, DARK, MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles, [0.045, -0.255, 0.0], [0.155, 0.026, 0.118],
        0.0, UPPER_STEEL, MeshPart::Magazine,
    );

    // Separate bolt carrier and left-side charging handle for reload/fire animation.
    append_weapon_box_part(
        &mut triangles, [-0.145, 0.305, 0.0], [0.315, 0.026, 0.091],
        0.0, BOLT, MeshPart::Bolt,
    );
    append_weapon_box_part(
        &mut triangles, [-0.405, 0.292, -0.150], [0.070, 0.035, 0.050],
        0.0, UPPER_STEEL, MeshPart::Bolt,
    );
    append_weapon_box_part(
        &mut triangles, [-0.405, 0.292, -0.196], [0.035, 0.028, 0.026],
        0.0, DARK, MeshPart::Bolt,
    );

    append_ak102_detail_geometry(&mut triangles);
    append_wolf_paws(&mut triangles);
    Ok(ViewmodelMesh {
        triangles,
        muzzle_socket: [2.397, 0.235, 0.0],
    })
}

/// Build the Saiga-12 as a separate shotgun silhouette rather than deforming
/// the AK receiver. It shares only the operator's hand rig and local-axis contract.
fn build_saiga12_mesh() -> Result<ViewmodelMesh, ViewmodelError> {
    const RECEIVER: [f32; 3] = [0.075, 0.085, 0.094];
    const STEEL: [f32; 3] = [0.125, 0.139, 0.150];
    const POLYMER: [f32; 3] = [0.026, 0.031, 0.037];
    const DARK: [f32; 3] = [0.039, 0.046, 0.052];
    const MAGAZINE: [f32; 3] = [0.030, 0.037, 0.044];

    let mut triangles = Vec::with_capacity(2_600);

    // Wider shotgun receiver and raised cover.
    append_weapon_box_part(
        &mut triangles, [-0.08, 0.075, 0.0], [0.73, 0.190, 0.174],
        0.0, RECEIVER, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-0.12, 0.292, 0.0], [0.58, 0.074, 0.156],
        0.0, STEEL, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [0.58, 0.105, 0.0], [0.33, 0.135, 0.170],
        0.0, RECEIVER, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-0.67, 0.105, 0.0], [0.22, 0.165, 0.150],
        0.0, RECEIVER, MeshPart::Receiver,
    );

    // Saiga's visibly heavier barrel and short gas block.
    append_weapon_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 0.92, end_x: 2.32, center_y: 0.205, center_z: 0.0,
            radius_y: 0.080, radius_z: 0.080, color: STEEL,
        },
    );
    append_weapon_box_part(
        &mut triangles, [1.20, 0.205, 0.0], [0.12, 0.125, 0.108],
        0.0, DARK, MeshPart::Receiver,
    );
    append_weapon_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 2.31, end_x: 2.47, center_y: 0.205, center_z: 0.0,
            radius_y: 0.098, radius_z: 0.098, color: DARK,
        },
    );

    // Long AK-pattern furniture adapted for a 12-gauge fore-end.
    append_weapon_box_part(
        &mut triangles, [0.70, 0.135, 0.0], [0.48, 0.125, 0.182],
        0.0, POLYMER, MeshPart::Receiver,
    );
    for rib in 0..8 {
        let x = 0.36 + rib as f32 * 0.095;
        append_weapon_box_part(
            &mut triangles, [x, 0.270, 0.0], [0.020, 0.012, 0.174],
            0.0, STEEL, MeshPart::Receiver,
        );
    }
    append_weapon_box_part(
        &mut triangles, [1.38, 0.345, 0.0], [0.075, 0.105, 0.095],
        0.0, DARK, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [1.38, 0.455, 0.0], [0.018, 0.038, 0.018],
        0.0, STEEL, MeshPart::Receiver,
    );

    // Distinct straight 8-round detachable magazine.
    append_weapon_box_part(
        &mut triangles, [0.025, -0.405, 0.0], [0.184, 0.245, 0.145],
        0.0, MAGAZINE, MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles, [0.025, -0.665, 0.0], [0.174, 0.035, 0.140],
        0.0, DARK, MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles, [0.025, -0.150, 0.0], [0.160, 0.025, 0.132],
        0.0, STEEL, MeshPart::Magazine,
    );

    // Oversized bolt carrier and side charging handle.
    append_weapon_box_part(
        &mut triangles, [-0.135, 0.342, 0.0], [0.335, 0.030, 0.105],
        0.0, STEEL, MeshPart::Bolt,
    );
    append_weapon_box_part(
        &mut triangles, [-0.405, 0.326, -0.170], [0.075, 0.040, 0.054],
        0.0, STEEL, MeshPart::Bolt,
    );

    // Shared grip, stock and compact weapon light. All attach to the same
    // receiver axis and move with the same bodycam transform as both paws.
    append_weapon_box_part(
        &mut triangles, [-0.405, -0.315, 0.0], [0.118, 0.225, 0.108],
        -0.22, POLYMER, MeshPart::Receiver,
    );
    for side in [-1.0_f32, 1.0_f32] {
        append_weapon_box_part(
            &mut triangles, [-0.405, -0.325, side * 0.111], [0.078, 0.145, 0.009],
            -0.22, DARK, MeshPart::Receiver,
        );
    }
    append_weapon_box_part(
        &mut triangles, [-0.98, -0.025, 0.0], [0.33, 0.072, 0.080],
        0.12, DARK, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-1.33, -0.115, 0.0], [0.23, 0.132, 0.132],
        0.0, POLYMER, MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles, [-1.575, -0.115, 0.0], [0.045, 0.158, 0.142],
        0.0, DARK, MeshPart::Receiver,
    );

    append_flashlight_box(
        &mut triangles, [0.88, 0.105, 0.190], [0.11, 0.032, 0.060],
        [0.024, 0.029, 0.034],
    );
    append_flashlight_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 0.98, end_x: 1.22, center_y: 0.105, center_z: 0.205,
            radius_y: 0.047, radius_z: 0.047, color: DARK,
        },
    );
    append_flashlight_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 1.22, end_x: 1.26, center_y: 0.105, center_z: 0.205,
            radius_y: 0.040, radius_z: 0.040, color: STEEL,
        },
    );

    append_wolf_paws(&mut triangles);
    Ok(ViewmodelMesh {
        triangles,
        muzzle_socket: [2.47, 0.205, 0.0],
    })
}

#[cfg(test)]
fn parse_glb(bytes: &[u8]) -> Result<ViewmodelMesh, ViewmodelError> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|_| ViewmodelError::InvalidGlb)?;
    let blob = gltf.blob.as_deref().ok_or(ViewmodelError::MissingGlbBlob)?;
    let mut triangles = Vec::new();
    let mut muzzle_socket = None;
    let mut seen_parts = [false; 3];
    let mut visited_nodes = HashSet::new();
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    for scene in gltf.document.scenes() {
        for root in scene.nodes() {
            visit_glb_node(
                root,
                identity,
                blob,
                &mut triangles,
                &mut muzzle_socket,
                &mut seen_parts,
                &mut visited_nodes,
            )?;
        }
    }

    if triangles.is_empty() || seen_parts.iter().any(|seen| !seen) {
        return Err(ViewmodelError::InvalidGlbMesh);
    }
    let mut muzzle_socket = muzzle_socket.ok_or(ViewmodelError::InvalidGlbMesh)?;
    if muzzle_socket.iter().any(|value| !value.is_finite()) {
        return Err(ViewmodelError::InvalidGlbMesh);
    }

    convert_imported_ak_to_ak102(&mut triangles, &mut muzzle_socket);
    append_ak102_detail_geometry(&mut triangles);
    append_wolf_paws(&mut triangles);
    Ok(ViewmodelMesh {
        triangles,
        muzzle_socket,
    })
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(value: [f32; 3]) -> [f32; 3] {
    let length = (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt();
    if length <= f32::EPSILON || !length.is_finite() {
        [0.0, 0.0, 1.0]
    } else {
        [value[0] / length, value[1] / length, value[2] / length]
    }
}

fn shade_triangle(points: [[f32; 3]; 3], base: [f32; 3]) -> [f32; 3] {
    let edge_a = [
        points[1][0] - points[0][0],
        points[1][1] - points[0][1],
        points[1][2] - points[0][2],
    ];
    let edge_b = [
        points[2][0] - points[0][0],
        points[2][1] - points[0][1],
        points[2][2] - points[0][2],
    ];
    let normal = normalize(cross(edge_a, edge_b));
    let light = normalize([-0.38, 0.72, -0.58]);
    // Back faces are culled, so diffuse light never needs abs(dot(normal, light)).
    let diffuse = (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2]).max(0.0);
    let intensity = 0.40 + diffuse * 0.60;
    [
        (base[0] * intensity * 1.16 + 0.010).clamp(0.0, 1.0),
        (base[1] * intensity * 1.16 + 0.011).clamp(0.0, 1.0),
        (base[2] * intensity * 1.16 + 0.013).clamp(0.0, 1.0),
    ]
}

fn is_front_facing(points: [[f32; 3]; 3]) -> bool {
    let edge_a = [
        points[1][0] - points[0][0],
        points[1][1] - points[0][1],
        points[1][2] - points[0][2],
    ];
    let edge_b = [
        points[2][0] - points[0][0],
        points[2][1] - points[0][1],
        points[2][2] - points[0][2],
    ];
    let normal = cross(edge_a, edge_b);
    // The side-on viewmodel camera looks from negative Z along the model's XY plane.
    normal[2] < -1.0e-7
}

#[cfg(test)]
fn is_paw_part(part: MeshPart) -> bool {
    matches!(
        part,
        MeshPart::Paws | MeshPart::GripPaw | MeshPart::SupportPaw
    )
}

#[inline]
fn smooth_reload_edge(start: f32, end: f32, progress: f32) -> f32 {
    let value = ((progress - start) / (end - start).max(0.000_1)).clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

/// Animate the support paw through magazine handling and the final charging-handle
/// reach. The firing/grip paw remains planted on the pistol grip throughout.
fn animate_support_paw(mut point: [f32; 3], progress: f32) -> [f32; 3] {
    let progress = progress.clamp(0.0, 1.0);
    let magazine_reach =
        smooth_reload_edge(0.04, 0.20, progress) * (1.0 - smooth_reload_edge(0.53, 0.70, progress));
    let bolt_reach =
        smooth_reload_edge(0.70, 0.80, progress) * (1.0 - smooth_reload_edge(0.87, 0.97, progress));

    // The wrist rolls inward as the paw leaves the handguard, seats the new
    // magazine, then briefly reaches the charging handle before returning.
    let angle = -0.34 * magazine_reach + 0.22 * bolt_reach;
    let (sine, cosine) = angle.sin_cos();
    let pivot_x = 0.92;
    let pivot_y = -0.44;
    let relative_x = point[0] - pivot_x;
    let relative_y = point[1] - pivot_y;
    point[0] = pivot_x + relative_x * cosine
        - relative_y * sine
        - 0.67 * magazine_reach
        - 0.98 * bolt_reach;
    point[1] = pivot_y + relative_x * sine + relative_y * cosine - 0.24 * magazine_reach
        + 0.43 * bolt_reach;
    point[2] += -0.055 * magazine_reach + 0.025 * bolt_reach;
    point
}

fn animate_magazine(mut point: [f32; 3], progress: f32) -> [f32; 3] {
    let progress = progress.clamp(0.0, 1.0);
    let (drop, angle) = if progress < 0.28 {
        let phase = progress / 0.28;
        (0.24 * phase, -0.13 * phase)
    } else if progress < 0.50 {
        (0.24, -0.13)
    } else if progress < 0.70 {
        let phase = (progress - 0.50) / 0.20;
        (0.24 * (1.0 - phase), -0.13 * (1.0 - phase))
    } else {
        (0.0, 0.0)
    };

    // Rock the magazine out of the magwell, lower it, then seat it again.
    let center_x = 0.02;
    let center_y = -0.29;
    let relative_x = point[0] - center_x;
    let relative_y = point[1] - center_y;
    let cosine = angle.cos();
    let sine = angle.sin();
    point[0] = center_x + relative_x * cosine - relative_y * sine;
    point[1] = center_y + relative_x * sine + relative_y * cosine - drop;
    point
}

fn animate_charging_handle(mut point: [f32; 3], progress: f32) -> [f32; 3] {
    let progress = progress.clamp(0.0, 1.0);
    #[allow(clippy::manual_range_contains)]
    let travel = if progress < 0.72 || progress >= 0.98 {
        0.0
    } else if progress < 0.84 {
        let phase = (progress - 0.72) / 0.12;
        let eased = phase * phase * (3.0 - 2.0 * phase);
        -0.14 * eased
    } else if progress < 0.90 {
        -0.14
    } else {
        let phase = (progress - 0.90) / 0.08;
        let eased = phase * phase * (3.0 - 2.0 * phase);
        -0.14 * (1.0 - eased)
    };

    // The handle travels rearward (negative model X), stays briefly under
    // spring tension, then snaps forward as the bolt returns to battery.
    point[0] += travel;
    point
}

fn animate_firing_bolt(mut point: [f32; 3], remaining: f32) -> [f32; 3] {
    // A 50 ms return cycle: maximum rearward travel happens halfway through.
    // remaining is 1.0 at the shot and decays to zero in the Rust simulation.
    let phase = remaining.clamp(0.0, 1.0);
    let travel = (core::f32::consts::PI * phase).sin().max(0.0) * 0.17;
    point[0] -= travel;
    point
}

fn transform_vertex(
    point: [f32; 3],
    width: f32,
    height: f32,
    pose: ViewmodelPose,
) -> (ScreenVertex, f32) {
    let recoil = pose.recoil.clamp(0.0, 1.0);
    let bob_x = pose.bob_phase.sin() * 0.018;
    let bob_y = pose.bob_phase.cos() * 0.014;
    let sway_roll = pose.camera_yaw_sway.clamp(-0.4, 0.4) * 0.08;
    let reload_roll = (core::f32::consts::PI * pose.reload_progress.clamp(0.0, 1.0)).sin() * 0.11;
    let pitch_kick = recoil * 0.075;
    let pitch_lift = pose.camera_pitch.clamp(-1.35, 1.35) * 0.12;

    // glTF/OBJ side view: +X is the muzzle, +Y is up, and Z is depth.
    // Use orthogonal screen axes; Z must not shear the rifle sideways and X
    // must not tilt its barrel. The mirrored horizontal axis puts the muzzle
    // toward the reticle and the stock at the lower-right.
    // Keep the rifle and both paws as one physically held silhouette. On a
    // portrait screen the stock sits toward the lower-right while the muzzle
    // converges on the centre aiming lane. Landscape uses a tighter horizontal
    // composition so the weapon does not drift toward the right edge.
    let viewmodel_scale = 1.05;
    let local_x = -point[0] * 0.62 * viewmodel_scale;
    let local_y = point[1] * 0.66 * viewmodel_scale;

    // T * R * S in the screen plane: roll is applied after local scale.
    let roll = sway_roll + reload_roll + pitch_kick;
    let (roll_sin, roll_cos) = roll.sin_cos();
    let rotated_x = local_x * roll_cos - local_y * roll_sin;
    let rotated_y = local_x * roll_sin + local_y * roll_cos;

    // Camera looks along model +Z from the near side (-Z).
    let view_depth = (4.6 + point[2] * 0.78 + recoil * 0.12).max(VIEWMODEL_NEAR_PLANE);
    let focal_length = width.min(height) * 0.90;
    let perspective = focal_length / view_depth;
    let is_landscape = width > height * 1.15;
    let center_x = width * if is_landscape { 0.69 } else { 0.775 };
    let center_y = height * if is_landscape { 0.24 } else { 0.195 };
    let recoil_x = -recoil * width * 0.014;
    let recoil_y = recoil * height * 0.016;

    // OpenGL's perspective depth convention: near maps to 0, far maps to 1.
    let depth = (VIEWMODEL_FAR_PLANE / (VIEWMODEL_FAR_PLANE - VIEWMODEL_NEAR_PLANE))
        * (1.0 - VIEWMODEL_NEAR_PLANE / view_depth);

    (
        ScreenVertex {
            x: center_x + rotated_x * perspective + bob_x * width + recoil_x,
            y: center_y + rotated_y * perspective + pitch_lift * height + bob_y * height + recoil_y,
            depth: depth.clamp(0.0, 1.0),
        },
        view_depth,
    )
}

/// Number of triangles in the original procedural AK-102 mesh and wolf paws.
pub fn ak47_viewmodel_triangle_count() -> Result<usize, ViewmodelError> {
    Ok(ak47_mesh()?.triangles.len())
}

pub fn saiga12_viewmodel_triangle_count() -> Result<usize, ViewmodelError> {
    Ok(saiga12_mesh()?.triangles.len())
}

pub fn fps_viewmodel_triangle_count() -> Result<usize, ViewmodelError> {
    Ok(ak47_viewmodel_triangle_count()?.max(saiga12_viewmodel_triangle_count()?))
}

/// Project the procedural AK-102 and attached wolf paws into a depth-tested screen-space mesh.
///
/// Each triangle occupies twelve floats: (x, y, depth) for three vertices,
/// followed by RGB. The final three floats contain the muzzle socket and flash.
pub fn render_ak47_viewmodel(
    width: f32,
    height: f32,
    pose: ViewmodelPose,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(ViewmodelError::InvalidViewport);
    }
    if !pose.recoil.is_finite()
        || !pose.bob_phase.is_finite()
        || !pose.camera_pitch.is_finite()
        || !pose.camera_yaw_sway.is_finite()
        || !pose.reload_progress.is_finite()
        || !pose.bolt_cycle.is_finite()
        || !pose.muzzle_flash.is_finite()
    {
        return Err(ViewmodelError::NonFinitePose);
    }

    let mesh = ak47_mesh()?;
    let max_triangle_floats = mesh
        .triangles
        .len()
        .checked_mul(FLOATS_PER_TRIANGLE)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    let required = max_triangle_floats
        .checked_add(VIEWMODEL_METADATA_FLOATS)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    if output.len() < required {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }

    let mut projected = Vec::with_capacity(mesh.triangles.len());
    for triangle in &mesh.triangles {
        let mut points = triangle.points;
        match triangle.part {
            MeshPart::Magazine => {
                for point in &mut points {
                    *point = animate_magazine(*point, pose.reload_progress);
                }
            }
            MeshPart::Bolt => {
                for point in &mut points {
                    *point = animate_charging_handle(*point, pose.reload_progress);
                    *point = animate_firing_bolt(*point, pose.bolt_cycle);
                }
            }
            MeshPart::Receiver | MeshPart::Paws | MeshPart::GripPaw | MeshPart::Flashlight => {}
            MeshPart::SupportPaw => {
                for point in &mut points {
                    *point = animate_support_paw(*point, pose.reload_progress);
                }
            }
        }

        // Cull triangles facing away from the viewmodel camera before projection.
        if !is_front_facing(points) {
            projected.push(ProjectedTriangle {
                vertices: [ScreenVertex::default(); 3],
                color: [0.0; 3],
                depth: VIEWMODEL_FAR_PLANE,
            });
            continue;
        }
        let (a, depth_a) = transform_vertex(points[0], width, height, pose);
        let (mut b, depth_b) = transform_vertex(points[1], width, height, pose);
        let (mut c, depth_c) = transform_vertex(points[2], width, height, pose);
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if !area.is_finite() || area.abs() < 0.1 {
            projected.push(ProjectedTriangle {
                vertices: [ScreenVertex::default(); 3],
                color: [0.0; 3],
                depth: VIEWMODEL_FAR_PLANE,
            });
            continue;
        }
        // The mirrored +X forward axis reverses projected winding. Normalize
        // surviving faces to CCW so GL_BACK / GL_CCW is deterministic.
        if area < 0.0 {
            core::mem::swap(&mut b, &mut c);
        }

        let depth = (depth_a + depth_b + depth_c) / 3.0;
        let color = shade_triangle(points, triangle.base_color);
        projected.push(ProjectedTriangle {
            vertices: [a, b, c],
            color,
            depth,
        });
    }

    // Preserve a stable back-to-front order for the ShapeRenderer fallback;
    // the primary Mesh path also performs per-fragment hardware depth testing.
    projected.sort_by(|a, b| b.depth.total_cmp(&a.depth));

    for (index, triangle) in projected.iter().enumerate() {
        let base = index * FLOATS_PER_TRIANGLE;
        for (corner, vertex) in triangle.vertices.iter().enumerate() {
            let offset = base + corner * 3;
            output[offset] = vertex.x;
            output[offset + 1] = vertex.y;
            output[offset + 2] = vertex.depth;
        }
        output[base + 9] = triangle.color[0];
        output[base + 10] = triangle.color[1];
        output[base + 11] = triangle.color[2];
    }

    let (muzzle, _) = transform_vertex(mesh.muzzle_socket, width, height, pose);
    let metadata = mesh.triangles.len() * FLOATS_PER_TRIANGLE;
    output[metadata] = muzzle.x;
    output[metadata + 1] = muzzle.y;
    output[metadata + 2] = pose.muzzle_flash.clamp(0.0, 1.0);

    Ok(mesh.triangles.len())
}

/// Build the animated AK and wolf-paw mesh in model space for hardware projection.
///
/// Each output vertex is position(3), flat normal(3), UV(2), RGBA(4).
/// Camera pose, perspective and screen placement are deliberately left to the
/// GPU matrix pipeline; the magazine and charging group remain Rust-animated.
pub const GPU_VIEWMODEL_VERTEX_STRIDE: usize = 12;
/// Three model-space coordinates appended after the GPU vertex stream: muzzle socket XYZ.
pub const GPU_VIEWMODEL_METADATA_FLOATS: usize = 3;

pub fn render_ak47_viewmodel_gpu(
    pose: ViewmodelPose,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    render_mesh_viewmodel_gpu(ak47_mesh()?, pose, output)
}

pub fn render_saiga12_viewmodel_gpu(
    pose: ViewmodelPose,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    render_mesh_viewmodel_gpu(saiga12_mesh()?, pose, output)
}

fn render_mesh_viewmodel_gpu(
    mesh: &ViewmodelMesh,
    pose: ViewmodelPose,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    if !pose.recoil.is_finite()
        || !pose.bob_phase.is_finite()
        || !pose.camera_pitch.is_finite()
        || !pose.camera_yaw_sway.is_finite()
        || !pose.reload_progress.is_finite()
        || !pose.bolt_cycle.is_finite()
        || !pose.muzzle_flash.is_finite()
    {
        return Err(ViewmodelError::NonFinitePose);
    }

    let required = mesh
        .triangles
        .len()
        .checked_mul(3)
        .and_then(|count| count.checked_mul(GPU_VIEWMODEL_VERTEX_STRIDE))
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    let required_with_metadata = required
        .checked_add(GPU_VIEWMODEL_METADATA_FLOATS)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    if output.len() < required_with_metadata {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }
    output.fill(0.0);

    for (triangle_index, triangle) in mesh.triangles.iter().enumerate() {
        let mut points = triangle.points;
        match triangle.part {
            MeshPart::Magazine => {
                for point in &mut points {
                    *point = animate_magazine(*point, pose.reload_progress);
                }
            }
            MeshPart::Bolt => {
                for point in &mut points {
                    *point = animate_charging_handle(*point, pose.reload_progress);
                    *point = animate_firing_bolt(*point, pose.bolt_cycle);
                }
            }
            MeshPart::Receiver | MeshPart::Paws | MeshPart::GripPaw | MeshPart::Flashlight => {}
            MeshPart::SupportPaw => {
                for point in &mut points {
                    *point = animate_support_paw(*point, pose.reload_progress);
                }
            }
        }

        let edge_a = [
            points[1][0] - points[0][0],
            points[1][1] - points[0][1],
            points[1][2] - points[0][2],
        ];
        let edge_b = [
            points[2][0] - points[0][0],
            points[2][1] - points[0][1],
            points[2][2] - points[0][2],
        ];
        let normal = normalize(cross(edge_a, edge_b));
        let base = triangle_index * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
        for (corner, point) in points.iter().enumerate() {
            let offset = base + corner * GPU_VIEWMODEL_VERTEX_STRIDE;
            output[offset..offset + 3].copy_from_slice(point);
            output[offset + 3..offset + 6].copy_from_slice(&normal);
            output[offset + 6] = 0.0;
            output[offset + 7] = 0.0;
            output[offset + 8] = triangle.base_color[0];
            output[offset + 9] = triangle.base_color[1];
            output[offset + 10] = triangle.base_color[2];
            output[offset + 11] = 1.0;
        }
    }

    // Muzzle socket metadata always occupies the last three floats, even when
    // the other weapon needs a larger shared GPU buffer.
    let metadata = output.len() - GPU_VIEWMODEL_METADATA_FLOATS;
    output[metadata..].copy_from_slice(&mesh.muzzle_socket);
    Ok(mesh.triangles.len())
}

/// Create the FPS camera pose from the authoritative player snapshot.
pub fn camera_pose_from_fps(
    position: [f32; 3],
    yaw: f32,
    pitch: f32,
) -> Result<CameraPose, crate::camera::CameraError> {
    CameraPose::new(
        Vec3::new(position[0], position[1], position[2]),
        yaw,
        pitch,
        1.52,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_viewmodel_exports_model_space_geometry_with_attached_dark_wolf_paws() {
        let triangle_count = ak47_viewmodel_triangle_count().unwrap();
        let mut output = vec![
            0.0_f32;
            triangle_count * 3 * GPU_VIEWMODEL_VERTEX_STRIDE
                + GPU_VIEWMODEL_METADATA_FLOATS
        ];
        let written = render_ak47_viewmodel_gpu(ViewmodelPose::default(), &mut output).unwrap();
        assert_eq!(written, triangle_count);
        let vertex_floats = written * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
        assert_eq!(output.len(), vertex_floats + GPU_VIEWMODEL_METADATA_FLOATS);
        assert!(output.iter().all(|value| value.is_finite()));
        let muzzle_socket = ak47_mesh().unwrap().muzzle_socket;
        for axis in 0..3 {
            assert!((output[vertex_floats + axis] - muzzle_socket[axis]).abs() < 1.0e-6);
        }

        let vertices = output
            .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
            .collect::<Vec<_>>();
        assert!(vertices.len() > 2_100);
        let paw_vertex_count = vertices
            .iter()
            .filter(|vertex| vertex[8] <= 0.06 && vertex[9] <= 0.065 && vertex[10] <= 0.075)
            .count();
        assert!(
            paw_vertex_count >= 600,
            "black wolf paws must be part of the uploaded mesh"
        );

        // GPU payload stays in weapon-local units, not screen pixels or clip space.
        let min_x = vertices
            .iter()
            .map(|vertex| vertex[0])
            .fold(f32::INFINITY, f32::min);
        let max_x = vertices
            .iter()
            .map(|vertex| vertex[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let min_y = vertices
            .iter()
            .map(|vertex| vertex[1])
            .fold(f32::INFINITY, f32::min);
        assert!(max_x - min_x < 8.0 && max_x - min_x > 2.0);
        assert!(min_y > -3.0 && min_y < -0.5);
    }

    #[test]
    fn selected_weapon_meshes_share_positive_x_muzzle_forward_axis() {
        assert_eq!(VIEWMODEL_FORWARD_AXIS, [1.0, 0.0, 0.0]);
        let ak = ak47_mesh().unwrap();
        let saiga = saiga12_mesh().unwrap();
        assert!(ak.muzzle_socket[0] > 0.0);
        assert!(saiga.muzzle_socket[0] > 0.0);
    }

    #[test]
    fn weapon_and_attached_paws_use_a_right_handed_local_basis() {
        let camera_right = cross(VIEWMODEL_FORWARD_AXIS, VIEWMODEL_UP_AXIS);
        assert_eq!(camera_right, VIEWMODEL_WIDTH_AXIS);

        let determinant = camera_right[0] * VIEWMODEL_WIDTH_AXIS[0]
            + camera_right[1] * VIEWMODEL_WIDTH_AXIS[1]
            + camera_right[2] * VIEWMODEL_WIDTH_AXIS[2];
        assert!(
            determinant > 0.999,
            "local forward/up/width axes must not contain a mirrored basis"
        );
    }

    #[test]
    fn ak_and_saiga_viewmodels_fit_the_android_triangle_budget() {
        let ak_count = ak47_viewmodel_triangle_count().unwrap();
        let saiga_count = saiga12_viewmodel_triangle_count().unwrap();
        let bridge_count = fps_viewmodel_triangle_count().unwrap();

        assert!(
            ak_count > 0 && ak_count <= MAX_VIEWMODEL_TRIANGLES,
            "AK-102 viewmodel has {ak_count} triangles; Android budget is {MAX_VIEWMODEL_TRIANGLES}"
        );
        assert!(
            saiga_count > 0 && saiga_count <= MAX_VIEWMODEL_TRIANGLES,
            "Saiga-12 viewmodel has {saiga_count} triangles; Android budget is {MAX_VIEWMODEL_TRIANGLES}"
        );
        assert_eq!(bridge_count, ak_count.max(saiga_count));
    }

    #[test]
    fn embedded_ak_loads_and_procedural_wolf_paws_are_dark() {
        let mesh = ak47_mesh().unwrap();
        assert!(mesh.triangles.len() > 700);
        assert!(
            mesh.triangles.len() < 4_000,
            "AK-102 and both wolf paws must stay within the 4,000-triangle mobile viewmodel budget; got {}",
            mesh.triangles.len()
        );
        assert!(
            mesh.triangles
                .iter()
                .all(|triangle| triangle.part != MeshPart::Paws),
            "temporary paw helper tags must be converted to the independent grip/support groups"
        );
        assert!(mesh
            .muzzle_socket
            .iter()
            .all(|coordinate| coordinate.is_finite()));
        for (part, minimum) in [
            (MeshPart::Magazine, 10),
            (MeshPart::Bolt, 12),
            (MeshPart::GripPaw, 200),
            (MeshPart::SupportPaw, 200),
            (MeshPart::Flashlight, 36),
        ] {
            assert!(
                mesh.triangles
                    .iter()
                    .filter(|triangle| triangle.part == part)
                    .count()
                    >= minimum
            );
        }
        let paw_colors = mesh
            .triangles
            .iter()
            .filter(|triangle| is_paw_part(triangle.part))
            .flat_map(|triangle| triangle.base_color)
            .collect::<Vec<_>>();
        assert!(paw_colors.iter().all(|component| *component <= 0.18));
        assert!(paw_colors.iter().any(|component| *component > 0.08));
        assert!(
            mesh.triangles
                .iter()
                .filter(|triangle| is_paw_part(triangle.part))
                .count()
                >= 600,
            "wolf paws must include graphite sleeves and articulated paw details"
        );
        let graphite_sleeve_patches = mesh
            .triangles
            .iter()
            .filter(|triangle| {
                is_paw_part(triangle.part) && triangle.base_color[2] > triangle.base_color[0] * 1.25
            })
            .count();
        assert!(
            graphite_sleeve_patches >= 16,
            "wolf paws must retain graphite sleeve facets and dark-fur contrast"
        );
        let imported_black_finish = mesh
            .triangles
            .iter()
            .filter(|triangle| {
                matches!(
                    triangle.part,
                    MeshPart::Receiver | MeshPart::Bolt | MeshPart::Magazine
                )
            })
            .flat_map(|triangle| triangle.base_color)
            .collect::<Vec<_>>();
        assert!(!imported_black_finish.is_empty());
        assert!(imported_black_finish
            .iter()
            .all(|component| *component <= 0.23));
        assert!(mesh.triangles.iter().any(
            |triangle| triangle.part == MeshPart::Flashlight && triangle.base_color[0] >= 0.15
        ));
        assert!(mesh
            .triangles
            .iter()
            .filter(|triangle| !is_paw_part(triangle.part))
            .all(|triangle| triangle.base_color[0] <= triangle.base_color[1] * 1.25));
        assert!(mesh.triangles.iter().any(|triangle| {
            triangle.part == MeshPart::Receiver
                && triangle.base_color[0] < 0.12
                && triangle.base_color[1] < 0.14
        }));
    }

    #[test]
    fn parent_and_local_node_matrices_compose_in_t_r_s_order() {
        let parent = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [2.0, 3.0, 4.0, 1.0],
        ];
        let local = [
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 2.0, 0.0],
            [1.0, 0.0, 0.0, 1.0],
        ];
        let world = multiply_matrix4(parent, local);
        let point = transform_point(world, [1.0, 0.0, 1.0]);
        assert!((point[0] - 3.0).abs() < 1.0e-5);
        assert!((point[1] - 4.0).abs() < 1.0e-5);
        assert!((point[2] - 6.0).abs() < 1.0e-5);
    }

    #[test]
    fn cuboid_faces_use_outward_winding() {
        let mut triangles = Vec::new();
        append_box(
            &mut triangles,
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
            0.0,
            [0.04, 0.05, 0.06],
        );
        assert_eq!(triangles.len(), 12);
        assert_eq!(
            triangles
                .iter()
                .filter(|triangle| is_front_facing(triangle.points))
                .count(),
            2
        );
    }

    #[test]
    fn viewmodel_projection_keeps_the_rifle_axis_straight_and_depth_separate() {
        let pose = ViewmodelPose::default();
        let width = 1536.0;
        let height = 691.0;
        let (muzzle_low, _) = transform_vertex([2.2, 0.0, -0.15], width, height, pose);
        let (muzzle_high, _) = transform_vertex([2.2, 0.0, 0.15], width, height, pose);
        let (stock, _) = transform_vertex([-1.5, 0.0, 0.0], width, height, pose);

        assert!(muzzle_low.x < stock.x);
        assert!((muzzle_low.y - muzzle_high.y).abs() < 0.1);
        assert!(muzzle_low.depth < muzzle_high.depth);
        assert!(muzzle_low.x > width * 0.55 && stock.x < width * 0.96);
    }

    #[test]
    fn idle_model_keeps_real_geometry_and_ccw_faces_without_sway() {
        let count = ak47_viewmodel_triangle_count().unwrap();
        let mut output = vec![0.0; count * FLOATS_PER_TRIANGLE + VIEWMODEL_METADATA_FLOATS];
        let written =
            render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut output).unwrap();
        assert_eq!(written, count);

        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut visible_triangles = 0usize;
        for triangle in output[..written * FLOATS_PER_TRIANGLE].chunks_exact(FLOATS_PER_TRIANGLE) {
            let vertices = [
                (triangle[0], triangle[1]),
                (triangle[3], triangle[4]),
                (triangle[6], triangle[7]),
            ];
            let area = (vertices[1].0 - vertices[0].0) * (vertices[2].1 - vertices[0].1)
                - (vertices[1].1 - vertices[0].1) * (vertices[2].0 - vertices[0].0);
            if area >= 0.1 {
                visible_triangles += 1;
                for (x, y) in vertices {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
                assert!((0.0..=1.0).contains(&triangle[2]));
                assert!((0.0..=1.0).contains(&triangle[5]));
                assert!((0.0..=1.0).contains(&triangle[8]));
            } else {
                assert_eq!(area, 0.0, "back-facing or degenerate faces must be zeroed");
            }
        }

        assert!(max_x - min_x > 1080.0 * 0.20, "AK/paws width collapsed");
        assert!(max_y - min_y > 2400.0 * 0.04, "AK/paws height collapsed");
        assert!(
            visible_triangles > count / 4,
            "too few front-facing triangles survived"
        );
        assert_eq!(output[written * FLOATS_PER_TRIANGLE + 2], 0.0);
    }

    #[test]
    fn support_paw_reaches_magazine_and_bolt_then_returns_to_handguard() {
        let rest = [0.65, -0.22, -0.30];
        let magazine = animate_support_paw(rest, 0.35);
        let charging_handle = animate_support_paw(rest, 0.82);
        let returned = animate_support_paw(rest, 1.0);

        assert_eq!(animate_support_paw(rest, 0.0), rest);
        assert!(magazine[0] < rest[0] - 0.30);
        assert!(magazine[1] < rest[1] - 0.15);
        assert!(charging_handle[1] > rest[1] + 0.08);
        for axis in 0..3 {
            assert!((returned[axis] - rest[axis]).abs() < 1.0e-5);
        }
    }

    #[test]
    fn muzzle_projects_left_of_stock_toward_the_aim_corridor() {
        let mesh = ak47_mesh().unwrap();
        let pose = ViewmodelPose::default();
        let (muzzle, _) = transform_vertex(mesh.muzzle_socket, 1080.0, 2400.0, pose);
        let (stock, _) = transform_vertex([-1.57, -0.17, 0.0], 1080.0, 2400.0, pose);
        assert!(
            muzzle.x < stock.x,
            "barrel must point left toward the reticle"
        );
        assert!(muzzle.x > 1080.0 * 0.38 && muzzle.x < 1080.0 * 0.62);
        assert!(stock.x > 1080.0 * 0.82 && stock.x < 1080.0 * 1.02);
    }

    #[test]
    fn bodycam_viewmodel_keeps_the_support_paw_and_grip_paw_in_the_lower_frame() {
        let mesh = ak47_mesh().unwrap();
        let pose = ViewmodelPose::default();
        let mut paw_min_y = f32::INFINITY;
        let mut paw_max_y = f32::NEG_INFINITY;
        let mut paw_min_x = f32::INFINITY;
        let mut paw_max_x = f32::NEG_INFINITY;

        for triangle in mesh.triangles.iter().filter(|item| is_paw_part(item.part)) {
            for point in triangle.points {
                let vertex = transform_vertex(point, 1080.0, 2400.0, pose).0;
                paw_min_y = paw_min_y.min(vertex.y);
                paw_max_y = paw_max_y.max(vertex.y);
                paw_min_x = paw_min_x.min(vertex.x);
                paw_max_x = paw_max_x.max(vertex.x);
            }
        }

        assert!(
            paw_max_y < 2400.0 * 0.45,
            "hands must remain below the aim corridor"
        );
        assert!(
            paw_min_y > -240.0,
            "forearms must not disappear far below the frame"
        );
        assert!(
            paw_max_x - paw_min_x > 1080.0 * 0.15,
            "both paws must read as one held pose"
        );
    }

    #[test]
    fn both_paws_share_weapon_bob_sway_and_recoil_transform() {
        let mesh = ak47_mesh().unwrap();
        let paw = mesh
            .triangles
            .iter()
            .find(|triangle| is_paw_part(triangle.part) && is_front_facing(triangle.points))
            .unwrap();
        let weapon = mesh
            .triangles
            .iter()
            .find(|triangle| {
                triangle.part == MeshPart::Receiver && is_front_facing(triangle.points)
            })
            .unwrap();
        let idle_paw = transform_vertex(paw.points[0], 1080.0, 2400.0, ViewmodelPose::default()).0;
        let moving_paw = transform_vertex(
            paw.points[0],
            1080.0,
            2400.0,
            ViewmodelPose {
                recoil: 0.8,
                bob_phase: 1.2,
                camera_pitch: 0.2,
                camera_yaw_sway: 0.1,
                reload_progress: 0.4,
                ..ViewmodelPose::default()
            },
        )
        .0;
        let idle_weapon =
            transform_vertex(weapon.points[0], 1080.0, 2400.0, ViewmodelPose::default()).0;
        let moving_weapon = transform_vertex(
            weapon.points[0],
            1080.0,
            2400.0,
            ViewmodelPose {
                recoil: 0.8,
                bob_phase: 1.2,
                camera_pitch: 0.2,
                camera_yaw_sway: 0.1,
                reload_progress: 0.4,
                ..ViewmodelPose::default()
            },
        )
        .0;
        assert_ne!(idle_paw.x, moving_paw.x);
        assert_ne!(idle_paw.y, moving_paw.y);
        assert_ne!(idle_weapon.x, moving_weapon.x);
        assert_ne!(idle_weapon.y, moving_weapon.y);
    }

    #[test]
    fn model_projection_remains_inside_portrait_and_landscape_viewports() {
        let count = ak47_viewmodel_triangle_count().unwrap();
        for (width, height) in [(1080.0, 2400.0), (2400.0, 1080.0)] {
            let mut output = vec![0.0; count * FLOATS_PER_TRIANGLE + VIEWMODEL_METADATA_FLOATS];
            let written =
                render_ak47_viewmodel(width, height, ViewmodelPose::default(), &mut output)
                    .unwrap();
            assert_eq!(written, count);
            assert!(output.iter().all(|value| value.is_finite()));

            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            let mut visible_vertices = 0usize;
            for triangle in
                output[..written * FLOATS_PER_TRIANGLE].chunks_exact(FLOATS_PER_TRIANGLE)
            {
                let points = [
                    (triangle[0], triangle[1]),
                    (triangle[3], triangle[4]),
                    (triangle[6], triangle[7]),
                ];
                let area = (points[1].0 - points[0].0) * (points[2].1 - points[0].1)
                    - (points[1].1 - points[0].1) * (points[2].0 - points[0].0);
                if area < 0.1 {
                    continue;
                }
                for (x, y) in points {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                    if (0.0..=width).contains(&x) && (0.0..=height).contains(&y) {
                        visible_vertices += 1;
                    }
                }
            }
            assert!(min_x > width * 0.12 && max_x < width * 0.99);
            assert!(min_y > height * 0.015 && max_y < height * 0.55);
            assert!(visible_vertices > count * 3 / 4);
        }
    }

    #[test]
    fn recoil_camera_sway_and_reload_change_projected_mesh() {
        let count = ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE
            + VIEWMODEL_METADATA_FLOATS;
        let mut idle = vec![0.0; count];
        let mut moving = vec![0.0; count];
        render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut idle).unwrap();
        render_ak47_viewmodel(
            1080.0,
            2400.0,
            ViewmodelPose {
                recoil: 0.8,
                bob_phase: 1.2,
                camera_pitch: 0.2,
                camera_yaw_sway: 0.1,
                reload_progress: 0.0,
                ..ViewmodelPose::default()
            },
            &mut moving,
        )
        .unwrap();
        assert_ne!(idle, moving);
    }

    #[test]
    fn reload_progress_moves_magazine_and_charging_handle() {
        let count = ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE
            + VIEWMODEL_METADATA_FLOATS;
        let mut idle = vec![0.0; count];
        let mut reload = vec![0.0; count];
        render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut idle).unwrap();
        render_ak47_viewmodel(
            1080.0,
            2400.0,
            ViewmodelPose {
                reload_progress: 0.86,
                ..ViewmodelPose::default()
            },
            &mut reload,
        )
        .unwrap();
        assert_ne!(idle, reload);
    }

    #[test]
    fn firing_cycle_moves_the_bolt_part_without_changing_metadata_contract() {
        let triangle_count = ak47_viewmodel_triangle_count().unwrap();
        let output_len = triangle_count * FLOATS_PER_TRIANGLE + VIEWMODEL_METADATA_FLOATS;
        let mut idle = vec![0.0; output_len];
        let mut firing = vec![0.0; output_len];
        let written_idle =
            render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut idle).unwrap();
        let written_firing = render_ak47_viewmodel(
            1080.0,
            2400.0,
            ViewmodelPose {
                bolt_cycle: 0.5,
                ..ViewmodelPose::default()
            },
            &mut firing,
        )
        .unwrap();
        assert_eq!(written_idle, triangle_count); // stable full-capacity triangle contract
        assert_eq!(written_firing, triangle_count);
        assert_ne!(idle, firing);
        assert_eq!(idle[written_idle * FLOATS_PER_TRIANGLE + 2], 0.0);
        assert_eq!(firing[written_firing * FLOATS_PER_TRIANGLE + 2], 0.0);
    }

    #[test]
    fn rejects_invalid_viewports_pose_and_small_output_buffers() {
        assert_eq!(
            render_ak47_viewmodel(0.0, 1.0, ViewmodelPose::default(), &mut []),
            Err(ViewmodelError::InvalidViewport)
        );
        let mut small = [0.0; 4];
        assert_eq!(
            render_ak47_viewmodel(800.0, 600.0, ViewmodelPose::default(), &mut small),
            Err(ViewmodelError::OutputBufferTooSmall)
        );
        let count = ak47_viewmodel_triangle_count().unwrap();
        let mut output = vec![0.0; count * FLOATS_PER_TRIANGLE + VIEWMODEL_METADATA_FLOATS];
        assert_eq!(
            render_ak47_viewmodel(
                800.0,
                600.0,
                ViewmodelPose {
                    recoil: f32::NAN,
                    ..ViewmodelPose::default()
                },
                &mut output
            ),
            Err(ViewmodelError::NonFinitePose)
        );
    }
}
