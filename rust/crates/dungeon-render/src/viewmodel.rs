// SPDX-License-Identifier: GPL-3.0-or-later
//! Low-poly first-person weapon viewmodel loading and perspective projection.
//!
//! The AK mesh and material palette are authored assets under the Android
//! asset tree and embedded at build time. Rust owns OBJ parsing, material
//! selection, viewmodel transforms, hard flat-shading and triangle ordering.
//! The Android adapter only rasterizes the returned screen-space triangles.

use std::sync::OnceLock;

use crate::camera::{CameraPose, Vec3};

const AK47_OBJ: &str = include_str!("../../../../core/src/main/assets/models/ak47_lowpoly.obj");
const AK47_MTL: &str = include_str!("../../../../core/src/main/assets/models/ak47_lowpoly.mtl");
const FLOATS_PER_TRIANGLE: usize = 9;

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
    InvalidObjVertex,
    InvalidFaceIndex,
    MissingMaterial,
    InvalidMaterial,
    OutputBufferTooSmall,
}

impl core::fmt::Display for ViewmodelError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidViewport => f.write_str("viewmodel viewport must be positive"),
            Self::NonFinitePose => f.write_str("viewmodel pose contains a non-finite value"),
            Self::InvalidObjVertex => f.write_str("AK OBJ contains an invalid vertex"),
            Self::InvalidFaceIndex => f.write_str("AK OBJ contains an invalid face index"),
            Self::MissingMaterial => f.write_str("AK OBJ refers to an undefined material"),
            Self::InvalidMaterial => f.write_str("AK MTL contains an invalid diffuse color"),
            Self::OutputBufferTooSmall => f.write_str("viewmodel output buffer is too small"),
        }
    }
}

impl std::error::Error for ViewmodelError {}

#[derive(Debug, Clone, Copy)]
struct MeshTriangle {
    points: [[f32; 3]; 3],
    base_color: [f32; 3],
    is_magazine: bool,
    is_charging_handle: bool,
}

#[derive(Debug)]
struct ViewmodelMesh {
    triangles: Vec<MeshTriangle>,
}

static AK47_MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();

fn ak47_mesh() -> Result<&'static ViewmodelMesh, ViewmodelError> {
    match AK47_MESH.get_or_init(|| parse_obj(AK47_OBJ, AK47_MTL)) {
        Ok(mesh) => Ok(mesh),
        Err(error) => Err(*error),
    }
}

fn parse_mtl(source: &str) -> Result<std::collections::HashMap<String, [f32; 3]>, ViewmodelError> {
    let mut materials = std::collections::HashMap::new();
    let mut current: Option<String> = None;

    for line in source.lines() {
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("newmtl") => {
                let name = fields.next().ok_or(ViewmodelError::InvalidMaterial)?;
                current = Some(name.to_owned());
            }
            Some("Kd") => {
                let color = [
                    fields
                        .next()
                        .and_then(|v| v.parse::<f32>().ok())
                        .ok_or(ViewmodelError::InvalidMaterial)?,
                    fields
                        .next()
                        .and_then(|v| v.parse::<f32>().ok())
                        .ok_or(ViewmodelError::InvalidMaterial)?,
                    fields
                        .next()
                        .and_then(|v| v.parse::<f32>().ok())
                        .ok_or(ViewmodelError::InvalidMaterial)?,
                ];
                if color
                    .iter()
                    .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
                {
                    return Err(ViewmodelError::InvalidMaterial);
                }
                let name = current.as_ref().ok_or(ViewmodelError::InvalidMaterial)?;
                materials.insert(name.clone(), color);
            }
            _ => {}
        }
    }

    Ok(materials)
}

fn parse_obj(obj: &str, mtl: &str) -> Result<ViewmodelMesh, ViewmodelError> {
    let materials = parse_mtl(mtl)?;
    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut triangles = Vec::new();
    let mut active_material: Option<[f32; 3]> = None;
    let mut magazine_group = false;
    let mut charging_handle_group = false;

    for line in obj.lines() {
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("v") => {
                let point = [
                    fields
                        .next()
                        .and_then(|v| v.parse::<f32>().ok())
                        .ok_or(ViewmodelError::InvalidObjVertex)?,
                    fields
                        .next()
                        .and_then(|v| v.parse::<f32>().ok())
                        .ok_or(ViewmodelError::InvalidObjVertex)?,
                    fields
                        .next()
                        .and_then(|v| v.parse::<f32>().ok())
                        .ok_or(ViewmodelError::InvalidObjVertex)?,
                ];
                if point.iter().any(|value| !value.is_finite()) {
                    return Err(ViewmodelError::InvalidObjVertex);
                }
                vertices.push(point);
            }
            Some("g") => {
                let group = fields.next().unwrap_or_default();
                magazine_group = group == "magazine";
                charging_handle_group = group == "charging_handle";
            }
            Some("usemtl") => {
                let name = fields.next().ok_or(ViewmodelError::MissingMaterial)?;
                active_material =
                    Some(*materials.get(name).ok_or(ViewmodelError::MissingMaterial)?);
            }
            Some("f") => {
                let color = active_material.ok_or(ViewmodelError::MissingMaterial)?;
                let mut indices = Vec::new();
                for field in fields {
                    let raw = field
                        .split('/')
                        .next()
                        .ok_or(ViewmodelError::InvalidFaceIndex)?;
                    let index = raw
                        .parse::<isize>()
                        .map_err(|_| ViewmodelError::InvalidFaceIndex)?;
                    let resolved = if index > 0 {
                        usize::try_from(index - 1).map_err(|_| ViewmodelError::InvalidFaceIndex)?
                    } else {
                        let offset = index.unsigned_abs();
                        vertices
                            .len()
                            .checked_sub(offset)
                            .ok_or(ViewmodelError::InvalidFaceIndex)?
                    };
                    if resolved >= vertices.len() {
                        return Err(ViewmodelError::InvalidFaceIndex);
                    }
                    indices.push(resolved);
                }

                if indices.len() < 3 {
                    return Err(ViewmodelError::InvalidFaceIndex);
                }
                for index in 1..indices.len() - 1 {
                    triangles.push(MeshTriangle {
                        points: [
                            vertices[indices[0]],
                            vertices[indices[index]],
                            vertices[indices[index + 1]],
                        ],
                        base_color: color,
                        is_magazine: magazine_group,
                        is_charging_handle: charging_handle_group,
                    });
                }
            }
            _ => {}
        }
    }

    if triangles.is_empty() {
        return Err(ViewmodelError::InvalidFaceIndex);
    }

    Ok(ViewmodelMesh { triangles })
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

