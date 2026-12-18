// SPDX-License-Identifier: GPL-3.0-or-later
//! Low-poly first-person weapon viewmodel loading and perspective projection.
//!
//! AK-102 and Saiga-12 geometry load from original low-poly OBJ assets with defensive procedural fallbacks.
//! Rust owns the receiver/bolt/magazine parts, reload motion, imported black-wolf
//! arms, flat shading, face culling and per-vertex perspective depth. Android uploads
//! the model-space mesh to a dedicated depth-tested GLES foreground pass.

mod berserk;
mod black_wolf_dzek;
pub use black_wolf_dzek::{DzekMotion, ViewmodelAvatar};
pub mod dart;
pub mod drink;
mod jack_the_ripper;
pub mod scroll;
pub use berserk::{update_berserk_palette, update_katana_palette};

use std::sync::OnceLock;

use crate::camera::{CameraPose, Vec3};

pub const VIEWMODEL_FLOATS_PER_TRIANGLE: usize = 12;
/// Shared local-axis contract for the AK/Saiga viewmodel and attached wolf arms.
/// +X runs stock-to-muzzle, +Y is up, and +Z is weapon width.
pub const VIEWMODEL_FORWARD_AXIS: [f32; 3] = [1.0, 0.0, 0.0];
pub const VIEWMODEL_UP_AXIS: [f32; 3] = [0.0, 1.0, 0.0];
pub const VIEWMODEL_WIDTH_AXIS: [f32; 3] = [0.0, 0.0, 1.0];
const FLOATS_PER_TRIANGLE: usize = VIEWMODEL_FLOATS_PER_TRIANGLE;
/// Maximum foreground weapon mesh size accepted by the Android JNI/GPU buffer contract.
/// Keep this in sync with RustFpsBridge.MAX_VIEWMODEL_TRIANGLES.
pub const MAX_VIEWMODEL_TRIANGLES: usize = 8_192;
const VIEWMODEL_NEAR_PLANE: f32 = 1.0;
const VIEWMODEL_FAR_PLANE: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MeshPart {
    Receiver,
    Bolt,
    Magazine,
    GripPaw,
    SupportPaw,
    Flashlight,
}

pub const VIEWMODEL_METADATA_FLOATS: usize = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewmodelPose {
    /// Class-gated presentation profile; defaults to the existing rig.
    pub avatar: ViewmodelAvatar,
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
    /// Clock for authored idle and per-shot skin clips, in simulation seconds.
    pub idle_seconds: f32,
    pub shot_elapsed: Option<f32>,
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
    OutputBufferTooSmall,
    InvalidObjAsset,
    InvalidWolfArmAsset,
    UnsupportedScrollRig,
}

impl core::fmt::Display for ViewmodelError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidViewport => f.write_str("viewmodel viewport must be positive"),
            Self::NonFinitePose => f.write_str("viewmodel pose contains a non-finite value"),
            Self::OutputBufferTooSmall => f.write_str("viewmodel output buffer is too small"),
            Self::InvalidObjAsset => f.write_str("embedded AK-102 OBJ asset is invalid"),
            Self::InvalidWolfArmAsset => f.write_str("embedded Black Wolf arm asset is invalid"),
            Self::UnsupportedScrollRig => {
                f.write_str("scroll pose requires an unskinned free support paw")
            }
        }
    }
}

impl std::error::Error for ViewmodelError {}

#[derive(Debug, Clone, Copy)]
struct MeshTriangle {
    points: [[f32; 3]; 3],
    base_color: [f32; 3],
    /// Negative U encodes the separate black_Wolf_Dzek atlas in the GPU packet.
    uv: Option<[[f32; 2]; 3]>,
    part: MeshPart,
}

#[derive(Debug, Clone)]
struct ViewmodelMesh {
    triangles: Box<[MeshTriangle]>,
    muzzle_socket: [f32; 3],
    /// Local-space XY pivot at the center of the detachable magazine.
    magazine_pivot: [f32; 2],
    /// Reload hand offsets are model-specific because imported assets place
    /// the magazine and charging handle at different points than the old proxy.
    support_magazine_shift_x: f32,
    support_bolt_shift_x: f32,
    support_bolt_shift_y: f32,
    support_bolt_side_shift: Option<f32>,
    pistol_rig: Option<PistolRig>,
    dzek_anchors: [[f32; 3]; 2],
    dzek_grip_rotation: f32,
    dzek_grip_scale: f32,
}

/// Presentation-only contacts and travel in the authored mesh coordinate system.
#[derive(Debug, Clone, Copy)]
struct PistolRig {
    rest: [f32; 3],
    magazine_contact: [f32; 3],
    slide_contact: [f32; 3],
    slide_travel: f32,
    magazine_drop: f32,
}

/// Stable IDs shared with the Android HUD. Existing IDs 0 and 1 are preserved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ViewmodelKind {
    Ak102 = 0,
    Saiga12 = 1,
    Makarov = 2,
    DesertEagle = 3,
    Mk14 = 4,
    JackTheRipper = 5,
    Berserk = 6,
    Katana = 7,
}

impl ViewmodelKind {
    pub const ALL: [Self; 8] = [
        Self::Ak102,
        Self::Saiga12,
        Self::Makarov,
        Self::DesertEagle,
        Self::Mk14,
        Self::JackTheRipper,
        Self::Berserk,
        Self::Katana,
    ];

    pub const fn blade(self) -> bool {
        matches!(self, Self::Berserk | Self::Katana)
    }

    pub const fn skinned(self) -> bool {
        self.blade() || matches!(self, Self::JackTheRipper)
    }

    fn triangle_count(self) -> Result<usize, ViewmodelError> {
        match self {
            Self::JackTheRipper => Ok(jack_the_ripper::TRIANGLES),
            Self::Berserk | Self::Katana => Ok(berserk::TRIANGLES),
            _ => Ok(selected_mesh(self)?.triangles.len()),
        }
    }

    pub const fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

static MAKAROV_MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();
static DESERT_EAGLE_MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();
static MK14_MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();

static AK47_MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();
static SAIGA12_MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();
static BLACK_WOLF_ARM_MESH: OnceLock<Result<Vec<MeshTriangle>, ViewmodelError>> = OnceLock::new();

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

fn selected_mesh(kind: ViewmodelKind) -> Result<&'static ViewmodelMesh, ViewmodelError> {
    let (cache, obj, mtl) = match kind {
        // The skinned model uses its own packed vertices, not an OBJ.
        ViewmodelKind::JackTheRipper | ViewmodelKind::Berserk | ViewmodelKind::Katana => {
            return Err(ViewmodelError::InvalidObjAsset)
        }
        ViewmodelKind::Ak102 => return ak47_mesh(),
        ViewmodelKind::Saiga12 => return saiga12_mesh(),
        ViewmodelKind::Makarov => (
            &MAKAROV_MESH,
            include_str!("../assets/models/makarov_pm/makarov_pm.obj"),
            include_str!("../assets/models/makarov_pm/makarov_pm.mtl"),
        ),
        ViewmodelKind::DesertEagle => (
            &DESERT_EAGLE_MESH,
            include_str!("../assets/models/desert_eagle/desert_eagle.obj"),
            include_str!("../assets/models/desert_eagle/desert_eagle.mtl"),
        ),
        ViewmodelKind::Mk14 => (
            &MK14_MESH,
            include_str!("../assets/models/mk14_ebr_hd/mk14_ebr_hd.obj"),
            include_str!("../assets/models/mk14_ebr_hd/mk14_ebr_hd.mtl"),
        ),
    };
    cache
        .get_or_init(|| build_owner_firearm_mesh(kind, obj, mtl))
        .as_ref()
        .map_err(|error| *error)
}

fn asset_triplet<'a>(
    mut fields: impl Iterator<Item = &'a str>,
) -> Result<[f32; 3], ViewmodelError> {
    let mut out = [0.0_f32; 3];
    for value in &mut out {
        *value = fields
            .next()
            .ok_or(ViewmodelError::InvalidObjAsset)?
            .parse()
            .map_err(|_| ViewmodelError::InvalidObjAsset)?;
        if !value.is_finite() {
            return Err(ViewmodelError::InvalidObjAsset);
        }
    }
    Ok(out)
}

/// Import the owner-authored geometry without altering the source OBJ/MTL.
/// Named groups retain separate magazine/slide animation and wolf-paw anchors.
fn build_owner_firearm_mesh(
    kind: ViewmodelKind,
    obj: &str,
    mtl: &str,
) -> Result<ViewmodelMesh, ViewmodelError> {
    let mut colors = std::collections::BTreeMap::new();
    let mut material = "";
    for line in mtl.lines() {
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("newmtl") => {
                material = fields.next().ok_or(ViewmodelError::InvalidObjAsset)?;
            }
            Some("Kd") => {
                let color = asset_triplet(fields)?;
                if material.is_empty() || color.iter().any(|v| !(0.0..=1.0).contains(v)) {
                    return Err(ViewmodelError::InvalidObjAsset);
                }
                colors.insert(material, color.map(|v| v * 0.8));
            }
            _ => {}
        }
    }

    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut grip = Vec::new();
    let mut support = Vec::new();
    let mut magazine = Vec::new();
    let mut bolt = Vec::new();
    let mut muzzle = Vec::new();
    let mut object = "";
    let mut material = "";
    for line in obj.lines() {
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("v") => {
                if vertices.len() >= MAX_VIEWMODEL_TRIANGLES * 3 {
                    return Err(ViewmodelError::OutputBufferTooSmall);
                }
                vertices.push(transform_ak102_source_vertex(asset_triplet(fields)?));
            }
            Some("o" | "g") => {
                object = fields.next().ok_or(ViewmodelError::InvalidObjAsset)?;
            }
            Some("usemtl") => {
                material = fields.next().ok_or(ViewmodelError::InvalidObjAsset)?;
            }
            Some("f") => {
                let indices = fields
                    .map(|token| parse_obj_vertex_index(token, vertices.len()))
                    .collect::<Result<Vec<_>, _>>()?;
                if indices.len() < 3 {
                    return Err(ViewmodelError::InvalidObjAsset);
                }
                let base_color = *colors
                    .get(material)
                    .ok_or(ViewmodelError::InvalidObjAsset)?;
                let part = match object {
                    "magazine" => MeshPart::Magazine,
                    "charging_handle" => MeshPart::Bolt,
                    _ => MeshPart::Receiver,
                };
                for i in 1..indices.len() - 1 {
                    if triangles.len() >= MAX_VIEWMODEL_TRIANGLES - BLACK_WOLF_ARM_TRIANGLES {
                        return Err(ViewmodelError::OutputBufferTooSmall);
                    }
                    let points = [
                        vertices[indices[0]],
                        vertices[indices[i]],
                        vertices[indices[i + 1]],
                    ];
                    match object {
                        "pistol_grip" => grip.extend(points),
                        "handguard_low" => support.extend(points),
                        "magazine" => magazine.extend(points),
                        "charging_handle" => bolt.extend(points),
                        "barrel" | "muzzle" => muzzle.extend(points),
                        _ => {}
                    }
                    triangles.push(MeshTriangle {
                        points,
                        base_color,
                        uv: None,
                        part,
                    });
                }
            }
            _ => {}
        }
    }

    let (mag_lo, mag_hi) = contact_bounds(&magazine)?;
    let magazine_pivot = [(mag_lo[0] + mag_hi[0]) * 0.5, (mag_lo[1] + mag_hi[1]) * 0.5];
    let (bolt_lo, bolt_hi) = contact_bounds(&bolt)?;
    // The HD Mk14 group includes a long rod as well as the exposed knob.
    // Use the outermost face of the imported mesh for the visual hand target.
    let bolt_target = if kind == ViewmodelKind::Mk14 {
        let outer: Vec<_> = bolt
            .iter()
            .copied()
            .filter(|point| point[2] >= bolt_hi[2] - 0.015)
            .collect();
        let (lo, hi) = contact_bounds(&outer)?;
        [
            (lo[0] + hi[0]) * 0.5,
            (lo[1] + hi[1]) * 0.5,
            (lo[2] + hi[2]) * 0.5,
        ]
    } else {
        [
            (bolt_lo[0] + bolt_hi[0]) * 0.5,
            (bolt_lo[1] + bolt_hi[1]) * 0.5,
            0.0,
        ]
    };
    let (_, muzzle_hi) = contact_bounds(&muzzle)?;
    let muzzle_face: Vec<_> = muzzle
        .into_iter()
        .filter(|point| point[0] >= muzzle_hi[0] - 0.012)
        .collect();
    let (face_lo, face_hi) = contact_bounds(&muzzle_face)?;
    let (dzek_anchors, rest, dzek_grip_rotation, dzek_grip_scale) =
        anchor_black_wolf_arms(&mut triangles, &grip, &support)?;
    let (mag_x, _) = reload_reach(rest, [magazine_pivot[0], 0.0, 0.0], -0.34);
    let (bolt_x, bolt_y) = reload_reach(rest, bolt_target, 0.22);
    let support_bolt_side_shift =
        (kind == ViewmodelKind::Mk14).then_some(bolt_target[2] - rest[2] - 0.025);
    if triangles.len() > MAX_VIEWMODEL_TRIANGLES {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }

    Ok(ViewmodelMesh {
        triangles: triangles.into_boxed_slice(),
        muzzle_socket: [
            muzzle_hi[0],
            (face_lo[1] + face_hi[1]) * 0.5,
            (face_lo[2] + face_hi[2]) * 0.5,
        ],
        magazine_pivot,
        support_magazine_shift_x: mag_x,
        support_bolt_shift_x: bolt_x,
        support_bolt_shift_y: bolt_y,
        support_bolt_side_shift,
        dzek_anchors,
        dzek_grip_rotation,
        dzek_grip_scale,
        pistol_rig: match kind {
            ViewmodelKind::Makarov | ViewmodelKind::DesertEagle => Some(PistolRig {
                rest,
                magazine_contact: [magazine_pivot[0], mag_lo[1] - 0.025, mag_lo[2] - 0.015],
                slide_contact: [bolt_target[0], bolt_hi[1] + 0.015, bolt_lo[2] - 0.015],
                slide_travel: if kind == ViewmodelKind::Makarov {
                    0.10
                } else {
                    0.15
                },
                magazine_drop: (mag_hi[1] - mag_lo[1]) * 0.85,
            }),
            _ => None,
        },
    })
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
            uv: None,
            part: MeshPart::Receiver,
        });
    }
}

/// Append an outward-facing triangle to a weapon or operator sub-mesh.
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
        uv: None,
        part,
    });
}

const BLACK_WOLF_ARMS_B64: &str = include_str!("../assets/models/black_wolf/arms_v1.b64");
const BLACK_WOLF_ARM_RIGHT_TRIANGLES: usize = 461;
const BLACK_WOLF_ARM_LEFT_TRIANGLES: usize = 459;
const BLACK_WOLF_ARM_TRIANGLES: usize =
    BLACK_WOLF_ARM_RIGHT_TRIANGLES + BLACK_WOLF_ARM_LEFT_TRIANGLES;
