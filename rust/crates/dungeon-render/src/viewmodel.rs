// SPDX-License-Identifier: GPL-3.0-or-later
//! Low-poly first-person weapon viewmodel loading and perspective projection.
//!
//! The AK glTF asset is embedded at build time. Rust owns glTF parsing,
//! three-part animation, viewmodel transforms, flat shading and triangle ordering.
//! The Android adapter only rasterizes the returned screen-space triangles.

use std::sync::OnceLock;

use crate::camera::{CameraPose, Vec3};

const AK47_GLB: &[u8] = include_bytes!("../../../../core/src/main/assets/models/ak47_lowpoly.glb");
const FLOATS_PER_TRIANGLE: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MeshPart {
    Receiver,
    Bolt,
    Magazine,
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

#[derive(Debug)]
struct ViewmodelMesh {
    triangles: Vec<MeshTriangle>,
    muzzle_socket: [f32; 3],
}

static AK47_MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();

fn ak47_mesh() -> Result<&'static ViewmodelMesh, ViewmodelError> {
    match AK47_MESH.get_or_init(|| parse_glb(AK47_GLB)) {
        Ok(mesh) => Ok(mesh),
        Err(error) => Err(*error),
    }
}

fn node_part(name: &str) -> Option<MeshPart> {
    match name {
        "Receiver" => Some(MeshPart::Receiver),
        "Bolt" => Some(MeshPart::Bolt),
        "Magazine" => Some(MeshPart::Magazine),
        _ => None,
    }
}

/// Read the embedded GLB without enabling image import, OS APIs or a GPU backend.
fn parse_glb(bytes: &[u8]) -> Result<ViewmodelMesh, ViewmodelError> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|_| ViewmodelError::InvalidGlb)?;
    let blob = gltf.blob.as_deref().ok_or(ViewmodelError::MissingGlbBlob)?;
    let mut triangles = Vec::new();
    let mut muzzle_socket = None;
    let mut seen_parts = [false; 3];

    for node in gltf.document.nodes() {
        let Some(part) = node.name().and_then(node_part) else {
            continue;
        };
        let part_index = match part {
            MeshPart::Receiver => 0,
            MeshPart::Bolt => 1,
            MeshPart::Magazine => 2,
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
            muzzle_socket = Some(coordinates);
        }
        let matrix = node.transform().matrix();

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
                    let point = positions[*index as usize];
                    points[corner] = [
                        matrix[0][0] * point[0]
                            + matrix[1][0] * point[1]
                            + matrix[2][0] * point[2]
                            + matrix[3][0],
                        matrix[0][1] * point[0]
                            + matrix[1][1] * point[1]
                            + matrix[2][1] * point[2]
                            + matrix[3][1],
                        matrix[0][2] * point[0]
                            + matrix[1][2] * point[1]
                            + matrix[2][2] * point[2]
                            + matrix[3][2],
                    ];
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

                // The source mesh is deliberately faceted. Averaging per-face
                // vertex colors keeps its authored industrial palette intact.
                let base_color = [
                    (face_colors[0][0] + face_colors[1][0] + face_colors[2][0]) / 3.0,
                    (face_colors[0][1] + face_colors[1][1] + face_colors[2][1]) / 3.0,
                    (face_colors[0][2] + face_colors[1][2] + face_colors[2][2]) / 3.0,
                ];
                triangles.push(MeshTriangle {
                    points,
                    base_color,
                    part,
                });
            }
        }
    }

    if triangles.is_empty() || seen_parts.iter().any(|seen| !seen) {
        return Err(ViewmodelError::InvalidGlbMesh);
    }
    let muzzle_socket = muzzle_socket.ok_or(ViewmodelError::InvalidGlbMesh)?;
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
    // A broad overhead key light and a weak cool fill create Buckshot-like
    // hard material blocks without turning the weapon into a flat silhouette.
    let light = normalize([-0.38, 0.72, 0.58]);
    let diffuse = (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2]).abs();
    // Lift the dark wood/receiver materials enough to remain readable against
    // the nearly-black dungeon, while preserving the original material palette.
    let intensity = 0.42 + diffuse * 0.58;
    [
        (base[0] * intensity * 1.16 + 0.020).clamp(0.0, 1.0),
        (base[1] * intensity * 1.16 + 0.022).clamp(0.0, 1.0),
        (base[2] * intensity * 1.16 + 0.026).clamp(0.0, 1.0),
    ]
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
    let pitch_kick = pose.recoil.clamp(0.0, 1.0) * 0.075;
    let pitch_lift = pose.camera_pitch.clamp(-1.35, 1.35) * 0.12;

    // The source model uses +X for the barrel, +Y for height and +/-Z for width.
    // Sway, reload roll and recoil are applied as real angular transforms.
    let viewmodel_scale = 1.22;
    let local_x = (point[0] * 0.48 + point[2] * 0.66) * viewmodel_scale;
    let local_y = (point[1] * 0.58 + point[2] * 0.24) * viewmodel_scale;
    // Positive model X points down the barrel; a positive rotation around
    // screen Z raises the muzzle while the stock settles slightly lower.
    let roll = sway_roll + reload_roll + pitch_kick;
    let (roll_sin, roll_cos) = roll.sin_cos();
    let rotated_x = local_x * roll_cos - local_y * roll_sin;
    let rotated_y = local_x * roll_sin + local_y * roll_cos;

    // Recoil moves the viewmodel slightly away from the camera rather than
    // only translating its 2D screen-space silhouette.
    let depth =
        (4.2 + point[0] * 0.24 + point[2] * 0.60 + pose.recoil.clamp(0.0, 1.0) * 0.16).max(0.1);
    let focal_length = width.min(height) * 0.95;
    let perspective = focal_length / depth;
    // Slightly left of the extreme screen edge and lower in the frame:
    // this keeps the complete rifle visible on tall phone aspect ratios and
    // leaves the lower-right fire control unobstructed.
    let center_x = width * 0.66;
    let center_y = height * 0.20;
    let recoil_x = -recoil * width * 0.014;
    // In the bottom-left screen coordinate system, positive Y is an
    // upward kick; the barrel also pitches upward through the roll transform.
    let recoil_y = recoil * height * 0.016;

    (
        ScreenVertex {
            x: center_x + rotated_x * perspective + bob_x * width + recoil_x,
            // Model +Y is up and LibGDX uses a bottom-left screen origin.
            y: center_y + rotated_y * perspective + pitch_lift * height + bob_y * height + recoil_y,
        },
        depth,
    )
}