fn transform_vertex(
    point: [f32; 3],
    width: f32,
    height: f32,
    pose: ViewmodelPose,
) -> (ScreenVertex, f32) {
    let recoil = pose.recoil.clamp(0.0, 1.0);
    let bob_x = pose.bob_phase.sin() * 0.018;
    let bob_y = pose.bob_phase.cos() * 0.014;
    let yaw_roll = pose.camera_yaw_sway.clamp(-0.4, 0.4) * 0.08;
    let pitch_lift = pose.camera_pitch.clamp(-1.35, 1.35) * 0.12;

    // The OBJ uses +X for the barrel, +Y for height and +Z for rifle width.
    // Keep the weapon anchored in the lower-right view while giving every
    // vertex its own camera-space depth: near stock parts appear larger than
    // the barrel and front sight, instead of flattening the mesh to a sprite.
    let viewmodel_scale = 1.22;
    let mut local_x = (point[0] * 0.48 + point[2] * 0.66) * viewmodel_scale;
    let mut local_y = (point[1] * 0.58 + point[2] * 0.24) * viewmodel_scale;
    // Apply a real 2D rotation. Multiplying by the angle itself collapses
    // every vertex to the weapon origin when the camera is steady (angle = 0),
    // which made the AK disappear in normal first-person play.
    let (roll_sin, roll_cos) = yaw_roll.sin_cos();
    let rotated_x = local_x * roll_cos - local_y * roll_sin;
    let rotated_y = local_x * roll_sin + local_y * roll_cos;
    local_x = rotated_x;
    local_y = rotated_y;

    let depth = (4.2 + point[0] * 0.24 + point[2] * 0.60).max(0.1);
    let focal_length = width.min(height) * 0.95;
    let perspective = focal_length / depth;
    // Slightly left of the extreme screen edge and lower in the frame:
    // this keeps the complete rifle visible on tall phone aspect ratios and
    // leaves the lower-right fire control unobstructed.
    let center_x = width * 0.66;
    let center_y = height * 0.20;
    let recoil_x = -recoil * width * 0.014;
    let recoil_y = -recoil * height * 0.020;

    (
        ScreenVertex {
            x: center_x + local_x * perspective + bob_x * width + recoil_x,
            y: center_y - local_y * perspective + pitch_lift * height + bob_y * height + recoil_y,
        },
        depth,
    )
}

/// Number of triangles in the embedded AK-47 mesh after OBJ polygon triangulation.
pub fn ak47_viewmodel_triangle_count() -> Result<usize, ViewmodelError> {
    Ok(ak47_mesh()?.triangles.len())
}

/// Project the low-poly AK mesh into screen-space triangle data.
///
/// Each output record consists of nine floats:
/// `x1, y1, x2, y2, x3, y3, red, green, blue`.
/// Triangles are ordered far-to-near for a no-depth-buffer Android overlay.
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
    {
        return Err(ViewmodelError::NonFinitePose);
    }

    let mesh = ak47_mesh()?;
    let required = mesh
        .triangles
        .len()
        .checked_mul(FLOATS_PER_TRIANGLE)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    if output.len() < required {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }

    let mut projected = Vec::with_capacity(mesh.triangles.len());
    for triangle in &mesh.triangles {
        let mut points = if triangle.is_magazine {
            [
                animate_magazine(triangle.points[0], pose.reload_progress),
                animate_magazine(triangle.points[1], pose.reload_progress),
                animate_magazine(triangle.points[2], pose.reload_progress),
            ]
        } else {
            triangle.points
        };
        if triangle.is_charging_handle {
            for point in &mut points {
                *point = animate_charging_handle(*point, pose.reload_progress);
            }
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
        assert!(
            mesh.triangles
                .iter()
                .filter(|triangle| triangle.is_magazine)
                .count()
                > 10
        );
        assert!(
            mesh.triangles
                .iter()
                .filter(|triangle| triangle.is_charging_handle)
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
        let mut output = vec![0.0; count * FLOATS_PER_TRIANGLE];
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
        let mut output = vec![0.0; ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE];
        let written =
            render_ak47_viewmodel(1080.0, 2400.0, ViewmodelPose::default(), &mut output).unwrap();
        assert_eq!(written * FLOATS_PER_TRIANGLE, output.len());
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
            let mut output = vec![0.0; count * FLOATS_PER_TRIANGLE];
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
        let count = ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE;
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
            },
            &mut moving,
        )
        .unwrap();
        assert_ne!(idle, moving);
    }

    #[test]
    fn reload_progress_moves_the_ak_magazine_mesh() {
        let count = ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE;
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
        let count = ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE;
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
        let mut output = vec![0.0; ak47_viewmodel_triangle_count().unwrap() * FLOATS_PER_TRIANGLE];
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