const BLACK_WOLF_ARM_RECORD_BYTES: usize = 10;

// The foreground viewmodel fragment shader applies a 3.2x gain to every
// viewmodel material. Compensate only the imported wolf arms so their source
// charcoal fur and olive camouflage are not washed out; the AK finish is
// deliberately left untouched.
const BLACK_WOLF_ARM_VIEWMODEL_GAIN: f32 = 3.2;
const BLACK_WOLF_ARM_SHAPE_SCALE: f32 = 1.20;

fn compensate_black_wolf_arm_color(color: [f32; 3]) -> [f32; 3] {
    let compensation = 1.0 / BLACK_WOLF_ARM_VIEWMODEL_GAIN;
    [
        color[0] * compensation,
        color[1] * compensation,
        color[2] * compensation,
    ]
}

/// Use the darkest charcoal swatches already present in the supplied avatar
/// atlas for the fur. The original baked arm subset over-represented its
/// purple-grey highlight swatches, which looked grey under the bright FPS pass.
/// Olive camouflage swatches are deliberately returned unchanged.
fn black_wolf_arm_palette_color(rgb: [u8; 3]) -> [f32; 3] {
    let fur_rgb = match rgb {
        [23, 22, 27] => [8, 7, 10],
        [34, 32, 39] => [19, 18, 20],
        [48, 45, 55] => [30, 28, 32],
        [104, 100, 112] => [62, 59, 67],
        other => other,
    };
    compensate_black_wolf_arm_color(fur_rgb.map(|channel| f32::from(channel) / 255.0))
}

/// Expand the arm silhouette from its weapon-contact point. Keeping the
/// contact fixed preserves the grip and handguard alignment while giving the
/// sleeves and furry forearms more volume in the first-person frame.
fn expand_black_wolf_arm_point(point: [f32; 3], base: [f32; 3], anchor: [f32; 3]) -> [f32; 3] {
    [
        anchor[0] + (point[0] - base[0]) * BLACK_WOLF_ARM_SHAPE_SCALE,
        anchor[1] + (point[1] - base[1]) * BLACK_WOLF_ARM_SHAPE_SCALE,
        anchor[2] + (point[2] - base[2]) * BLACK_WOLF_ARM_SHAPE_SCALE,
    ]
}

/// Decode the small, self-contained base64 asset without adding a runtime dependency.
fn decode_arm_base64(input: &str) -> Result<Vec<u8>, ViewmodelError> {
    let mut output = Vec::with_capacity(input.len() * 3 / 4);
    let mut accumulator = 0_u32;
    let mut bits = 0_u32;

    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return Err(ViewmodelError::InvalidWolfArmAsset),
        };
        accumulator = (accumulator << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push((accumulator >> bits) as u8);
            accumulator &= (1_u32 << bits) - 1;
        }
    }

    if output.is_empty() || bits >= 6 {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }
    Ok(output)
}

/// Expand the compact LZSS stream used by the baked arm asset.
/// A set flag bit is a (distance, length) pair; a clear bit is one literal byte.
fn decompress_arm_lzss(input: &[u8]) -> Result<Vec<u8>, ViewmodelError> {
    if input.get(0..4) != Some(&b"BWZ1"[..]) || input.len() < 8 {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }
    let expected = u32::from_le_bytes([input[4], input[5], input[6], input[7]]) as usize;
    if expected == 0 || expected > 32 * 1024 {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }

    let mut cursor = 8;
    let mut output = Vec::with_capacity(expected);
    while output.len() < expected {
        let flags = *input
            .get(cursor)
            .ok_or(ViewmodelError::InvalidWolfArmAsset)?;
        cursor += 1;

        for bit in 0..8 {
            if output.len() >= expected {
                break;
            }
            if flags & (1 << bit) != 0 {
                let pair = input
                    .get(cursor..cursor + 2)
                    .ok_or(ViewmodelError::InvalidWolfArmAsset)?;
                cursor += 2;
                let code = u16::from_le_bytes([pair[0], pair[1]]);
                let distance = usize::from(code & 0x0fff) + 1;
                let length = usize::from(code >> 12) + 3;
                if distance > output.len() || output.len() + length > expected {
                    return Err(ViewmodelError::InvalidWolfArmAsset);
                }
                for _ in 0..length {
                    let source = output.len() - distance;
                    let byte = output[source];
                    output.push(byte);
                }
            } else {
                let literal = *input
                    .get(cursor)
                    .ok_or(ViewmodelError::InvalidWolfArmAsset)?;
                cursor += 1;
                output.push(literal);
            }
        }
    }

    if cursor != input.len() {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }
    Ok(output)
}

fn read_arm_u16(data: &[u8], cursor: &mut usize) -> Result<u16, ViewmodelError> {
    let end = (*cursor)
        .checked_add(2)
        .ok_or(ViewmodelError::InvalidWolfArmAsset)?;
    let bytes = data
        .get(*cursor..end)
        .ok_or(ViewmodelError::InvalidWolfArmAsset)?;
    *cursor = end;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_arm_f32(data: &[u8], cursor: &mut usize) -> Result<f32, ViewmodelError> {
    let end = (*cursor)
        .checked_add(4)
        .ok_or(ViewmodelError::InvalidWolfArmAsset)?;
    let bytes = data
        .get(*cursor..end)
        .ok_or(ViewmodelError::InvalidWolfArmAsset)?;
    *cursor = end;
    Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn decode_black_wolf_arm_mesh() -> Result<Vec<MeshTriangle>, ViewmodelError> {
    let compressed = decode_arm_base64(BLACK_WOLF_ARMS_B64)?;
    let data = decompress_arm_lzss(&compressed)?;
    if data.get(0..4) != Some(&b"BWAR"[..]) {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }

    let mut cursor = 4;
    let version = read_arm_u16(&data, &mut cursor)?;
    let right_count = usize::from(read_arm_u16(&data, &mut cursor)?);
    let left_count = usize::from(read_arm_u16(&data, &mut cursor)?);
    let palette_count = usize::from(
        *data
            .get(cursor)
            .ok_or(ViewmodelError::InvalidWolfArmAsset)?,
    );
    cursor += 1;

    if version != 1
        || right_count != BLACK_WOLF_ARM_RIGHT_TRIANGLES
        || left_count != BLACK_WOLF_ARM_LEFT_TRIANGLES
        || palette_count != 16
    {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }

    let mut minimum = [0.0_f32; 3];
    let mut scale = [0.0_f32; 3];
    for value in &mut minimum {
        *value = read_arm_f32(&data, &mut cursor)?;
    }
    for value in &mut scale {
        *value = read_arm_f32(&data, &mut cursor)?;
    }
    if minimum.iter().any(|value| !value.is_finite())
        || scale
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0)
    {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }

    let palette_bytes = palette_count * 3;
    let palette_data = data
        .get(cursor..cursor + palette_bytes)
        .ok_or(ViewmodelError::InvalidWolfArmAsset)?;
    cursor += palette_bytes;
    let palette = palette_data
        .chunks_exact(3)
        .map(|rgb| black_wolf_arm_palette_color([rgb[0], rgb[1], rgb[2]]))
        .collect::<Vec<_>>();

    let expected_records = right_count + left_count;
    if data.len() != cursor + expected_records * BLACK_WOLF_ARM_RECORD_BYTES {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }

    let mut triangles = Vec::with_capacity(BLACK_WOLF_ARM_TRIANGLES);
    for (part, count) in [
        (MeshPart::GripPaw, right_count),
        (MeshPart::SupportPaw, left_count),
    ] {
        for _ in 0..count {
            let mut points = [[0.0_f32; 3]; 3];
            for point in &mut points {
                for axis in 0..3 {
                    let quantized = f32::from(
                        *data
                            .get(cursor)
                            .ok_or(ViewmodelError::InvalidWolfArmAsset)?,
                    );
                    cursor += 1;
                    point[axis] = minimum[axis] + quantized * scale[axis];
                }
            }
            let color_index = usize::from(
                *data
                    .get(cursor)
                    .ok_or(ViewmodelError::InvalidWolfArmAsset)?,
            );
            cursor += 1;
            let base_color = *palette
                .get(color_index)
                .ok_or(ViewmodelError::InvalidWolfArmAsset)?;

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
            let normal_length_squared =
                normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
            if !points.iter().flatten().all(|value| value.is_finite())
                || normal_length_squared <= 1.0e-10
            {
                return Err(ViewmodelError::InvalidWolfArmAsset);
            }

            triangles.push(MeshTriangle {
                points,
                base_color,
                uv: None,
                part,
            });
        }
    }

    if cursor != data.len() || triangles.len() != BLACK_WOLF_ARM_TRIANGLES {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }
    Ok(triangles)
}

fn append_black_wolf_arms(triangles: &mut Vec<MeshTriangle>) -> Result<(), ViewmodelError> {
    let arms = BLACK_WOLF_ARM_MESH.get_or_init(decode_black_wolf_arm_mesh);
    triangles.extend_from_slice(arms.as_ref().map_err(|error| *error)?);
    Ok(())
}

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

/// Derive both contact targets from named parts of the imported OBJ.
/// The source pistol grip and underside of the fore-end are authoritative;
/// the old procedural-rifle paw offsets are not.
fn contact_bounds(points: &[[f32; 3]]) -> Result<([f32; 3], [f32; 3]), ViewmodelError> {
    if points.is_empty() {
        return Err(ViewmodelError::InvalidObjAsset);
    }
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for p in points {
        for axis in 0..3 {
            if !p[axis].is_finite() {
                return Err(ViewmodelError::InvalidObjAsset);
            }
            lo[axis] = lo[axis].min(p[axis]);
            hi[axis] = hi[axis].max(p[axis]);
        }
    }
    Ok((lo, hi))
}

// New-avatar anchors, legacy support rest, grip rotation and contact scale.
type DzekArmContacts = ([[f32; 3]; 2], [f32; 3], f32, f32);

fn anchor_black_wolf_arms(
    triangles: &mut Vec<MeshTriangle>,
    grip: &[[f32; 3]],
    fore_end: &[[f32; 3]],
) -> Result<DzekArmContacts, ViewmodelError> {
    let (glo, ghi) = contact_bounds(grip)?;
    let (flo, fhi) = contact_bounds(fore_end)?;
    // Contact faces of the actual model, with pads just outside the metal/polymer.
    let right_target = [
        (glo[0] + ghi[0]) * 0.5,
        glo[1] + (ghi[1] - glo[1]) * 0.32,
        glo[2] - 0.010,
    ];
    let left_target = [(flo[0] + fhi[0]) * 0.5, flo[1] - 0.025, flo[2] - 0.015];
    let start = triangles.len();
    append_black_wolf_arms(triangles)?;
    for tri in &mut triangles[start..] {
        let target = match tri.part {
            MeshPart::GripPaw => Some((right_target, [-0.40, -0.58, -0.425])),
            MeshPart::SupportPaw => Some((left_target, [0.65, -0.12, -0.41])),
            _ => None,
        };
        if let Some((anchor, base)) = target {
            for point in &mut tri.points {
                *point = expand_black_wolf_arm_point(*point, base, anchor);
            }
        }
    }
    // Fit the owner's finger row (index to ring) along each actual grip
    // rather than the universal rifle pose. Measure the top/bottom center
    // from named geometry, independent of the gun's total dimensions.
    let span = (ghi[1] - glo[1]).max(0.001);
    let edge = |top: bool| {
        let mut sum = 0.0;
        let mut count = 0;
        for point in grip {
            if if top {
                point[1] >= ghi[1] - span * 0.20
            } else {
                point[1] <= glo[1] + span * 0.20
            } {
                sum += point[0];
                count += 1;
            }
        }
        if count > 0 {
            sum / count as f32
        } else {
            right_target[0]
        }
    };
    let top_x = edge(true);
    let bottom_x = edge(false);
    let direction = (-span).atan2(bottom_x - top_x);
    let rotation = (direction - (-0.760_f32).atan2(0.650)).clamp(-1.35, -0.25);
    let right_scale = ((ghi[2] - glo[2] + 0.035) / 0.269).clamp(0.54, 0.82);
    let dzek_right = [
        (top_x + bottom_x) * 0.5,
        glo[1] + span * 0.53,
        ghi[2] + 0.012,
    ];
    Ok((
        [dzek_right, left_target],
        left_target,
        rotation,
        right_scale,
    ))
}

fn reload_reach(rest: [f32; 3], target: [f32; 3], angle: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    let dx = rest[0] - 0.92;
    let dy = rest[1] + 0.44;
    (
        target[0] - (0.92 + dx * c - dy * s),
        target[1] - (-0.44 + dx * s + dy * c),
    )
}

/// Coordinate conversion for the authored graphite AK-102 OBJ source.
///
/// The OBJ uses X as weapon width, Y as up and Z from muzzle (-Z) to stock (+Z).
/// The FPS viewmodel contract is +X stock-to-muzzle, +Y up, +Z width. The
/// source dimensions are metres; 4.8 converts them to the existing model-space
/// scale used by the bodycam foreground projection.
const AK102_SOURCE_SCALE: f32 = 4.8;

fn transform_ak102_source_vertex(vertex: [f32; 3]) -> [f32; 3] {
    [
        -vertex[2] * AK102_SOURCE_SCALE,
        (vertex[1] - 0.02) * AK102_SOURCE_SCALE,
        vertex[0] * AK102_SOURCE_SCALE,
    ]
}

fn ak102_obj_material_color(material: &str) -> [f32; 3] {
    // Matte graphite/polymer and restrained steel, derived from the source MTL
    // diffuse values with a small reduction to match the project's dark finish.
    match material {
        "graphite" => [0.066, 0.070, 0.076],
        "polymer" => [0.039, 0.041, 0.044],
        "steel" => [0.125, 0.133, 0.140],
        _ => [0.060, 0.064, 0.070],
    }
}

fn ak102_obj_mesh_part(object: &str) -> MeshPart {
    if object == "charging_handle" {
        MeshPart::Bolt
    } else if object == "magazine" || object.starts_with("mag_rib") {
        MeshPart::Magazine
    } else {
        MeshPart::Receiver
    }
}

fn parse_obj_vertex_index(token: &str, vertex_count: usize) -> Result<usize, ViewmodelError> {
    let raw = token
        .split('/')
        .next()
        .ok_or(ViewmodelError::InvalidObjAsset)?
        .parse::<isize>()
        .map_err(|_| ViewmodelError::InvalidObjAsset)?;
    let index = if raw > 0 {
        raw - 1
    } else if raw < 0 {
        vertex_count as isize + raw
    } else {
        return Err(ViewmodelError::InvalidObjAsset);
    };
    if index < 0 || index as usize >= vertex_count {
        return Err(ViewmodelError::InvalidObjAsset);
    }
    Ok(index as usize)
}

fn build_ak102_imported_mesh() -> Result<ViewmodelMesh, ViewmodelError> {
    const SOURCE: &str = include_str!("../assets/models/ak102/ak102_v2.obj");
    let mut source_vertices: Vec<[f32; 3]> = Vec::with_capacity(1_100);
    let mut triangles = Vec::with_capacity(2_300);
    let mut object = String::new();
    let mut material = String::from("graphite");
    let mut magazine_points: Vec<[f32; 3]> = Vec::with_capacity(128);
    let mut grip_points = Vec::new();
    let mut fore_end_points = Vec::new();
    let mut bolt_points = Vec::new();
    let mut saw_magazine = false;
    let mut saw_charging_handle = false;

    for line in SOURCE.lines() {
        let mut fields = line.split_whitespace();
        let Some(kind) = fields.next() else {
            continue;
        };
        match kind {
            "v" => {
                let mut values = fields.map(str::parse::<f32>);
                let x = values
                    .next()
                    .ok_or(ViewmodelError::InvalidObjAsset)?
                    .map_err(|_| ViewmodelError::InvalidObjAsset)?;
                let y = values
                    .next()
                    .ok_or(ViewmodelError::InvalidObjAsset)?
                    .map_err(|_| ViewmodelError::InvalidObjAsset)?;
                let z = values
                    .next()
                    .ok_or(ViewmodelError::InvalidObjAsset)?
                    .map_err(|_| ViewmodelError::InvalidObjAsset)?;
                if !x.is_finite() || !y.is_finite() || !z.is_finite() {
                    return Err(ViewmodelError::InvalidObjAsset);
                }
                source_vertices.push([x, y, z]);
            }
            "o" | "g" => {
                object = fields.collect::<Vec<_>>().join("_");
            }
            "usemtl" => {
                material = fields.next().unwrap_or("graphite").to_owned();
            }
            "f" => {
                let indices = fields
                    .map(|token| parse_obj_vertex_index(token, source_vertices.len()))
                    .collect::<Result<Vec<_>, _>>()?;
                if indices.len() < 3 {
                    return Err(ViewmodelError::InvalidObjAsset);
                }
                let part = ak102_obj_mesh_part(&object);
                let base_color = ak102_obj_material_color(&material);
                if object == "magazine" || object.starts_with("mag_rib") {
                    saw_magazine = true;
                }
                if object == "charging_handle" {
                    saw_charging_handle = true;
                }

                // Triangulate polygon faces as a fan while preserving OBJ winding.
                for corner in 1..indices.len() - 1 {
                    let source = [
                        source_vertices[indices[0]],
                        source_vertices[indices[corner]],
                        source_vertices[indices[corner + 1]],
                    ];
                    let points = source.map(transform_ak102_source_vertex);
                    if points.iter().flatten().any(|value| !value.is_finite()) {
                        return Err(ViewmodelError::InvalidObjAsset);
                    }
                    if part == MeshPart::Magazine {
                        magazine_points.extend(points);
                    }
                    if object == "pistol_grip" {
                        grip_points.extend(points);
                    }
                    if object == "handguard_low" {
                        fore_end_points.extend(points);
                    }
                    if object == "charging_handle" {
                        bolt_points.extend(points);
                    }
                    triangles.push(MeshTriangle {
                        points,
                        base_color,
                        uv: None,
                        part,
                    });
                }
            }
            _ => {}
        }
    }

    if source_vertices.len() < 8
        || triangles.is_empty()
        || !saw_magazine
        || !saw_charging_handle
        || magazine_points.is_empty()
    {
        return Err(ViewmodelError::InvalidObjAsset);
    }

    let magazine_min_x = magazine_points
        .iter()
        .map(|p| p[0])
        .fold(f32::INFINITY, f32::min);
    let magazine_max_x = magazine_points
        .iter()
        .map(|p| p[0])
        .fold(f32::NEG_INFINITY, f32::max);
    let magazine_min_y = magazine_points
        .iter()
        .map(|p| p[1])
        .fold(f32::INFINITY, f32::min);
    let magazine_max_y = magazine_points
        .iter()
        .map(|p| p[1])
        .fold(f32::NEG_INFINITY, f32::max);

    let magazine_pivot = [
        (magazine_min_x + magazine_max_x) * 0.5,
        (magazine_min_y + magazine_max_y) * 0.5,
    ];

    // Add the existing bodycam-style compact weapon light as a separate
    // attached accessory. The source OBJ has the side rail but no flashlight;
    // keeping this small light preserves the established FPS silhouette.
    append_flashlight_box(
        &mut triangles,
        [1.16, -0.105, 0.148],
        [0.17, 0.038, 0.044],
        [0.024, 0.028, 0.032],
    );
    append_flashlight_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 1.28,
            end_x: 1.39,
            center_y: -0.105,
            center_z: 0.148,
            radius_y: 0.037,
            radius_z: 0.037,
            color: [0.045, 0.052, 0.060],
        },
    );
    append_flashlight_box(
        &mut triangles,
        [1.405, -0.105, 0.148],
        [0.018, 0.032, 0.032],
        [0.175, 0.188, 0.196],
    );

    // Keep the imported Black Wolf arms attached to the same viewmodel. The import
    // only replaces firearm geometry; hand anchors and support-arm reload motion
    // stay in model space and are uploaded in the same GPU stream.
    let (dzek_anchors, rest, dzek_grip_rotation, dzek_grip_scale) =
        anchor_black_wolf_arms(&mut triangles, &grip_points, &fore_end_points)?;
    let (mag_x, _) = reload_reach(rest, [magazine_pivot[0], 0.0, 0.0], -0.34);
    let (bolt_lo, bolt_hi) = contact_bounds(&bolt_points)?;
    let bolt_target = [
        (bolt_lo[0] + bolt_hi[0]) * 0.5,
        (bolt_lo[1] + bolt_hi[1]) * 0.5,
        0.0,
    ];
    let (bolt_x, bolt_y) = reload_reach(rest, bolt_target, 0.22);

    if triangles.len() > MAX_VIEWMODEL_TRIANGLES {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }

    Ok(ViewmodelMesh {
        triangles: triangles.into_boxed_slice(),
        muzzle_socket: transform_ak102_source_vertex([0.0, 0.028, -0.520]),
        magazine_pivot,
        // The source magazine is farther forward than the old procedural proxy.
        // Keep the support paw on the handguard, then lower it into the new well.
        support_magazine_shift_x: mag_x,
        support_bolt_shift_x: bolt_x,
        support_bolt_shift_y: bolt_y,
        support_bolt_side_shift: None,
        pistol_rig: None,
        dzek_anchors,
        dzek_grip_rotation,
        dzek_grip_scale,
    })
}