/// Number of triangles in the embedded three-node glTF AK-47 mesh.
pub fn ak47_viewmodel_triangle_count() -> Result<usize, ViewmodelError> {
    Ok(ak47_mesh()?.triangles.len())
}

/// Project the low-poly AK mesh into screen-space triangle data.
///
/// Each triangle occupies nine floats: three 2D vertices and RGB color.
/// The final three floats contain the projected muzzle socket and flash strength.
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
    let triangle_floats = mesh
        .triangles
        .len()
        .checked_mul(FLOATS_PER_TRIANGLE)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    let required = triangle_floats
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
            MeshPart::Receiver => {}
        }
        let (a, depth_a) = transform_vertex(points[0], width, height, pose);
        let (b, depth_b) = transform_vertex(points[1], width, height, pose);
        let (c, depth_c) = transform_vertex(points[2], width, height, pose);
        let depth = (depth_a + depth_b + depth_c) / 3.0;
        let color = shade_triangle(points, triangle.base_color);
        projected.push(ProjectedTriangle {
            vertices: [a, b, c],
            color,
            depth,
        });
    }
    projected.sort_by(|a, b| b.depth.total_cmp(&a.depth));

    for (index, triangle) in projected.iter().enumerate() {
        let base = index * FLOATS_PER_TRIANGLE;
        output[base] = triangle.vertices[0].x;
        output[base + 1] = triangle.vertices[0].y;
        output[base + 2] = triangle.vertices[1].x;
        output[base + 3] = triangle.vertices[1].y;
        output[base + 4] = triangle.vertices[2].x;
        output[base + 5] = triangle.vertices[2].y;
        output[base + 6] = triangle.color[0];
        output[base + 7] = triangle.color[1];
        output[base + 8] = triangle.color[2];
    }

    // The metadata trailer is consumed by Android's muzzle-flash pass. Its
    // position is projected from the same authored muzzle socket and pose.
    let (muzzle, _) = transform_vertex(mesh.muzzle_socket, width, height, pose);
    output[triangle_floats] = muzzle.x;
    output[triangle_floats + 1] = muzzle.y;
    output[triangle_floats + 2] = pose.muzzle_flash.clamp(0.0, 1.0);

    Ok(projected.len())
}