/// Prefer the authored, named-part OBJ mesh. The procedural implementation
/// remains a defensive fallback if a future asset update is malformed.
fn build_ak102_mesh() -> Result<ViewmodelMesh, ViewmodelError> {
    match build_ak102_imported_mesh() {
        Ok(mesh) => Ok(mesh),
        Err(_) => build_ak102_mesh_procedural(),
    }
}

/// Build a self-contained AK-102-style viewmodel from original low-poly primitives.
/// Local +X points from stock to muzzle, +Y is up, and +Z is weapon width.
fn build_ak102_mesh_procedural() -> Result<ViewmodelMesh, ViewmodelError> {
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
        &mut triangles,
        [-0.08, 0.055, 0.0],
        [0.69, 0.165, 0.155],
        0.0,
        RECEIVER,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.10, 0.235, 0.0],
        [0.57, 0.070, 0.142],
        0.0,
        UPPER_STEEL,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [0.54, 0.125, 0.0],
        [0.31, 0.102, 0.145],
        0.0,
        RECEIVER,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.66, 0.105, 0.0],
        [0.23, 0.155, 0.142],
        0.0,
        RECEIVER,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.10, -0.105, 0.0],
        [0.45, 0.052, 0.132],
        0.0,
        DARK,
        MeshPart::Receiver,
    );

    // Barrel sits on the receiver axis and terminates exactly at the muzzle socket.
    append_weapon_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 0.70,
            end_x: 2.13,
            center_y: 0.235,
            center_z: 0.0,
            radius_y: 0.039,
            radius_z: 0.039,
            color: UPPER_STEEL,
        },
    );

    // Pistol grip, stippled side panels and a guarded trigger opening.
    append_weapon_box_part(
        &mut triangles,
        [-0.405, -0.315, 0.0],
        [0.118, 0.225, 0.108],
        -0.22,
        POLYMER,
        MeshPart::Receiver,
    );
    for side in [-1.0_f32, 1.0_f32] {
        append_weapon_box_part(
            &mut triangles,
            [-0.405, -0.325, side * 0.111],
            [0.078, 0.145, 0.009],
            -0.22,
            DARK,
            MeshPart::Receiver,
        );
    }
    append_weapon_box_part(
        &mut triangles,
        [-0.235, -0.205, -0.133],
        [0.145, 0.018, 0.010],
        0.0,
        DARK,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.105, -0.285, -0.133],
        [0.018, 0.082, 0.010],
        0.0,
        DARK,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.365, -0.365, -0.133],
        [0.018, 0.082, 0.010],
        0.0,
        DARK,
        MeshPart::Receiver,
    );

    // Continuous stock tang, adjustable polymer stock and butt pad.
    append_weapon_box_part(
        &mut triangles,
        [-0.98, -0.025, 0.0],
        [0.33, 0.072, 0.080],
        0.12,
        DARK,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-1.33, -0.115, 0.0],
        [0.23, 0.132, 0.132],
        0.0,
        POLYMER,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-1.575, -0.115, 0.0],
        [0.045, 0.158, 0.142],
        0.0,
        DARK,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-1.33, 0.032, 0.0],
        [0.14, 0.025, 0.105],
        0.0,
        POLYMER,
        MeshPart::Receiver,
    );

    // Curved 30-round polymer magazine: three overlapping sections form a
    // shallow rearward curve while remaining one independently animated part.
    append_weapon_box_part(
        &mut triangles,
        [0.040, -0.365, 0.0],
        [0.184, 0.112, 0.126],
        -0.015,
        MAGAZINE,
        MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles,
        [0.005, -0.555, 0.0],
        [0.169, 0.122, 0.116],
        -0.105,
        POLYMER,
        MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.050, -0.735, 0.0],
        [0.145, 0.052, 0.109],
        -0.105,
        DARK,
        MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles,
        [0.045, -0.255, 0.0],
        [0.155, 0.026, 0.118],
        0.0,
        UPPER_STEEL,
        MeshPart::Magazine,
    );

    // Separate bolt carrier and left-side charging handle for reload/fire animation.
    append_weapon_box_part(
        &mut triangles,
        [-0.145, 0.305, 0.0],
        [0.315, 0.026, 0.091],
        0.0,
        BOLT,
        MeshPart::Bolt,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.405, 0.292, -0.150],
        [0.070, 0.035, 0.050],
        0.0,
        UPPER_STEEL,
        MeshPart::Bolt,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.405, 0.292, -0.196],
        [0.035, 0.028, 0.026],
        0.0,
        DARK,
        MeshPart::Bolt,
    );

    append_ak102_detail_geometry(&mut triangles);
    append_black_wolf_arms(&mut triangles)?;
    let dzek_anchors = [[-0.405, -0.315, 0.12], [0.65, -0.12, -0.30]];
    let dzek_grip_rotation = -0.93;
    let dzek_grip_scale = 0.72;
    Ok(ViewmodelMesh {
        triangles: triangles.into_boxed_slice(),
        muzzle_socket: [2.397, 0.235, 0.0],
        magazine_pivot: [0.02, -0.29],
        support_magazine_shift_x: -0.67,
        support_bolt_shift_x: -0.98,
        support_bolt_shift_y: 0.43,
        support_bolt_side_shift: None,
        pistol_rig: None,
        dzek_anchors,
        dzek_grip_rotation,
        dzek_grip_scale,
    })
}

/// Build the Saiga-12 as a separate shotgun silhouette rather than deforming
/// the AK receiver. It shares only the operator's hand rig and local-axis contract.
fn build_saiga12_mesh() -> Result<ViewmodelMesh, ViewmodelError> {
    match build_saiga12_imported_mesh() {
        Ok(mesh) => Ok(mesh),
        Err(_) => build_saiga12_mesh_procedural(),
    }
}

/// Load the user-supplied, named-part graphite Saiga-12 OBJ and keep its
/// magazine/charging handle independently animated by the shared Rust rig.
fn build_saiga12_imported_mesh() -> Result<ViewmodelMesh, ViewmodelError> {
    const SOURCE: &str = include_str!("../assets/models/saiga12/saiga12.obj");
    let mut source_vertices: Vec<[f32; 3]> = Vec::with_capacity(400);
    let mut triangles = Vec::with_capacity(760);
    let mut object = String::new();
    let mut material = String::from("graphite");
    let mut magazine_points: Vec<[f32; 3]> = Vec::with_capacity(132);
    let mut grip_points = Vec::new();
    let mut fore_end_points = Vec::new();
    let mut bolt_points = Vec::new();
    let mut saw_magazine = false;
    let mut saw_charging_handle = false;

    for line in SOURCE.lines() {
        let mut fields = line.split_whitespace();
        let Some(kind) = fields.next() else {
            continue;
        };
        match kind {
            "v" => {
                let mut values = fields.map(str::parse::<f32>);
                let x = values
                    .next()
                    .ok_or(ViewmodelError::InvalidObjAsset)?
                    .map_err(|_| ViewmodelError::InvalidObjAsset)?;
                let y = values
                    .next()
                    .ok_or(ViewmodelError::InvalidObjAsset)?
                    .map_err(|_| ViewmodelError::InvalidObjAsset)?;
                let z = values
                    .next()
                    .ok_or(ViewmodelError::InvalidObjAsset)?
                    .map_err(|_| ViewmodelError::InvalidObjAsset)?;
                if !x.is_finite() || !y.is_finite() || !z.is_finite() {
                    return Err(ViewmodelError::InvalidObjAsset);
                }
                source_vertices.push([x, y, z]);
            }
            "o" | "g" => {
                object = fields.collect::<Vec<_>>().join("_");
            }
            "usemtl" => {
                material = fields.next().unwrap_or("graphite").to_owned();
            }
            "f" => {
                let indices = fields
                    .map(|token| parse_obj_vertex_index(token, source_vertices.len()))
                    .collect::<Result<Vec<_>, _>>()?;
                if indices.len() < 3 {
                    return Err(ViewmodelError::InvalidObjAsset);
                }

                let part = saiga12_obj_mesh_part(&object);
                let base_color = saiga12_obj_material_color(&material);
                if object == "magazine" {
                    saw_magazine = true;
                }
                if object == "charging_handle" {
                    saw_charging_handle = true;
                }

                // Triangulate polygon faces as a fan, preserving source winding.
                for corner in 1..indices.len() - 1 {
                    let source = [
                        source_vertices[indices[0]],
                        source_vertices[indices[corner]],
                        source_vertices[indices[corner + 1]],
                    ];
                    let points = source.map(transform_saiga12_source_vertex);
                    if points.iter().flatten().any(|value| !value.is_finite()) {
                        return Err(ViewmodelError::InvalidObjAsset);
                    }
                    if part == MeshPart::Magazine {
                        magazine_points.extend(points);
                    }
                    if object == "pistol_grip" {
                        grip_points.extend(points);
                    }
                    if object == "handguard_low" {
                        fore_end_points.extend(points);
                    }
                    if object == "charging_handle" {
                        bolt_points.extend(points);
                    }
                    triangles.push(MeshTriangle {
                        points,
                        base_color,
                        uv: None,
                        part,
                    });
                }
            }
            _ => {}
        }
    }

    if source_vertices.len() != 380
        || triangles.len() != 684
        || !saw_magazine
        || !saw_charging_handle
        || magazine_points.is_empty()
    {
        return Err(ViewmodelError::InvalidObjAsset);
    }

    let magazine_min_x = magazine_points
        .iter()
        .map(|point| point[0])
        .fold(f32::INFINITY, f32::min);
    let magazine_max_x = magazine_points
        .iter()
        .map(|point| point[0])
        .fold(f32::NEG_INFINITY, f32::max);
    let magazine_min_y = magazine_points
        .iter()
        .map(|point| point[1])
        .fold(f32::INFINITY, f32::min);
    let magazine_max_y = magazine_points
        .iter()
        .map(|point| point[1])
        .fold(f32::NEG_INFINITY, f32::max);
    let magazine_pivot = [
        (magazine_min_x + magazine_max_x) * 0.5,
        (magazine_min_y + magazine_max_y) * 0.5,
    ];

    // The authored model has no mounted light. Keep the game's existing
    // compact rail light as an attached viewmodel component.
    append_flashlight_box(
        &mut triangles,
        [0.88, 0.105, 0.190],
        [0.11, 0.032, 0.060],
        [0.024, 0.029, 0.034],
    );
    append_flashlight_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 0.98,
            end_x: 1.22,
            center_y: 0.105,
            center_z: 0.205,
            radius_y: 0.047,
            radius_z: 0.047,
            color: [0.039, 0.046, 0.052],
        },
    );

    let (dzek_anchors, rest, dzek_grip_rotation, dzek_grip_scale) =
        anchor_black_wolf_arms(&mut triangles, &grip_points, &fore_end_points)?;
    let (mag_x, _) = reload_reach(rest, [magazine_pivot[0], 0.0, 0.0], -0.34);
    let (bolt_lo, bolt_hi) = contact_bounds(&bolt_points)?;
    let bolt_target = [
        (bolt_lo[0] + bolt_hi[0]) * 0.5,
        (bolt_lo[1] + bolt_hi[1]) * 0.5,
        0.0,
    ];
    let (bolt_x, bolt_y) = reload_reach(rest, bolt_target, 0.22);

    if triangles.len() > MAX_VIEWMODEL_TRIANGLES {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }

    Ok(ViewmodelMesh {
        triangles: triangles.into_boxed_slice(),
        muzzle_socket: transform_saiga12_source_vertex([0.0, 0.028, -0.640]),
        magazine_pivot,
        support_magazine_shift_x: mag_x,
        support_bolt_shift_x: bolt_x,
        support_bolt_shift_y: bolt_y,
        support_bolt_side_shift: None,
        pistol_rig: None,
        dzek_anchors,
        dzek_grip_rotation,
        dzek_grip_scale,
    })
}

/// The OBJ uses X as weapon width, Y as up and Z from muzzle (-Z) to stock
/// (+Z). Convert to the shared +X stock-to-muzzle, +Y up, +Z width contract.
const SAIGA12_SOURCE_SCALE: f32 = 4.8;

fn transform_saiga12_source_vertex(vertex: [f32; 3]) -> [f32; 3] {
    [
        -vertex[2] * SAIGA12_SOURCE_SCALE,
        (vertex[1] - 0.02) * SAIGA12_SOURCE_SCALE,
        vertex[0] * SAIGA12_SOURCE_SCALE,
    ]
}

fn saiga12_obj_material_color(material: &str) -> [f32; 3] {
    // Darkened diffuse values from the supplied saiga12.mtl to retain the
    // game's graphite/polymer palette under the bright foreground pass.
    match material {
        "graphite" => [0.066, 0.070, 0.076],
        "polymer" => [0.039, 0.041, 0.044],
        "steel" => [0.125, 0.133, 0.140],
        _ => [0.060, 0.064, 0.070],
    }
}

fn saiga12_obj_mesh_part(object: &str) -> MeshPart {
    if object == "charging_handle" {
        MeshPart::Bolt
    } else if object == "magazine" {
        MeshPart::Magazine
    } else {
        MeshPart::Receiver
    }
}