/// Create a camera pose corresponding to the supplied FPS state.
/// The viewmodel remains screen-anchored while its subtle movement follows
/// the actual camera's pitch/yaw changes.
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
    fn embedded_low_poly_ak47_asset_loads_and_triangulates() {
        let mesh = ak47_mesh().unwrap();
        assert!(mesh.triangles.len() > 500);
        assert!(mesh.triangles.len() < 2_000);
        assert!(mesh
            .muzzle_socket
            .iter()
            .all(|coordinate| coordinate.is_finite()));
        assert!(
            mesh.triangles
                .iter()
                .filter(|triangle| triangle.part == MeshPart::Magazine)
                .count()
                > 10
        );
        assert!(
            mesh.triangles
                .iter()
                .filter(|triangle| triangle.part == MeshPart::Bolt)
                .count()
                >= 12
        );
        assert!(mesh
            .triangles
            .iter()
            .any(|t| t.base_color[0] > t.base_color[1] * 1.35));
        assert!(mesh.triangles.iter().any(|t| t.base_color[0] < 0.2));
    }

    #[test]
    fn idle_model_keeps_real_geometry_when_camera_sway_is_zero() {
        let count = ak47_viewmodel_triangle_count().unwrap();
        let mut output = vec![0.0; count * FLOATS_PER_TRIANGLE + VIEWMODEL_METADATA_FLOATS];
        render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut output).unwrap();

        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut visible_triangles = 0usize;
        for triangle in output.chunks_exact(FLOATS_PER_TRIANGLE) {
            let [(x1, y1), (x2, y2), (x3, y3)] = [
                (triangle[0], triangle[1]),
                (triangle[2], triangle[3]),
                (triangle[4], triangle[5]),
            ];
            min_x = min_x.min(x1).min(x2).min(x3);
            max_x = max_x.max(x1).max(x2).max(x3);
            min_y = min_y.min(y1).min(y2).min(y3);
            max_y = max_y.max(y1).max(y2).max(y3);
            let area = (x2 - x1) * (y3 - y1) - (y2 - y1) * (x3 - x1);
            if area.abs() >= 0.1 {
                visible_triangles += 1;
            }
        }

        assert!(max_x - min_x > 1080.0 * 0.25, "AK width collapsed at rest");
        assert!(max_y - min_y > 2400.0 * 0.04, "AK height collapsed at rest");
        assert!(
            visible_triangles > count * 3 / 4,
            "most AK faces are degenerate at zero camera sway"
        );
    }

    #[test]
    fn model_projection_is_finite_and_fits_the_lower_right_view() {
        let mut output = vec![
            0.0;
            ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE
                + VIEWMODEL_METADATA_FLOATS
        ];
        let written =
            render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut output).unwrap();
        assert_eq!(
            written * FLOATS_PER_TRIANGLE + VIEWMODEL_METADATA_FLOATS,
            output.len()
        );
        assert!(output.iter().all(|value| value.is_finite()));
        let xs = output
            .chunks_exact(FLOATS_PER_TRIANGLE)
            .flat_map(|triangle| [triangle[0], triangle[2], triangle[4]]);
        let min_x = xs.fold(f32::INFINITY, f32::min);
        assert!(min_x > 300.0 && min_x < 800.0);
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

            let vertices = output
                .chunks_exact(FLOATS_PER_TRIANGLE)
                .flat_map(|triangle| {
                    [
                        (triangle[0], triangle[1]),
                        (triangle[2], triangle[3]),
                        (triangle[4], triangle[5]),
                    ]
                });
            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            let mut visible_vertices = 0usize;
            for (x, y) in vertices {
                assert!(x.is_finite() && y.is_finite());
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                if (0.0..=width).contains(&x) && (0.0..=height).contains(&y) {
                    visible_vertices += 1;
                }
            }

            assert!(min_x > width * 0.28 && max_x < width * 0.99);
            assert!(min_y > height * 0.05 && max_y < height * 0.42);
            assert!(visible_vertices > count * 3 * 95 / 100);
        }
    }

    #[test]
    fn recoil_and_camera_sway_change_the_projected_mesh() {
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
    fn reload_progress_moves_the_ak_magazine_mesh() {
        let count = ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE
            + VIEWMODEL_METADATA_FLOATS;
        let mut idle = vec![0.0; count];
        let mut reload = vec![0.0; count];
        render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut idle).unwrap();
        render_ak47_viewmodel(
            1080.0,
            2400.0,
            ViewmodelPose {
                reload_progress: 0.35,
                ..ViewmodelPose::default()
            },
            &mut reload,
        )
        .unwrap();
        assert_ne!(idle, reload);
    }

    #[test]
    fn reload_progress_moves_the_ak_charging_handle_after_magazine_seating() {
        let count = ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE
            + VIEWMODEL_METADATA_FLOATS;
        let mut idle = vec![0.0; count];
        let mut rack = vec![0.0; count];

        render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut idle).unwrap();
        render_ak47_viewmodel(
            1080.0,
            2400.0,
            ViewmodelPose {
                reload_progress: 0.86,
                ..ViewmodelPose::default()
            },
            &mut rack,
        )
        .unwrap();

        assert_ne!(idle, rack);
    }

    #[test]
    fn firing_cycle_moves_only_the_bolt_part() {
        let count = ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE
            + VIEWMODEL_METADATA_FLOATS;
        let mut idle = vec![0.0; count];
        let mut firing = vec![0.0; count];
        render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut idle).unwrap();
        render_ak47_viewmodel(
            1080.0,
            2400.0,
            ViewmodelPose {
                bolt_cycle: 0.5,
                ..ViewmodelPose::default()
            },
            &mut firing,
        )
        .unwrap();

        assert_ne!(idle, firing);
        assert_eq!(idle[idle.len() - 1], 0.0);
        assert_eq!(firing[firing.len() - 1], 0.0);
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
        let mut output = vec![
            0.0;
            ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE
                + VIEWMODEL_METADATA_FLOATS
        ];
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