fn build_saiga12_mesh_procedural() -> Result<ViewmodelMesh, ViewmodelError> {
    const RECEIVER: [f32; 3] = [0.075, 0.085, 0.094];
    const STEEL: [f32; 3] = [0.125, 0.139, 0.150];
    const POLYMER: [f32; 3] = [0.026, 0.031, 0.037];
    const DARK: [f32; 3] = [0.039, 0.046, 0.052];
    const MAGAZINE: [f32; 3] = [0.030, 0.037, 0.044];

    let mut triangles = Vec::with_capacity(2_600);

    // Wider shotgun receiver and raised cover.
    append_weapon_box_part(
        &mut triangles,
        [-0.08, 0.075, 0.0],
        [0.73, 0.190, 0.174],
        0.0,
        RECEIVER,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.12, 0.292, 0.0],
        [0.58, 0.074, 0.156],
        0.0,
        STEEL,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [0.58, 0.105, 0.0],
        [0.33, 0.135, 0.170],
        0.0,
        RECEIVER,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.67, 0.105, 0.0],
        [0.22, 0.165, 0.150],
        0.0,
        RECEIVER,
        MeshPart::Receiver,
    );

    // Saiga's visibly heavier barrel and short gas block.
    append_weapon_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 0.92,
            end_x: 2.32,
            center_y: 0.205,
            center_z: 0.0,
            radius_y: 0.080,
            radius_z: 0.080,
            color: STEEL,
        },
    );
    append_weapon_box_part(
        &mut triangles,
        [1.20, 0.205, 0.0],
        [0.12, 0.125, 0.108],
        0.0,
        DARK,
        MeshPart::Receiver,
    );
    append_weapon_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 2.31,
            end_x: 2.47,
            center_y: 0.205,
            center_z: 0.0,
            radius_y: 0.098,
            radius_z: 0.098,
            color: DARK,
        },
    );

    // Long AK-pattern furniture adapted for a 12-gauge fore-end.
    append_weapon_box_part(
        &mut triangles,
        [0.70, 0.135, 0.0],
        [0.48, 0.125, 0.182],
        0.0,
        POLYMER,
        MeshPart::Receiver,
    );
    for rib in 0..8 {
        let x = 0.36 + rib as f32 * 0.095;
        append_weapon_box_part(
            &mut triangles,
            [x, 0.270, 0.0],
            [0.020, 0.012, 0.174],
            0.0,
            STEEL,
            MeshPart::Receiver,
        );
    }
    append_weapon_box_part(
        &mut triangles,
        [1.38, 0.345, 0.0],
        [0.075, 0.105, 0.095],
        0.0,
        DARK,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [1.38, 0.455, 0.0],
        [0.018, 0.038, 0.018],
        0.0,
        STEEL,
        MeshPart::Receiver,
    );

    // Distinct straight 8-round detachable magazine.
    append_weapon_box_part(
        &mut triangles,
        [0.025, -0.405, 0.0],
        [0.184, 0.245, 0.145],
        0.0,
        MAGAZINE,
        MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles,
        [0.025, -0.665, 0.0],
        [0.174, 0.035, 0.140],
        0.0,
        DARK,
        MeshPart::Magazine,
    );
    append_weapon_box_part(
        &mut triangles,
        [0.025, -0.150, 0.0],
        [0.160, 0.025, 0.132],
        0.0,
        STEEL,
        MeshPart::Magazine,
    );

    // Oversized bolt carrier and side charging handle.
    append_weapon_box_part(
        &mut triangles,
        [-0.135, 0.342, 0.0],
        [0.335, 0.030, 0.105],
        0.0,
        STEEL,
        MeshPart::Bolt,
    );
    append_weapon_box_part(
        &mut triangles,
        [-0.405, 0.326, -0.170],
        [0.075, 0.040, 0.054],
        0.0,
        STEEL,
        MeshPart::Bolt,
    );

    // Shared grip, stock and compact weapon light. All attach to the same
    // receiver axis and move with the same bodycam transform as both paws.
    append_weapon_box_part(
        &mut triangles,
        [-0.405, -0.315, 0.0],
        [0.118, 0.225, 0.108],
        -0.22,
        POLYMER,
        MeshPart::Receiver,
    );
    for side in [-1.0_f32, 1.0_f32] {
        append_weapon_box_part(
            &mut triangles,
            [-0.405, -0.325, side * 0.111],
            [0.078, 0.145, 0.009],
            -0.22,
            DARK,
            MeshPart::Receiver,
        );
    }
    append_weapon_box_part(
        &mut triangles,
        [-0.98, -0.025, 0.0],
        [0.33, 0.072, 0.080],
        0.12,
        DARK,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-1.33, -0.115, 0.0],
        [0.23, 0.132, 0.132],
        0.0,
        POLYMER,
        MeshPart::Receiver,
    );
    append_weapon_box_part(
        &mut triangles,
        [-1.575, -0.115, 0.0],
        [0.045, 0.158, 0.142],
        0.0,
        DARK,
        MeshPart::Receiver,
    );

    append_flashlight_box(
        &mut triangles,
        [0.88, 0.105, 0.190],
        [0.11, 0.032, 0.060],
        [0.024, 0.029, 0.034],
    );
    append_flashlight_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 0.98,
            end_x: 1.22,
            center_y: 0.105,
            center_z: 0.205,
            radius_y: 0.047,
            radius_z: 0.047,
            color: DARK,
        },
    );
    append_flashlight_tube_x(
        &mut triangles,
        WeaponTubeX {
            start_x: 1.22,
            end_x: 1.26,
            center_y: 0.105,
            center_z: 0.205,
            radius_y: 0.040,
            radius_z: 0.040,
            color: STEEL,
        },
    );

    append_black_wolf_arms(&mut triangles)?;
    let dzek_anchors = [[-0.405, -0.315, 0.12], [0.65, -0.12, -0.30]];
    let dzek_grip_rotation = -0.93;
    let dzek_grip_scale = 0.72;
    Ok(ViewmodelMesh {
        triangles: triangles.into_boxed_slice(),
        muzzle_socket: [2.47, 0.205, 0.0],
        magazine_pivot: [0.02, -0.29],
        support_magazine_shift_x: -0.67,
        support_bolt_shift_x: -0.98,
        support_bolt_shift_y: 0.43,
        support_bolt_side_shift: None,
        pistol_rig: None,
        dzek_anchors,
        dzek_grip_rotation,
        dzek_grip_scale,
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

fn is_black_wolf_arm_part(part: MeshPart) -> bool {
    matches!(part, MeshPart::GripPaw | MeshPart::SupportPaw)
}

#[inline]
fn smooth_reload_edge(start: f32, end: f32, progress: f32) -> f32 {
    let value = ((progress - start) / (end - start).max(0.000_1)).clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

/// Animate the support paw through magazine handling and the final charging-handle
/// reach. The firing/grip paw remains planted on the pistol grip throughout.
#[cfg(test)]
fn animate_support_paw(point: [f32; 3], progress: f32) -> [f32; 3] {
    animate_support_paw_with_offsets(point, progress, -0.67, -0.98, 0.43)
}

fn animate_support_paw_with_offsets(
    mut point: [f32; 3],
    progress: f32,
    magazine_shift_x: f32,
    bolt_shift_x: f32,
    bolt_shift_y: f32,
) -> [f32; 3] {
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
    point[0] = pivot_x + relative_x * cosine - relative_y * sine
        + magazine_shift_x * magazine_reach
        + bolt_shift_x * bolt_reach;
    point[1] = pivot_y + relative_x * sine + relative_y * cosine - 0.24 * magazine_reach
        + bolt_shift_y * bolt_reach;
    point[2] += -0.055 * magazine_reach + 0.025 * bolt_reach;
    point
}

/// Apply the common animation and the optional model-specific side reach.
/// Only the Mk14 has a side shift; legacy viewmodels remain byte-identical.
fn animate_mesh_support_paw(point: [f32; 3], progress: f32, mesh: &ViewmodelMesh) -> [f32; 3] {
    if let Some(rig) = mesh.pistol_rig {
        return animate_pistol_support(point, progress, rig);
    }
    let mut point = animate_support_paw_with_offsets(
        point,
        progress,
        mesh.support_magazine_shift_x,
        mesh.support_bolt_shift_x,
        mesh.support_bolt_shift_y,
    );
    if let Some(side_shift) = mesh.support_bolt_side_shift {
        let progress = progress.clamp(0.0, 1.0);
        let reach = smooth_reload_edge(0.70, 0.80, progress)
            * (1.0 - smooth_reload_edge(0.87, 0.97, progress));
        point[0] += animate_charging_handle([0.0; 3], progress)[0] * reach;
        point[2] += side_shift * reach;
    }
    point
}

// Smooth presentation curves use the existing normalized reload timeline.
fn pistol_magazine_drop(progress: f32, rig: PistolRig) -> f32 {
    let out = smooth_reload_edge(0.12, 0.32, progress);
    let back = smooth_reload_edge(0.36, 0.52, progress);
    rig.magazine_drop * out * (1.0 - back)
}

fn pistol_slide_offset(progress: f32, rig: PistolRig) -> f32 {
    -rig.slide_travel
        * smooth_reload_edge(0.78, 0.86, progress)
        * (1.0 - smooth_reload_edge(0.90, 0.98, progress))
}

fn animate_pistol_support(mut point: [f32; 3], progress: f32, rig: PistolRig) -> [f32; 3] {
    let mag_weight =
        smooth_reload_edge(0.02, 0.12, progress) * (1.0 - smooth_reload_edge(0.53, 0.68, progress));
    let slide_weight =
        smooth_reload_edge(0.66, 0.78, progress) * (1.0 - smooth_reload_edge(0.98, 1.0, progress));
    let mut mag = rig.magazine_contact;
    mag[1] -= pistol_magazine_drop(progress, rig);
    let mut slide = rig.slide_contact;
    slide[0] += pistol_slide_offset(progress, rig);
    for axis in 0..3 {
        point[axis] += (mag[axis] - rig.rest[axis]) * mag_weight
            + (slide[axis] - rig.rest[axis]) * slide_weight;
    }
    point
}

fn animate_mesh_magazine(mut point: [f32; 3], progress: f32, mesh: &ViewmodelMesh) -> [f32; 3] {
    if let Some(rig) = mesh.pistol_rig {
        point[1] -= pistol_magazine_drop(progress, rig);
        point
    } else {
        animate_magazine_at_pivot(point, progress, mesh.magazine_pivot)
    }
}

fn animate_mesh_bolt(mut point: [f32; 3], pose: ViewmodelPose, mesh: &ViewmodelMesh) -> [f32; 3] {
    if let Some(rig) = mesh.pistol_rig {
        let phase = pose.bolt_cycle.clamp(0.0, 1.0);
        let shot = (core::f32::consts::PI * phase).sin().max(0.0);
        point[0] += pistol_slide_offset(pose.reload_progress, rig) - rig.slide_travel * shot;
        point
    } else {
        animate_firing_bolt(
            animate_charging_handle(point, pose.reload_progress),
            pose.bolt_cycle,
        )
    }
}

fn animate_magazine_at_pivot(mut point: [f32; 3], progress: f32, pivot: [f32; 2]) -> [f32; 3] {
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
    let center_x = pivot[0];
    let center_y = pivot[1];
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
    fn budget(models: &[ViewmodelKind]) -> Result<usize, ViewmodelError> {
        models.iter().try_fold(0, |max_count, &kind| {
            let extra = if kind.skinned() {
                0
            } else {
                scroll::EXTRA_TRIANGLES
            };
            Ok(max_count.max(
                kind.triangle_count()?
                    .max(black_wolf_dzek::triangle_count(kind)?)
                    + extra,
            ))
        })
    }

    // Bound concurrent cold callers to one helper. It never sees JNI or GL.
    static COUNT: OnceLock<Result<usize, ViewmodelError>> = OnceLock::new();
    *COUNT.get_or_init(|| {
        let models = &ViewmodelKind::ALL;
        if !cfg!(feature = "parallel-model-load") {
            return budget(models);
        }
        // Keep the larger Mk14 OBJ on the worker.
        let (first, second) = models.split_at(ViewmodelKind::Mk14 as usize);
        std::thread::scope(|scope| {
            let worker = std::thread::Builder::new()
                .name("wolf-model".into())
                .spawn_scoped(scope, || budget(second))
                .ok();
            let left = budget(first);
            // Always join. On spawn failure or unwind retry via the same caches.
            let right = worker
                .and_then(|job| job.join().ok())
                .unwrap_or_else(|| budget(second));
            Ok(left?.max(right?))
        })
    })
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
                    *point = animate_mesh_magazine(*point, pose.reload_progress, mesh);
                }
            }
            MeshPart::Bolt => {
                for point in &mut points {
                    *point = animate_mesh_bolt(*point, pose, mesh);
                }
            }
            MeshPart::Receiver | MeshPart::GripPaw | MeshPart::Flashlight => {}
            MeshPart::SupportPaw => {
                for point in &mut points {
                    *point = animate_mesh_support_paw(*point, pose.reload_progress, mesh);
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
/// Muzzle XYZ followed by ten column-major skin matrices (unused for OBJs).
pub const GPU_VIEWMODEL_METADATA_FLOATS: usize = 3 + 16 * jack_the_ripper::JOINTS;

/// Update only the small, animated tail of a persistent vertex buffer.
pub fn update_jack_palette(pose: ViewmodelPose, output: &mut [f32]) -> Result<(), ViewmodelError> {
    jack_the_ripper::write_palette(pose, output)
}

pub fn render_ak47_viewmodel_gpu(
    pose: ViewmodelPose,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    render_mesh_viewmodel_gpu(
        black_wolf_dzek::mesh_for(ViewmodelKind::Ak102, pose.avatar)?,
        pose,
        output,
    )
}

pub fn render_saiga12_viewmodel_gpu(
    pose: ViewmodelPose,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    render_mesh_viewmodel_gpu(
        black_wolf_dzek::mesh_for(ViewmodelKind::Saiga12, pose.avatar)?,
        pose,
        output,
    )
}

pub fn render_selected_viewmodel_gpu(
    kind: ViewmodelKind,
    pose: ViewmodelPose,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    match kind {
        ViewmodelKind::JackTheRipper | ViewmodelKind::Berserk | ViewmodelKind::Katana => {
            let count = if kind == ViewmodelKind::JackTheRipper {
                jack_the_ripper::render(pose, output)?
            } else {
                berserk::render(output)?
            };
            let count = if pose.avatar == ViewmodelAvatar::BlackWolfDzek {
                black_wolf_dzek::replace_skinned_arms(kind, count, output)?
            } else {
                count
            };
            if kind == ViewmodelKind::Katana {
                berserk::forge_katana(output, count);
                update_katana_palette(0., false, output)?;
            }
            Ok(count)
        }
        _ => render_mesh_viewmodel_gpu(black_wolf_dzek::mesh_for(kind, pose.avatar)?, pose, output),
    }
}

/// Render a scroll with the existing wolf paw. A blade lowers out of view;
/// an in-progress reload takes precedence.
pub fn render_scroll_viewmodel_gpu(
    kind: ViewmodelKind,
    pose: ViewmodelPose,
    visual: &scroll::ScrollVisual,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    if pose.reload_progress > 0.0 {
        return Err(ViewmodelError::UnsupportedScrollRig);
    }
    visual.validate()?;
    let hands_only = kind.skinned();
    let rig = if hands_only {
        ViewmodelKind::Ak102
    } else {
        kind
    };
    render_mesh_viewmodel_gpu_inner(
        black_wolf_dzek::mesh_for(rig, pose.avatar)?,
        pose,
        Some(visual),
        None,
        hands_only,
        [1.; 3],
        output,
    )
}

/// Procedural consumable geometry reuses the existing foreground packet.
pub fn render_drink_viewmodel_gpu(
    kind: ViewmodelKind,
    pose: ViewmodelPose,
    visual: &drink::DrinkVisual,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    if pose.reload_progress > 0.0 {
        return Err(ViewmodelError::UnsupportedScrollRig);
    }
    visual.validate()?;
    // A blade is lowered during the drink. Use the existing low-poly paw
    // geometry without emitting any part of the fallback firearm.
    let hands_only = kind.skinned();
    let rig = if hands_only {
        ViewmodelKind::Ak102
    } else {
        kind
    };
    render_mesh_viewmodel_gpu_inner(
        black_wolf_dzek::mesh_for(rig, pose.avatar)?,
        pose,
        None,
        Some(visual),
        hands_only,
        [1.; 3],
        output,
    )
}

/// Fixed-step spring offsets for the held weapon rig.
///
/// The world camera and aim ray stay immediate. Only the rifle/arms receive
/// this damped lag, so touch aiming never acquires hidden input latency.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewmodelLagOffsets {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub lateral: f32,
    pub vertical: f32,
    /// Positive distance toward the chest along the camera depth axis.
    pub rearward: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct SpringValue {
    position: f32,
    velocity: f32,
}

impl SpringValue {
    fn advance(&mut self, target: f32, dt: f32, stiffness: f32, damping: f32, limit: f32) {
        let acceleration = (target - self.position) * stiffness - self.velocity * damping;
        self.velocity += acceleration * dt;
        self.position += self.velocity * dt;
        if self.position > limit {
            self.position = limit;
            self.velocity = 0.0;
        } else if self.position < -limit {
            self.position = -limit;
            self.velocity = 0.0;
        }
    }
}

/// Deterministic bodycam weapon-lag state advanced by the Rust fixed-step loop.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BodycamViewmodelLag {
    previous_yaw: f32,
    previous_pitch: f32,
    initialized: bool,
    yaw: SpringValue,
    pitch: SpringValue,
    roll: SpringValue,
    lateral: SpringValue,
    vertical: SpringValue,
}

impl BodycamViewmodelLag {
    pub fn advance(
        &mut self,
        yaw_radians: f32,
        pitch_radians: f32,
        delta_seconds: f32,
    ) -> Result<(), ViewmodelError> {
        self.advance_weighted(yaw_radians, pitch_radians, delta_seconds, false)
    }

    fn advance_weighted(
        &mut self,
        yaw_radians: f32,
        pitch_radians: f32,
        delta_seconds: f32,
        heavy: bool,
    ) -> Result<(), ViewmodelError> {
        if !yaw_radians.is_finite()
            || !pitch_radians.is_finite()
            || !delta_seconds.is_finite()
            || delta_seconds <= 0.0
        {
            return Err(ViewmodelError::NonFinitePose);
        }
        if !self.initialized {
            self.previous_yaw = yaw_radians;
            self.previous_pitch = pitch_radians;
            self.initialized = true;
            return Ok(());
        }

        // Widen before subtracting: even finite f32 angles can overflow their
        // difference. Modulo avoids unbounded loops for large rotations.
        let mut yaw_delta =
            (f64::from(yaw_radians) - f64::from(self.previous_yaw)) % core::f64::consts::TAU;
        if yaw_delta > core::f64::consts::PI {
            yaw_delta -= core::f64::consts::TAU;
        } else if yaw_delta < -core::f64::consts::PI {
            yaw_delta += core::f64::consts::TAU;
        }
        let pitch_delta = f64::from(pitch_radians) - f64::from(self.previous_pitch);
        self.previous_yaw = yaw_radians;
        self.previous_pitch = pitch_radians;

        // Divide before narrowing to avoid 0 * infinity for tiny positive dt.
        let yaw_rate = (yaw_delta / f64::from(delta_seconds)) as f32;
        let pitch_rate = (pitch_delta / f64::from(delta_seconds)) as f32;
        let stiffness = if heavy { 0.58 } else { 1.0 };
        let damping = if heavy { 0.76 } else { 1.0 };
        let weight = if heavy { 1.28 } else { 1.0 };
        self.yaw.advance(
            (yaw_rate * 0.028 * weight).clamp(-0.105, 0.105),
            delta_seconds,
            118.0 * stiffness,
            21.0 * damping,
            0.105,
        );
        self.pitch.advance(
            (-pitch_rate * 0.024 * weight).clamp(-0.075, 0.075),
            delta_seconds,
            108.0 * stiffness,
            19.0 * damping,
            0.075,
        );
        self.roll.advance(
            (-yaw_rate * 0.014 * weight).clamp(-0.055, 0.055),
            delta_seconds,
            92.0 * stiffness,
            17.0 * damping,
            0.055,
        );
        self.lateral.advance(
            (-yaw_rate * 0.0045 * weight).clamp(-0.035, 0.035),
            delta_seconds,
            96.0 * stiffness,
            18.0 * damping,
            0.035,
        );
        self.vertical.advance(
            (-pitch_rate * 0.0035 * weight).clamp(-0.025, 0.025),
            delta_seconds,
            96.0 * stiffness,
            18.0 * damping,
            0.025,
        );
        Ok(())
    }

    pub const fn offsets(self) -> ViewmodelLagOffsets {
        ViewmodelLagOffsets {
            yaw: self.yaw.position,
            pitch: self.pitch.position,
            roll: self.roll.position,
            lateral: self.lateral.position,
            vertical: self.vertical.position,
            rearward: 0.0,
        }
    }
}

/// Shared world-space output for the foreground weapon and its muzzle/light sockets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodycamViewmodelTransform {
    /// Column-major OpenGL model matrix, identical for rifle and both wolf paws.
    pub matrix: [f32; 16],
    pub muzzle_position: Vec3,
    pub flashlight_position: Vec3,
    pub flashlight_direction: Vec3,
}

/// Build the close lower-right bodycam weapon transform in Rust.
///
/// This is the single transform used by the renderer and the projectile muzzle
/// socket. The Android GLES layer only uploads the resulting matrix and draws it.
pub fn bodycam_viewmodel_transform(
    camera: CameraPose,
    camera_roll: f32,
    camera_offset_x: f32,
    active_saiga12: bool,
    pose: ViewmodelPose,
    lag: ViewmodelLagOffsets,
) -> Result<BodycamViewmodelTransform, ViewmodelError> {
    bodycam_viewmodel_transform_for(
        camera,
        camera_roll,
        camera_offset_x,
        if active_saiga12 {
            ViewmodelKind::Saiga12
        } else {
            ViewmodelKind::Ak102
        },
        pose,
        lag,
    )
}

pub fn bodycam_viewmodel_transform_for(
    camera: CameraPose,
    camera_roll: f32,
    camera_offset_x: f32,
    kind: ViewmodelKind,
    pose: ViewmodelPose,
    lag: ViewmodelLagOffsets,
) -> Result<BodycamViewmodelTransform, ViewmodelError> {
    let active_saiga12 = kind == ViewmodelKind::Saiga12;
    let jack = kind == ViewmodelKind::JackTheRipper;
    let blade = kind.blade();
    let load = if jack && pose.shot_elapsed.is_none() {
        (pose.reload_progress.clamp(0.0, 1.0) * std::f32::consts::PI).sin()
    } else {
        0.0
    };
    let values = [
        camera.position.x,
        camera.position.y,
        camera.position.z,
        camera.yaw_radians,
        camera.pitch_radians,
        camera_roll,
        camera_offset_x,
        pose.recoil,
        pose.bob_phase,
        pose.camera_pitch,
        pose.camera_yaw_sway,
        lag.yaw,
        lag.pitch,
        lag.roll,
        lag.lateral,
        lag.vertical,
        lag.rearward,
        pose.idle_seconds,
        pose.shot_elapsed.unwrap_or(0.0),
        load,
    ];
    if values.iter().any(|value| !value.is_finite()) {
        return Err(ViewmodelError::NonFinitePose);
    }

    let basis = camera.basis();
    let forward = basis.forward;
    let up =
        normalize3(rotate3(basis.up, forward, camera_roll)).ok_or(ViewmodelError::NonFinitePose)?;
    let right = normalize3(cross3(forward, up)).ok_or(ViewmodelError::NonFinitePose)?;
    let camera_position = add3(camera.position, scale3(right, camera_offset_x));

    // The GLB already contains recoil. Applying the legacy kick again
    // would lift the wolf head into the centre of the screen.
    let dzek = pose.avatar == ViewmodelAvatar::BlackWolfDzek;
    let recoil = if kind.skinned() || dzek {
        0.0
    } else {
        pose.recoil.clamp(0.0, 1.0)
    };
    let bob_x = if dzek {
        0.0
    } else {
        pose.bob_phase.sin() * 0.027
    };
    let bob_y = if dzek {
        0.0
    } else {
        (pose.bob_phase * 2.0).sin() * 0.022
    };
    let scale = match kind {
        ViewmodelKind::Saiga12 => 0.62,
        ViewmodelKind::Makarov | ViewmodelKind::DesertEagle => 0.78,
        ViewmodelKind::Mk14 => 0.62,
        ViewmodelKind::JackTheRipper => 1.84,
        ViewmodelKind::Berserk | ViewmodelKind::Katana => 1.35,
        ViewmodelKind::Ak102 => 0.78,
    };

    let weapon_position = add3(
        add3(
            add3(
                camera_position,
                scale3(
                    forward,
                    if blade {
                        0.24
                    } else if jack {
                        0.76
                    } else if active_saiga12 {
                        1.20
                    } else {
                        1.04
                    } - recoil * 0.16
                        - lag.rearward,
                ),
            ),
            scale3(
                right,
                (if blade {
                    0.265
                } else if jack {
                    0.38
                } else {
                    0.27
                }) + bob_x
                    + (if dzek {
                        0.0
                    } else {
                        pose.camera_yaw_sway * 0.10
                    })
                    + lag.lateral,
            ),
        ),
        scale3(
            up,
            (if blade {
                -0.10
            } else if jack {
                -0.37 - 0.055 * load
            } else if active_saiga12 {
                -0.20
            } else {
                -0.21
            }) + bob_y
                - recoil * 0.070
                + lag.vertical,
        ),
    );

    // The HUD reticle is exactly at the camera viewport centre. Keep the
    // visible +X bore on that same centre ray; a legacy +1.74 vertical offset
    // made the rendered barrel disagree with the reticle by several percent.
    let reticle_target = add3(camera_position, scale3(forward, 30.0));
    let reticle_forward =
        normalize3(sub3(reticle_target, weapon_position)).ok_or(ViewmodelError::NonFinitePose)?;
    let mut weapon_forward = rotate3(rotate3(reticle_forward, up, lag.yaw), right, lag.pitch);
    weapon_forward = normalize3(weapon_forward).ok_or(ViewmodelError::NonFinitePose)?;
    let mut weapon_up = rotate3(up, right, lag.pitch);
    weapon_up = rotate3(weapon_up, weapon_forward, lag.roll + load * 0.22);
    weapon_up = normalize3(sub3(
        weapon_up,
        scale3(weapon_forward, dot3(weapon_up, weapon_forward)),
    ))
    .ok_or(ViewmodelError::NonFinitePose)?;

    // The model's +X axis is the bore axis; no secondary lateral correction.
    let barrel_forward = weapon_forward;
    weapon_up = normalize3(sub3(
        weapon_up,
        scale3(barrel_forward, dot3(weapon_up, barrel_forward)),
    ))
    .ok_or(ViewmodelError::NonFinitePose)?;

    let kick_angle = recoil * 0.47;
    let (kick_sin, kick_cos) = kick_angle.sin_cos();
    let axis_x = scale3(
        add3(
            scale3(barrel_forward, kick_cos),
            scale3(weapon_up, kick_sin),
        ),
        scale,
    );
    let axis_y = scale3(
        sub3(
            scale3(weapon_up, kick_cos),
            scale3(barrel_forward, kick_sin),
        ),
        scale,
    );
    let axis_z = scale3(
        normalize3(cross3(axis_x, axis_y)).ok_or(ViewmodelError::NonFinitePose)?,
        scale,
    );

    let matrix = [
        axis_x.x,
        axis_x.y,
        axis_x.z,
        0.0,
        axis_y.x,
        axis_y.y,
        axis_y.z,
        0.0,
        axis_z.x,
        axis_z.y,
        axis_z.z,
        0.0,
        weapon_position.x,
        weapon_position.y,
        weapon_position.z,
        1.0,
    ];

    let socket = if blade {
        [0.; 3]
    } else if jack {
        jack_the_ripper::socket(pose)
    } else {
        selected_mesh(kind)?.muzzle_socket
    };
    let local_muzzle = Vec3::new(socket[0], socket[1], socket[2]);
    let muzzle_position = add3(
        add3(
            add3(weapon_position, scale3(axis_x, local_muzzle.x)),
            scale3(axis_y, local_muzzle.y),
        ),
        scale3(axis_z, local_muzzle.z),
    );
    let flashlight_position = if blade {
        camera_position
    } else if jack {
        muzzle_position
    } else {
        add3(
            add3(
                add3(weapon_position, scale3(axis_x, 1.23)),
                scale3(axis_y, 0.12),
            ),
            scale3(axis_z, 0.185),
        )
    };
    let flashlight_direction = normalize3(axis_x).ok_or(ViewmodelError::NonFinitePose)?;

    Ok(BodycamViewmodelTransform {
        matrix,
        muzzle_position,
        flashlight_position,
        flashlight_direction,
    })
}

fn add3(left: Vec3, right: Vec3) -> Vec3 {
    Vec3::new(left.x + right.x, left.y + right.y, left.z + right.z)
}

fn sub3(left: Vec3, right: Vec3) -> Vec3 {
    Vec3::new(left.x - right.x, left.y - right.y, left.z - right.z)
}

fn scale3(value: Vec3, amount: f32) -> Vec3 {
    Vec3::new(value.x * amount, value.y * amount, value.z * amount)
}

fn dot3(left: Vec3, right: Vec3) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

fn cross3(left: Vec3, right: Vec3) -> Vec3 {
    Vec3::new(
        left.y * right.z - left.z * right.y,
        left.z * right.x - left.x * right.z,
        left.x * right.y - left.y * right.x,
    )
}

fn normalize3(value: Vec3) -> Option<Vec3> {
    let length_squared = dot3(value, value);
    if !length_squared.is_finite() || length_squared <= f32::EPSILON {
        return None;
    }
    Some(scale3(value, length_squared.sqrt().recip()))
}

fn rotate3(value: Vec3, axis: Vec3, angle: f32) -> Vec3 {
    let (sin_angle, cos_angle) = angle.sin_cos();
    add3(
        add3(
            scale3(value, cos_angle),
            scale3(cross3(axis, value), sin_angle),
        ),
        scale3(axis, dot3(axis, value) * (1.0 - cos_angle)),
    )
}

impl ViewmodelPose {
    /// The only pose inputs that deform the model-space GLES vertex stream.
    /// Keep this key in sync with the per-part animations below. Camera/recoil
    /// matrices and muzzle flash are presented separately, even on cache hits.
    pub fn gpu_geometry_key(self) -> Result<[u32; 2], ViewmodelError> {
        if !self.recoil.is_finite()
            || !self.bob_phase.is_finite()
            || !self.camera_pitch.is_finite()
            || !self.camera_yaw_sway.is_finite()
            || !self.reload_progress.is_finite()
            || !self.bolt_cycle.is_finite()
            || !self.muzzle_flash.is_finite()
            || !self.idle_seconds.is_finite()
            || self.shot_elapsed.is_some_and(|t| !t.is_finite())
        {
            return Err(ViewmodelError::NonFinitePose);
        }
        Ok([self.reload_progress.to_bits(), self.bolt_cycle.to_bits()])
    }
}

fn render_mesh_viewmodel_gpu(
    mesh: &ViewmodelMesh,
    pose: ViewmodelPose,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    render_mesh_viewmodel_gpu_inner(mesh, pose, None, None, false, [1.; 3], output)
}

/// Dye only the authored arm groups on the standard firearm mesh. Geometry
/// revisions, reload anchors, muzzle metadata and gun materials are unchanged.
pub fn render_operator_firearm(
    kind: ViewmodelKind,
    pose: ViewmodelPose,
    gloves: [f32; 3],
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    let mesh = black_wolf_dzek::mesh_for(kind, pose.avatar)?;
    render_mesh_viewmodel_gpu_inner(mesh, pose, None, None, false, gloves, output)
}

fn render_mesh_viewmodel_gpu_inner(
    mesh: &ViewmodelMesh,
    pose: ViewmodelPose,
    scroll: Option<&scroll::ScrollVisual>,
    drink: Option<&drink::DrinkVisual>,
    hands_only: bool,
    gloves: [f32; 3],
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    pose.gpu_geometry_key()?;
    let extra = if scroll.is_some() {
        scroll::EXTRA_TRIANGLES
    } else if drink.is_some() {
        drink::EXTRA_TRIANGLES
    } else {
        0
    };
    let required = mesh
        .triangles
        .len()
        .checked_add(extra)
        .and_then(|count| count.checked_mul(3))
        .and_then(|count| count.checked_mul(GPU_VIEWMODEL_VERTEX_STRIDE))
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    let required_with_metadata = required
        .checked_add(GPU_VIEWMODEL_METADATA_FLOATS)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    if output.len() < required_with_metadata {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }
    output.fill(0.0);
    let mut paw_anchor: Option<[f32; 3]> = None;

    let mut triangle_count = 0;
    for triangle in &mesh.triangles {
        if hands_only && !matches!(triangle.part, MeshPart::SupportPaw | MeshPart::GripPaw) {
            continue;
        }
        let triangle_index = triangle_count;
        triangle_count += 1;
        let mut points = triangle.points;
        match triangle.part {
            MeshPart::Magazine => {
                for point in &mut points {
                    *point = animate_mesh_magazine(*point, pose.reload_progress, mesh);
                }
            }
            MeshPart::Bolt => {
                for point in &mut points {
                    *point = animate_mesh_bolt(*point, pose, mesh);
                }
            }
            MeshPart::Receiver | MeshPart::GripPaw | MeshPart::Flashlight => {}
            MeshPart::SupportPaw => {
                for point in &mut points {
                    *point = animate_mesh_support_paw(*point, pose.reload_progress, mesh);
                    if pose.avatar == ViewmodelAvatar::BlackWolfDzek && mesh.pistol_rig.is_some() {
                        let progress = pose.reload_progress;
                        let reach = scroll
                            .map(|v| v.reach)
                            .or_else(|| drink.map(|v| v.reach))
                            .unwrap_or_else(|| {
                                smooth_reload_edge(0.0, 0.12, progress)
                                    * (1.0 - smooth_reload_edge(0.98, 1.0, progress))
                            });
                        point[0] -= 0.28 * (1.0 - reach);
                        point[1] -= 1.05 * (1.0 - reach);
                        point[2] -= 0.15 * (1.0 - reach);
                    }
                    let shift = scroll
                        .map(|visual| visual.offset())
                        .or_else(|| drink.map(|visual| visual.offset()));
                    if let Some(shift) = shift {
                        if paw_anchor.map_or(true, |anchor| point[0] > anchor[0]) {
                            paw_anchor = Some(*point);
                        }
                        for axis in 0..3 {
                            point[axis] += shift[axis];
                        }
                    }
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
            let uv = triangle.uv.map_or([0.0; 2], |uv| uv[corner]);
            output[offset + 6..offset + 8].copy_from_slice(&uv);
            let dye = if is_black_wolf_arm_part(triangle.part) {
                gloves
            } else {
                [1.; 3]
            };
            output[offset + 8] = triangle.base_color[0] * dye[0];
            output[offset + 9] = triangle.base_color[1] * dye[1];
            output[offset + 10] = triangle.base_color[2] * dye[2];
            output[offset + 11] = 1.0;
        }
    }

    if let (Some(visual), Some(anchor)) = (scroll, paw_anchor) {
        let start = triangle_count * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
        triangle_count += visual.write_geometry(anchor, &mut output[start..]);
        illuminate_scroll_paw(mesh, visual, anchor, &mut output[..start]);
    } else if let (Some(visual), Some(anchor)) = (drink, paw_anchor) {
        let start = triangle_count * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
        triangle_count += visual.write_geometry(anchor, &mut output[start..]);
    }

    // Unskinned meshes only use the first three floats in the common tail.
    let metadata = output.len() - GPU_VIEWMODEL_METADATA_FLOATS;
    output[metadata..metadata + 3].copy_from_slice(&mesh.muzzle_socket);
    Ok(triangle_count)
}

/// Small local reflection of the runes on the fur, calculated on existing
/// support-paw vertices. No light entity, extra triangles or JNI frame fields.
fn illuminate_scroll_paw(
    mesh: &ViewmodelMesh,
    visual: &scroll::ScrollVisual,
    anchor: [f32; 3],
    vertices: &mut [f32],
) {
    let energy = visual.paper.iter().fold(0.0_f32, |maximum, cell| {
        maximum.max(cell.glow.max(cell.heat) * cell.alpha)
    }) * visual.reach;
    if energy <= 0.0 {
        return;
    }
    let light = visual.center(anchor);
    let triangle_stride = 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
    for (triangle, data) in mesh
        .triangles
        .iter()
        .zip(vertices.chunks_exact_mut(triangle_stride))
    {
        if triangle.part != MeshPart::SupportPaw {
            continue;
        }
        for vertex in data.chunks_exact_mut(GPU_VIEWMODEL_VERTEX_STRIDE) {
            let delta = [
                light[0] - vertex[0],
                light[1] - vertex[1],
                light[2] - vertex[2],
            ];
            let squared_distance = delta.iter().map(|v| v * v).sum::<f32>();
            let direction = normalize(delta);
            let facing =
                (vertex[3] * direction[0] + vertex[4] * direction[1] + vertex[5] * direction[2])
                    .max(0.0);
            let attenuation = (1.0 - squared_distance / 0.62_f32.powi(2)).max(0.0);
            let strength = energy * attenuation * (0.18 + 0.82 * facing) * 0.12;
            for (channel, tint) in vertex[8..11].iter_mut().zip(visual.tint) {
                *channel = (*channel + tint * strength).min(1.0);
            }
        }
    }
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
    #[test]
    fn concurrent_asset_queries_agree_with_all_cached_streams() {
        let sizes = std::thread::scope(|scope| {
            let other = scope.spawn(fps_viewmodel_triangle_count);
            (fps_viewmodel_triangle_count(), other.join().unwrap())
        });
        let expected = ViewmodelKind::ALL
            .into_iter()
            .map(|kind| {
                kind.triangle_count().unwrap()
                    + if kind.skinned() {
                        0
                    } else {
                        scroll::EXTRA_TRIANGLES
                    }
            })
            .max()
            .unwrap();
        assert_eq!(sizes, (Ok(expected), Ok(expected)));
    }

    use super::*;

    #[test]
    fn gpu_geometry_key_agrees_with_the_vertex_bytes_for_both_weapons() {
        let required = fps_viewmodel_triangle_count().unwrap() * 3 * GPU_VIEWMODEL_VERTEX_STRIDE
            + GPU_VIEWMODEL_METADATA_FLOATS;
        let mut expected = vec![0.0; required];
        let mut actual = vec![0.0; required];

        for render in [render_ak47_viewmodel_gpu, render_saiga12_viewmodel_gpu] {
            for (reload_progress, bolt_cycle) in [(0.0, 0.0), (0.32, 0.2), (0.82, 1.0)] {
                let before = ViewmodelPose {
                    reload_progress,
                    bolt_cycle,
                    ..ViewmodelPose::default()
                };
                let after = ViewmodelPose {
                    recoil: 0.8,
                    bob_phase: 3.1,
                    camera_pitch: -0.6,
                    camera_yaw_sway: 0.09,
                    muzzle_flash: 0.7,
                    ..before
                };
                assert_eq!(before.gpu_geometry_key(), after.gpu_geometry_key());
                assert_eq!(
                    render(before, &mut expected).unwrap(),
                    render(after, &mut actual).unwrap()
                );
                assert!(expected
                    .iter()
                    .zip(&actual)
                    .all(|(a, b)| a.to_bits() == b.to_bits()));
            }

            let idle = ViewmodelPose::default();
            render(idle, &mut expected).unwrap();
            for animated in [
                ViewmodelPose {
                    reload_progress: 0.36,
                    ..idle
                },
                ViewmodelPose {
                    bolt_cycle: 0.7,
                    ..idle
                },
            ] {
                assert_ne!(idle.gpu_geometry_key(), animated.gpu_geometry_key());
                render(animated, &mut actual).unwrap();
                assert_ne!(expected, actual);
            }
        }
    }

    #[test]
    fn imported_arms_contact_both_guns_instead_of_floating() {
        for mesh in [
            build_ak102_imported_mesh().unwrap(),
            build_saiga12_imported_mesh().unwrap(),
        ] {
            assert!(mesh
                .triangles
                .iter()
                .filter(|t| t.part == MeshPart::GripPaw)
                .flat_map(|t| t.points)
                .any(|p| p[1] > -0.6 && p[1] < -0.2 && p[2] > -0.14 && p[2] < -0.03));
            assert!(mesh
                .triangles
                .iter()
                .filter(|t| t.part == MeshPart::SupportPaw)
                .flat_map(|t| t.points)
                .any(|p| p[0] > 0.95 && p[0] < 1.8 && p[2] > -0.18 && p[2] < -0.04));
            assert!(mesh.triangles.len() <= MAX_VIEWMODEL_TRIANGLES);
        }
    }

    #[test]
    fn imported_ak102_support_paw_reaches_real_magazine_and_charging_handle() {
        let fingertip = [1.248, -0.1114, -0.1254];
        let mesh = build_ak102_imported_mesh().unwrap();
        let magazine_contact = animate_support_paw_with_offsets(
            fingertip,
            0.35,
            mesh.support_magazine_shift_x,
            mesh.support_bolt_shift_x,
            mesh.support_bolt_shift_y,
        );
        let bolt_contact = animate_support_paw_with_offsets(
            fingertip,
            0.82,
            mesh.support_magazine_shift_x,
            mesh.support_bolt_shift_x,
            mesh.support_bolt_shift_y,
        );

        // The imported magazine spans x=0.36..0.89 and y=-0.92..-0.096.
        assert!((0.36..=0.89).contains(&magazine_contact[0]));
        assert!((-0.92..=-0.096).contains(&magazine_contact[1]));

        // The source charging handle is centered at x≈0.475, y≈0.108.
        assert!((0.38..=0.57).contains(&bolt_contact[0]));
        assert!((0.04..=0.19).contains(&bolt_contact[1]));
    }

    #[test]
    fn imported_graphite_ak102_obj_keeps_magazine_bolt_and_muzzle_sockets_separate() {
        let mesh = build_ak102_imported_mesh().unwrap();
        let magazine_triangles = mesh
            .triangles
            .iter()
            .filter(|triangle| triangle.part == MeshPart::Magazine)
            .count();
        let bolt_triangles = mesh
            .triangles
            .iter()
            .filter(|triangle| triangle.part == MeshPart::Bolt)
            .count();
        let paw_triangles = mesh
            .triangles
            .iter()
            .filter(|triangle| is_black_wolf_arm_part(triangle.part))
            .count();

        assert!(mesh.triangles.len() > 1_900);
        assert!(mesh.triangles.len() <= MAX_VIEWMODEL_TRIANGLES);
        assert!(
            magazine_triangles >= 150,
            "magazine and its ribs must remain one moving part"
        );
        assert!(
            bolt_triangles >= 12,
            "charging handle must remain a separate animated part"
        );
        assert!(
            paw_triangles > 0,
            "dark wolf hands must remain attached to the imported mesh"
        );
        assert!(
            mesh.muzzle_socket[0] > 2.4,
            "muzzle socket must point along local +X"
        );
        assert!(mesh.magazine_pivot[0] > 0.5);
        assert!(mesh.magazine_pivot[1] < -0.45);
        assert!(mesh.triangles.iter().all(|triangle| {
            triangle
                .points
                .iter()
                .flatten()
                .all(|value| value.is_finite())
                && triangle.base_color.iter().all(|value| value.is_finite())
        }));
    }

    #[test]
    fn gpu_viewmodel_exports_model_space_geometry_with_attached_black_wolf_arms() {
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
        let dark_arm_vertex_count = vertices
            .iter()
            .filter(|vertex| vertex[9] <= vertex[8] * 1.05 || vertex[10] > vertex[9] * 1.05)
            .count();
        let camo_arm_vertex_count = vertices
            .iter()
            .filter(|vertex| {
                vertex[9] > vertex[8] * 1.05 && vertex[9] > vertex[10] * 1.05 && vertex[9] > 0.03
            })
            .count();
        assert!(
            dark_arm_vertex_count >= 600,
            "black fur and paws must be uploaded"
        );
        assert!(
            camo_arm_vertex_count >= 300,
            "camouflage sleeves must be uploaded"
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
    fn ak102_and_saiga_have_independent_receiver_and_barrel_geometry() {
        let ak = ak47_mesh().unwrap();
        let saiga = saiga12_mesh().unwrap();
        assert_ne!(
            ak.triangles.len(),
            saiga.triangles.len(),
            "the shotgun must not be a deformed clone of the AK"
        );
        assert!((ak.muzzle_socket[0] - saiga.muzzle_socket[0]).abs() > 0.4);

        let muzzle_extent = |mesh: &ViewmodelMesh| {
            let muzzle_start = mesh.muzzle_socket[0] - 0.24;
            mesh.triangles
                .iter()
                .filter(|triangle| triangle.part == MeshPart::Receiver)
                .flat_map(|triangle| triangle.points)
                .filter(|point| point[0] >= muzzle_start && point[0] <= mesh.muzzle_socket[0])
                .map(|point| point[2].abs())
                .fold(0.0_f32, f32::max)
        };
        assert!(muzzle_extent(ak) > 0.05);
        assert!(
            muzzle_extent(saiga) > 0.05,
            "the imported Saiga muzzle must retain its authored bore geometry"
        );

        for mesh in [&ak, &saiga] {
            assert!(mesh
                .triangles
                .iter()
                .any(|triangle| triangle.part == MeshPart::Bolt));
            assert!(mesh
                .triangles
                .iter()
                .any(|triangle| triangle.part == MeshPart::Magazine));
            assert!(mesh
                .triangles
                .iter()
                .any(|triangle| triangle.part == MeshPart::GripPaw));
            assert!(mesh
                .triangles
                .iter()
                .any(|triangle| triangle.part == MeshPart::SupportPaw));
            assert!(
                mesh.triangles.len() < MAX_VIEWMODEL_TRIANGLES,
                "weapon and paws must remain under the shared Android buffer budget"
            );
        }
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
    fn supplied_saiga12_obj_keeps_named_magazine_bolt_muzzle_and_wolf_paw_rig() {
        let mesh = saiga12_mesh().unwrap();
        let count_part = |part| {
            mesh.triangles
                .iter()
                .filter(|triangle| triangle.part == part)
                .count()
        };

        // These are the exact named source groups in the supplied OBJ.
        assert_eq!(count_part(MeshPart::Magazine), 44);
        assert_eq!(count_part(MeshPart::Bolt), 12);
        assert!(count_part(MeshPart::Receiver) >= 628);
        assert!(count_part(MeshPart::Flashlight) >= 36);
        assert!(count_part(MeshPart::GripPaw) >= 200);
        assert!(count_part(MeshPart::SupportPaw) >= 200);

        assert!((mesh.muzzle_socket[0] - 3.072).abs() < 0.001);
        assert!((mesh.muzzle_socket[1] - 0.0384).abs() < 0.001);
        assert!(mesh.triangles.len() < MAX_VIEWMODEL_TRIANGLES);
        assert!(mesh
            .triangles
            .iter()
            .flat_map(|triangle| triangle.points)
            .flatten()
            .all(|value| value.is_finite()));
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
        assert!(bridge_count >= ak_count.max(saiga_count));
        assert!(bridge_count <= MAX_VIEWMODEL_TRIANGLES);
    }

    #[test]
    fn scroll_geometry_moves_only_support_paw_and_preserves_muzzle() {
        let kind = ViewmodelKind::Ak102;
        let mesh = selected_mesh(kind).unwrap();
        let len = fps_viewmodel_triangle_count().unwrap() * 3 * GPU_VIEWMODEL_VERTEX_STRIDE
            + GPU_VIEWMODEL_METADATA_FLOATS;
        let mut normal = vec![0.0; len];
        let mut cast = vec![0.0; len];
        let pose = ViewmodelPose::default();
        let count = render_selected_viewmodel_gpu(kind, pose, &mut normal).unwrap();
        let visual = scroll::ScrollVisual {
            reach: 1.0,
            unfold: 1.0,
            tint: [1.0, 0.4, 0.1],
            appearance: 4,
            paper: [scroll::PaperCell {
                alpha: 1.0,
                glow: 0.5,
                heat: 0.0,
            }; scroll::PAPER_CELLS],
            ash: [scroll::Ash::default(); scroll::MAX_ASH],
        };
        let hands = mesh
            .triangles
            .iter()
            .filter(|triangle| matches!(triangle.part, MeshPart::SupportPaw | MeshPart::GripPaw))
            .count();
        for blade in [ViewmodelKind::JackTheRipper, ViewmodelKind::Berserk] {
            let mut lowered = vec![0.0; len];
            let count = render_scroll_viewmodel_gpu(blade, pose, &visual, &mut lowered).unwrap();
            assert_eq!(count, hands + 2 * scroll::PAPER_CELLS);
            let skin_first_matrix_w = len - GPU_VIEWMODEL_METADATA_FLOATS + 3 + 15;
            assert_eq!(lowered[skin_first_matrix_w], 0.0);
        }
        let with_scroll = render_scroll_viewmodel_gpu(kind, pose, &visual, &mut cast).unwrap();
        assert_eq!(with_scroll, count + 2 * scroll::PAPER_CELLS);
        let stride = 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
        for (i, triangle) in mesh.triangles.iter().enumerate() {
            let range = i * stride..(i + 1) * stride;
            if triangle.part == MeshPart::SupportPaw {
                assert_ne!(normal[range.clone()], cast[range]);
            } else {
                assert_eq!(normal[range.clone()], cast[range]);
            }
        }
        assert_eq!(
            normal[len - GPU_VIEWMODEL_METADATA_FLOATS..],
            cast[len - GPU_VIEWMODEL_METADATA_FLOATS..]
        );
        assert!(cast.iter().all(|value| value.is_finite()));
        let mut unlit = visual.clone();
        for cell in &mut unlit.paper {
            cell.glow = 0.0;
        }
        let mut cold = vec![0.0; len];
        render_scroll_viewmodel_gpu(kind, pose, &unlit, &mut cold).unwrap();
        let mut reflected = false;
        for (index, triangle) in mesh.triangles.iter().enumerate() {
            let start = index * stride;
            for corner in 0..3 {
                let offset = start + corner * GPU_VIEWMODEL_VERTEX_STRIDE;
                assert_eq!(&cast[offset..offset + 8], &cold[offset..offset + 8]);
                if triangle.part == MeshPart::SupportPaw {
                    reflected |= cast[offset + 8] > cold[offset + 8];
                    assert!(cast[offset + 8] >= cold[offset + 8]);
                } else {
                    assert_eq!(&cast[offset..offset + 12], &cold[offset..offset + 12]);
                }
            }
        }
        assert!(reflected, "at least one paw vertex receives rune light");
    }

    #[test]
    fn owner_firearm_assets_render_with_wolf_arms_and_bounded_geometry() {
        let required = fps_viewmodel_triangle_count().unwrap() * 3 * GPU_VIEWMODEL_VERTEX_STRIDE
            + GPU_VIEWMODEL_METADATA_FLOATS;
        let mut buffer = vec![0.0; required];
        for (kind, source_count) in [
            (ViewmodelKind::Makarov, 984),
            (ViewmodelKind::DesertEagle, 1068),
            (ViewmodelKind::Mk14, 6612),
        ] {
            let mesh = selected_mesh(kind).unwrap();
            assert_eq!(
                mesh.triangles.len(),
                source_count + BLACK_WOLF_ARM_TRIANGLES
            );
            assert!(mesh.triangles.len() <= MAX_VIEWMODEL_TRIANGLES);
            assert!(mesh.triangles.iter().any(|t| t.part == MeshPart::GripPaw));
            assert!(mesh
                .triangles
                .iter()
                .any(|t| t.part == MeshPart::SupportPaw));
            assert!(mesh.triangles.iter().any(|t| t.part == MeshPart::Magazine));
            assert!(mesh.triangles.iter().any(|t| t.part == MeshPart::Bolt));
            let count =
                render_selected_viewmodel_gpu(kind, ViewmodelPose::default(), &mut buffer).unwrap();
            assert_eq!(count, mesh.triangles.len());
            assert!(buffer.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn pistol_animations_track_the_authored_magazine_and_slide_contacts() {
        for kind in [ViewmodelKind::Makarov, ViewmodelKind::DesertEagle] {
            let mesh = selected_mesh(kind).unwrap();
            let rig = mesh.pistol_rig.unwrap();
            let check_contact = |actual: [f32; 3], expected: [f32; 3]| {
                for axis in 0..3 {
                    assert!((actual[axis] - expected[axis]).abs() < 0.0001);
                }
            };
            for progress in [0.0, 1.0] {
                check_contact(animate_mesh_support_paw(rig.rest, progress, mesh), rig.rest);
                check_contact(
                    animate_mesh_magazine(rig.magazine_contact, progress, mesh),
                    rig.magazine_contact,
                );
            }
            let progress = 0.32;
            let magazine = animate_mesh_magazine(rig.magazine_contact, progress, mesh);
            assert!(magazine[1] < rig.magazine_contact[1]);
            check_contact(animate_mesh_support_paw(rig.rest, progress, mesh), magazine);
            let progress = 0.86;
            let slide = animate_mesh_bolt(
                rig.slide_contact,
                ViewmodelPose {
                    reload_progress: progress,
                    ..ViewmodelPose::default()
                },
                mesh,
            );
            assert!(slide[0] < rig.slide_contact[0]);
            check_contact(animate_mesh_support_paw(rig.rest, progress, mesh), slide);
            let firing = animate_mesh_bolt(
                rig.slide_contact,
                ViewmodelPose {
                    bolt_cycle: 0.5,
                    ..ViewmodelPose::default()
                },
                mesh,
            );
            assert!(firing[0] < rig.slide_contact[0]);
        }
        for kind in [
            ViewmodelKind::Ak102,
            ViewmodelKind::Saiga12,
            ViewmodelKind::Mk14,
        ] {
            assert!(selected_mesh(kind).unwrap().pistol_rig.is_none());
        }
    }

    #[test]
    fn mk14_support_reaches_the_exposed_knob_and_returns_to_rest() {
        let mesh = selected_mesh(ViewmodelKind::Mk14).unwrap();
        let bolt: Vec<_> = mesh
            .triangles
            .iter()
            .filter(|triangle| triangle.part == MeshPart::Bolt)
            .flat_map(|triangle| triangle.points)
            .collect();
        let (_, hi) = contact_bounds(&bolt).unwrap();
        let outer: Vec<_> = bolt
            .into_iter()
            .filter(|point| point[2] >= hi[2] - 0.015)
            .collect();
        let (lo, hi) = contact_bounds(&outer).unwrap();
        let target = [
            (lo[0] + hi[0]) * 0.5,
            (lo[1] + hi[1]) * 0.5,
            (lo[2] + hi[2]) * 0.5,
        ];
        // Rest anchor from the source handguard's contact bounds.
        let rest = [1.6512, -0.145, -0.1158];
        let progress = 0.82;
        let reached = animate_mesh_support_paw(rest, progress, mesh);
        let moving_target = animate_charging_handle(target, progress);
        for axis in 0..3 {
            assert!((reached[axis] - moving_target[axis]).abs() < 0.002);
        }
        for progress in [0.0, 1.0] {
            let returned = animate_mesh_support_paw(rest, progress, mesh);
            for axis in 0..3 {
                assert!((returned[axis] - rest[axis]).abs() < 0.0001);
            }
        }
        for kind in [
            ViewmodelKind::Ak102,
            ViewmodelKind::Saiga12,
            ViewmodelKind::Makarov,
            ViewmodelKind::DesertEagle,
        ] {
            assert!(selected_mesh(kind)
                .unwrap()
                .support_bolt_side_shift
                .is_none());
        }
    }

    #[test]
    fn black_wolf_arm_colors_match_the_avatar_charcoal_fur_and_preserve_camo() {
        let dark_fur = black_wolf_arm_palette_color([23, 22, 27]);
        let dark_fur_expected = [8.0 / 255.0, 7.0 / 255.0, 10.0 / 255.0];
        for axis in 0..3 {
            assert!(
                (dark_fur[axis] - dark_fur_expected[axis] / BLACK_WOLF_ARM_VIEWMODEL_GAIN).abs()
                    < 1.0e-6
            );
        }
        assert!(
            dark_fur[2] < 0.02,
            "black fur must remain near-black after the 3.2x viewmodel pass"
        );

        let charcoal_highlight = black_wolf_arm_palette_color([104, 100, 112]);
        let expected_highlight = [62.0 / 255.0, 59.0 / 255.0, 67.0 / 255.0];
        for axis in 0..3 {
            assert!(
                (charcoal_highlight[axis]
                    - expected_highlight[axis] / BLACK_WOLF_ARM_VIEWMODEL_GAIN)
                    .abs()
                    < 1.0e-6
            );
        }

        let camouflage = black_wolf_arm_palette_color([34, 40, 27]);
        let camouflage_expected = [34.0 / 255.0, 40.0 / 255.0, 27.0 / 255.0];
        for axis in 0..3 {
            assert!(
                (camouflage[axis] - camouflage_expected[axis] / BLACK_WOLF_ARM_VIEWMODEL_GAIN)
                    .abs()
                    < 1.0e-6
            );
        }
    }

    #[test]
    fn black_wolf_arm_shape_expands_without_moving_weapon_contact() {
        let base = [-0.40, -0.58, -0.425];
        let anchor = [0.12, -0.34, -0.41];
        assert_eq!(expand_black_wolf_arm_point(base, base, anchor), anchor);

        let point = [-0.80, -0.90, -0.70];
        let expanded = expand_black_wolf_arm_point(point, base, anchor);
        for axis in 0..3 {
            let expected = (point[axis] - base[axis]) * BLACK_WOLF_ARM_SHAPE_SCALE;
            assert!((expanded[axis] - anchor[axis] - expected).abs() < 1.0e-6);
        }
    }

    #[test]
    fn imported_ak102_uses_custom_black_wolf_arms_and_camo_palette() {
        let mesh = ak47_mesh().unwrap();
        assert!(mesh.triangles.len() > 700);
        assert!(
            mesh.triangles.len() < 4_000,
            "AK-102 and Black Wolf arms must stay within the 4,000-triangle mobile viewmodel budget; got {}",
            mesh.triangles.len()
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
        let arm_triangles = mesh
            .triangles
            .iter()
            .filter(|triangle| is_black_wolf_arm_part(triangle.part))
            .collect::<Vec<_>>();
        assert_eq!(arm_triangles.len(), BLACK_WOLF_ARM_TRIANGLES);
        assert_eq!(
            arm_triangles
                .iter()
                .filter(|triangle| triangle.part == MeshPart::GripPaw)
                .count(),
            BLACK_WOLF_ARM_RIGHT_TRIANGLES
        );
        assert_eq!(
            arm_triangles
                .iter()
                .filter(|triangle| triangle.part == MeshPart::SupportPaw)
                .count(),
            BLACK_WOLF_ARM_LEFT_TRIANGLES
        );
        assert!(
            arm_triangles.iter().all(|triangle| {
                triangle
                    .base_color
                    .iter()
                    .all(|component| (0.0..=0.15).contains(component))
            }),
            "arm albedo must compensate for the 3.2x foreground-pass gain"
        );
        let dark_fur_facets = arm_triangles
            .iter()
            .filter(|triangle| triangle.base_color.iter().copied().fold(0.0_f32, f32::max) < 0.07)
            .count();
        let camouflage_facets = arm_triangles
            .iter()
            .filter(|triangle| {
                triangle.base_color[1] > triangle.base_color[0] * 1.05
                    && triangle.base_color[1] > triangle.base_color[2] * 1.05
                    && triangle.base_color[1] > 0.03
            })
            .count();
        assert!(
            dark_fur_facets >= 600,
            "black fur and paws must retain their dark palette"
        );
        assert!(
            camouflage_facets >= 200,
            "camo sleeves must retain the source texture palette"
        );
        let weapon_finish = mesh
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
        assert!(!weapon_finish.is_empty());
        assert!(weapon_finish.iter().all(|component| *component <= 0.23));
        assert!(mesh.triangles.iter().any(
            |triangle| triangle.part == MeshPart::Flashlight && triangle.base_color[0] >= 0.15
        ));
        assert!(mesh
            .triangles
            .iter()
            .filter(|triangle| !is_black_wolf_arm_part(triangle.part))
            .all(|triangle| triangle.base_color[0] <= triangle.base_color[1] * 1.25));
        assert!(mesh.triangles.iter().any(|triangle| {
            triangle.part == MeshPart::Receiver
                && triangle.base_color[0] < 0.12
                && triangle.base_color[1] < 0.14
        }));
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
    fn support_paw_reaches_magazine_and_charging_handle_then_returns_to_handguard() {
        let fingertip = [0.65, -0.12, -0.41];
        let magazine_contact = animate_support_paw(fingertip, 0.35);
        let charging_contact = animate_support_paw(fingertip, 0.82);
        let returned = animate_support_paw(fingertip, 1.0);

        let untouched = animate_support_paw(fingertip, 0.0);
        for axis in 0..3 {
            assert!(
                (untouched[axis] - fingertip[axis]).abs() < 1.0e-5,
                "zero reload progress must preserve the support-paw pose"
            );
        }
        let magazine_error =
            ((magazine_contact[0] - 0.04).powi(2) + (magazine_contact[1] + 0.365).powi(2)).sqrt();
        let charging_handle_error =
            ((charging_contact[0] + 0.405).powi(2) + (charging_contact[1] - 0.292).powi(2)).sqrt();
        assert!(
            magazine_error < 0.15,
            "support paw must reach the magazine body; contact error={magazine_error}"
        );
        assert!(
            charging_handle_error < 0.15,
            "support paw must reach the charging handle; contact error={charging_handle_error}"
        );
        for axis in 0..3 {
            assert!((returned[axis] - fingertip[axis]).abs() < 1.0e-5);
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

        for triangle in mesh
            .triangles
            .iter()
            .filter(|item| is_black_wolf_arm_part(item.part))
        {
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
    fn both_black_wolf_arms_share_weapon_bob_sway_and_recoil_transform() {
        let mesh = ak47_mesh().unwrap();
        let paw = mesh
            .triangles
            .iter()
            .find(|triangle| {
                is_black_wolf_arm_part(triangle.part) && is_front_facing(triangle.points)
            })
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
    #[test]
    fn bodycam_matrix_and_muzzle_socket_are_computed_from_one_rust_transform() {
        let camera = CameraPose::new(Vec3::new(4.5, 5.5, 0.55), 0.25, -0.08, 1.52).unwrap();
        let pose = ViewmodelPose {
            recoil: 0.35,
            bob_phase: 1.1,
            camera_pitch: -0.08,
            camera_yaw_sway: 0.02,
            ..ViewmodelPose::default()
        };
        let transform = bodycam_viewmodel_transform(
            camera,
            0.03,
            0.008,
            false,
            pose,
            ViewmodelLagOffsets::default(),
        )
        .unwrap();

        assert!(transform.matrix.iter().all(|value| value.is_finite()));
        for value in [
            transform.muzzle_position.x,
            transform.muzzle_position.y,
            transform.muzzle_position.z,
            transform.flashlight_position.x,
            transform.flashlight_position.y,
            transform.flashlight_position.z,
        ] {
            assert!(value.is_finite());
        }

        let local = ak47_mesh().unwrap().muzzle_socket;
        let matrix = transform.matrix;
        let expected = Vec3::new(
            matrix[12] + matrix[0] * local[0] + matrix[4] * local[1] + matrix[8] * local[2],
            matrix[13] + matrix[1] * local[0] + matrix[5] * local[1] + matrix[9] * local[2],
            matrix[14] + matrix[2] * local[0] + matrix[6] * local[1] + matrix[10] * local[2],
        );
        assert!((expected.x - transform.muzzle_position.x).abs() < 0.0001);
        assert!((expected.y - transform.muzzle_position.y).abs() < 0.0001);
        assert!((expected.z - transform.muzzle_position.z).abs() < 0.0001);
    }

    #[test]
    fn bodycam_barrel_tracks_reticle_and_saiga_uses_smaller_distant_viewmodel() {
        let camera = CameraPose::new(Vec3::new(4.5, 5.5, 0.55), 0.25, -0.08, 1.52).unwrap();
        let camera_roll = 0.03;
        let camera_offset_x = 0.008;
        let basis = camera.basis();
        let up = normalize3(rotate3(basis.up, basis.forward, camera_roll)).unwrap();
        let right = normalize3(cross3(basis.forward, up)).unwrap();
        let camera_position = add3(camera.position, scale3(right, camera_offset_x));
        let reticle_target = add3(camera_position, scale3(basis.forward, 30.0));

        for (active_saiga12, expected_scale, expected_forward_offset) in
            [(false, 0.78, 1.04), (true, 0.62, 1.20)]
        {
            let transform = bodycam_viewmodel_transform(
                camera,
                camera_roll,
                camera_offset_x,
                active_saiga12,
                ViewmodelPose::default(),
                ViewmodelLagOffsets::default(),
            )
            .unwrap();

            let origin = Vec3::new(
                transform.matrix[12],
                transform.matrix[13],
                transform.matrix[14],
            );
            let barrel_axis = normalize3(Vec3::new(
                transform.matrix[0],
                transform.matrix[1],
                transform.matrix[2],
            ))
            .unwrap();
            let target_direction = normalize3(sub3(reticle_target, origin)).unwrap();
            assert!(
                dot3(barrel_axis, target_direction) > 0.99999,
                "the weapon's local +X bore must point at the reticle"
            );

            let model_scale = dot3(
                Vec3::new(
                    transform.matrix[0],
                    transform.matrix[1],
                    transform.matrix[2],
                ),
                Vec3::new(
                    transform.matrix[0],
                    transform.matrix[1],
                    transform.matrix[2],
                ),
            )
            .sqrt();
            assert!((model_scale - expected_scale).abs() < 0.0001);

            let forward_offset = dot3(sub3(origin, camera_position), basis.forward);
            assert!((forward_offset - expected_forward_offset).abs() < 0.0001);
        }
    }

    #[test]
    fn bodycam_lag_handles_extreme_finite_angles_without_hanging() {
        let mut lag = BodycamViewmodelLag::default();
        lag.advance(-f32::MAX, -f32::MAX, 1.0 / 120.0).unwrap();
        lag.advance(f32::MAX, f32::MAX, 1.0 / 120.0).unwrap();
        lag.advance(f32::MAX, f32::MAX, f32::from_bits(1)).unwrap();
        let offsets = lag.offsets();
        assert!(offsets.yaw.is_finite());
        assert!(offsets.pitch.is_finite());
        assert!(offsets.roll.is_finite());
        assert!(offsets.lateral.is_finite());
        assert!(offsets.vertical.is_finite());
    }

    #[test]
    fn bodycam_lag_uses_shortest_rotation_across_yaw_wrap() {
        let mut lag = BodycamViewmodelLag::default();
        lag.advance(3.13, 0.0, 1.0 / 120.0).unwrap();
        lag.advance(-3.13, 0.0, 1.0 / 120.0).unwrap();
        assert!(lag.offsets().yaw > 0.0);
    }

    #[test]
    fn bodycam_viewmodel_lag_advances_on_fixed_rust_steps() {
        let mut lag = BodycamViewmodelLag::default();
        lag.advance(0.0, 0.0, 1.0 / 120.0).unwrap();
        assert_eq!(lag.offsets(), ViewmodelLagOffsets::default());

        lag.advance(0.12, 0.04, 1.0 / 120.0).unwrap();
        let moving = lag.offsets();
        assert!(moving.yaw > 0.0);
        assert!(moving.pitch < 0.0);
        assert!(moving.roll < 0.0);

        for _ in 0..240 {
            lag.advance(0.12, 0.04, 1.0 / 120.0).unwrap();
        }
        let settled = lag.offsets();
        assert!(settled.yaw.abs() < 0.0001);
        assert!(settled.pitch.abs() < 0.0001);
        assert!(settled.roll.abs() < 0.0001);
        assert!(settled.lateral.abs() < 0.0001);
        assert!(settled.vertical.abs() < 0.0001);
    }
}
