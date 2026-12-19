//! black_Wolf_Dzek: owner-authored, class-gated first-person avatar.
//! The offline Blender bake preserves UVs, articulated fingers and sleeves,
//! but removes all four disconnected red forearm disks.
use super::{
    is_black_wolf_arm_part, selected_mesh, BodycamViewmodelLag, MeshPart, MeshTriangle,
    SpringValue, ViewmodelError, ViewmodelKind, ViewmodelLagOffsets, ViewmodelMesh,
    GPU_VIEWMODEL_METADATA_FLOATS, GPU_VIEWMODEL_VERTEX_STRIDE, MAX_VIEWMODEL_TRIANGLES,
};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ViewmodelAvatar {
    #[default]
    Standard,
    BlackWolfDzek,
    Field(crate::operator::Species),
}

impl ViewmodelAvatar {
    pub const fn model_id(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::BlackWolfDzek => "black_Wolf_Dzek",
            Self::Field(_) => "field_unit",
        }
    }
}

const ARM_TRIANGLES: usize = 440;
const TRIANGLES: usize = ARM_TRIANGLES * 2;
const SOURCE: &[u8; 8 + TRIANGLES * 30] =
    include_bytes!("../../assets/models/black_Wolf_Dzek/arms.bin");
static ARMS: OnceLock<Result<Vec<MeshTriangle>, ViewmodelError>> = OnceLock::new();
static MESHES: OnceLock<[OnceLock<Result<ViewmodelMesh, ViewmodelError>>; 5]> = OnceLock::new();

fn decode() -> Result<Vec<MeshTriangle>, ViewmodelError> {
    if &SOURCE[..4] != b"DWZ2" || SOURCE[4..8] != [184, 1, 184, 1] {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }
    let mut triangles = Vec::with_capacity(TRIANGLES);
    for (index, record) in SOURCE[8..].chunks_exact(30).enumerate() {
        let mut points = [[0.0; 3]; 3];
        let mut uv = [[0.0; 2]; 3];
        for (corner, vertex) in record.chunks_exact(10).enumerate() {
            let signed = |i| f32::from(i16::from_le_bytes([vertex[i], vertex[i + 1]])) / 8192.0;
            let unsigned = |i| f32::from(u16::from_le_bytes([vertex[i], vertex[i + 1]])) / 65535.0;
            points[corner] = [signed(0), signed(2), signed(4)];
            uv[corner] = [-1.0 - unsigned(6), unsigned(8)];
        }
        triangles.push(MeshTriangle {
            points,
            // The foreground shader has a 3.2x gain. Retain the dark atlas.
            base_color: [1.0 / 3.2; 3],
            uv: Some(uv),
            part: if index < ARM_TRIANGLES {
                MeshPart::GripPaw
            } else {
                MeshPart::SupportPaw
            },
        });
    }
    Ok(triangles)
}

fn arms() -> Result<&'static [MeshTriangle], ViewmodelError> {
    ARMS.get_or_init(decode)
        .as_ref()
        .map(Vec::as_slice)
        .map_err(|error| *error)
}

fn firearm_grip_point(
    point: [f32; 3],
    rotation: f32,
    grip_scale: f32,
    sleeve_scale: f32,
) -> [f32; 3] {
    let (sin, cos) = rotation.sin_cos();
    let hand = [
        (point[0] * cos - point[1] * sin) * grip_scale,
        (point[0] * sin + point[1] * cos) * grip_scale,
        point[2] * grip_scale,
    ];
    let t = ((-point[0] - 0.10) / 0.28).clamp(0.0, 1.0);
    let blend = t * t * (3.0 - 2.0 * t);
    std::array::from_fn(|axis| hand[axis] + (point[axis] * sleeve_scale - hand[axis]) * blend)
}

fn adapted_mesh(kind: ViewmodelKind) -> Result<ViewmodelMesh, ViewmodelError> {
    let mut mesh = selected_mesh(kind)?.clone();
    let mut triangles: Vec<_> = mesh
        .triangles
        .iter()
        .copied()
        .filter(|triangle| !is_black_wolf_arm_part(triangle.part))
        .collect();
    let scale = if mesh.pistol_rig.is_some() {
        0.72
    } else {
        0.85
    };
    for source in arms()? {
        let mut triangle = *source;
        let anchor = mesh.dzek_anchors[usize::from(triangle.part == MeshPart::SupportPaw)];
        for point in &mut triangle.points {
            // The long-gun support elbow reaches back to the chest, not out
            // into the scene. Preserve the palm contact while extending the
            // proximal sleeve below the foreground crop at 16:9/20:9.
            let reach = if triangle.part == MeshPart::SupportPaw {
                ((-point[0] - 0.22) / 0.68).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if triangle.part == MeshPart::GripPaw {
                let fitted = firearm_grip_point(
                    *point,
                    mesh.dzek_grip_rotation,
                    mesh.dzek_grip_scale,
                    scale,
                );
                *point = std::array::from_fn(|axis| anchor[axis] + fitted[axis]);
            } else {
                for (axis, value) in point.iter_mut().enumerate() {
                    *value = anchor[axis] + *value * scale;
                }
            }
            point[0] -= (0.42 + (anchor[0] - 0.65).max(0.0) * 0.60) * reach;
            point[1] -= 0.34 * reach;
        }
        triangles.push(triangle);
    }
    if triangles.len() > MAX_VIEWMODEL_TRIANGLES {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }
    mesh.triangles = triangles.into_boxed_slice();
    Ok(mesh)
}

// Fit the operator's cuff about the wrist in rest space. The inner contact
// patch never moves. Material boundaries follow facets, not screen coordinates.
pub(super) fn outfit(
    tri: &MeshTriangle,
    origin: [f32; 3],
    avatar: ViewmodelAvatar,
    skinned: bool,
) -> MeshTriangle {
    use crate::operator::Species::*;
    let mut result = *tri;
    let ViewmodelAvatar::Field(species) = avatar else {
        return result;
    };
    let coat = species.coat();
    let width = match species {
        Bear => 0.185,
        Fox => -0.075,
        Lynx => 0.04,
        Owl => 0.115,
        Panther => -0.1,
        Arctic => 0.08,
        Wolf => 0.025,
    };
    let mut length = 0.;
    for point in &mut result.points {
        let offset: [f32; 3] = std::array::from_fn(|i| point[i] - origin[i]);
        let d = offset.iter().map(|x| x * x).sum::<f32>().sqrt();
        length += d / 3.;
        // Expand only across the forearm axis, tapering towards fingers.
        let side = (offset[1] - offset[0]) * 0.5;
        let scale = width * ((d - 0.18) / 0.16).clamp(0., 1.);
        point[0] -= side * scale;
        point[1] += side * scale;
    }
    let band = if skinned { 0.36 } else { 0.28 };
    let ink = if length < band * 0.56 {
        coat.fur
    } else if length < band * 0.84 {
        coat.plate
    } else if length < band {
        coat.cloth
    } else if length < band * 1.32 {
        coat.trim
    } else {
        coat.plate
    };
    let gain = if skinned { 1. } else { 1. / 3.2 };
    result.base_color = [16, 8, 0].map(|shift| ((ink >> shift) & 255) as f32 * gain / 255.);
    result.uv = if skinned { Some([[-3., 0.]; 3]) } else { None };
    result
}

pub(super) fn mesh_for(
    kind: ViewmodelKind,
    avatar: ViewmodelAvatar,
) -> Result<&'static ViewmodelMesh, ViewmodelError> {
    if avatar == ViewmodelAvatar::Standard {
        return selected_mesh(kind);
    }
    MESHES
        .get_or_init(|| std::array::from_fn(|_| OnceLock::new()))
        .get(kind as usize)
        .ok_or(ViewmodelError::InvalidObjAsset)?
        .get_or_init(|| adapted_mesh(kind))
        .as_ref()
        .map_err(|error| *error)
}

pub(super) fn triangle_count(kind: ViewmodelKind) -> Result<usize, ViewmodelError> {
    Ok(match kind {
        ViewmodelKind::JackTheRipper => super::jack_the_ripper::TRIANGLES - 3_076 + TRIANGLES,
        ViewmodelKind::Berserk | ViewmodelKind::Katana => {
            super::berserk::TRIANGLES - 840 + TRIANGLES
        }
        _ => mesh_for(kind, ViewmodelAvatar::BlackWolfDzek)?
            .triangles
            .len(),
    })
}

/// Map the baked right paw's finger row onto Berserk's diagonal hilt.
/// In the exported skin space the grip runs from pommel (0.235,-0.307,-0.391)
/// toward the guard (0.116,-0.087,-0.703). The old rifle pose put the finger
/// row almost perpendicular to that line. Align the closing arc to the hilt,
/// with the palm approaching from the right rather than through the blade.
fn berserk_grip_point(point: [f32; 3]) -> [f32; 3] {
    // Orthonormal bases (finger row, inward palm normal, across the palm).
    let row = [0.650, -0.760, 0.0];
    let across = [0.760, 0.650, 0.0];
    let target_row = [-0.298, 0.551, -0.780];
    let inward = [-0.955, -0.172, 0.244];
    let target_across = [0.0, 0.817, 0.577];
    let t = |a: [f32; 3]| a.iter().zip(point).map(|(a, b)| a * b).sum::<f32>();
    let (r, n, f) = (t(row), -point[2], t(across));
    // Anchor close to the actual hilt, not the surrounding gauntlet bounds.
    let anchor = [0.215, -0.177, -0.556];
    let scale = 0.39;
    let hand = std::array::from_fn::<_, 3, _>(|axis| {
        anchor[axis] + scale * (target_row[axis] * r + inward[axis] * n + target_across[axis] * f)
    });
    // A wrist articulation must not rotate the entire elbow/sleeve into the
    // blade. Blend the proximal forearm back toward the camera-side elbow.
    let t = ((-point[0] - 0.10) / 0.28).clamp(0.0, 1.0);
    let blend = t * t * (3.0 - 2.0 * t);
    let sleeve = [
        anchor[0] + point[2] * 0.45,
        anchor[1] + point[1] * 0.45,
        anchor[2] - point[0] * 0.45,
    ];
    std::array::from_fn(|axis| hand[axis] + (sleeve[axis] - hand[axis]) * blend)
}

pub(super) fn free_paw(
    who: crate::operator::Species,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    let buf = output
        .get_mut(..ARM_TRIANGLES * 36)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    for (raw, tri) in arms()?[ARM_TRIANGLES..]
        .iter()
        .zip(buf.chunks_exact_mut(36))
    {
        let part = outfit(raw, [0.; 3], ViewmodelAvatar::Field(who), true);
        for ([x, y, z], v) in part.points.into_iter().zip(tri.chunks_exact_mut(12)) {
            v[..8].copy_from_slice(&[
                -0.12 + 0.39 * z,
                -0.37 + 0.39 * y,
                -0.34 - 0.39 * x,
                2.,
                0.,
                0.,
                -3.,
                0.,
            ]);
            v[8..11].copy_from_slice(&part.base_color);
            v[11] = 1.;
        }
    }
    Ok(ARM_TRIANGLES)
}

/// Replace the authored paws, including their inverted-hull outlines, without
/// altering the owner's weapon geometry or its ten-matrix animation palette.
/// The new rigid paw submeshes use the original animated hand joints.
pub(super) fn replace_skinned_arms(
    kind: ViewmodelKind,
    original_count: usize,
    avatar: ViewmodelAvatar,
    output: &mut [f32],
) -> Result<usize, ViewmodelError> {
    let (joints, anchors, scale, y_bias) = match kind {
        ViewmodelKind::JackTheRipper => (
            [9, 3],
            [[-0.075, -0.16, 0.05], [0.39, -0.11, -0.045]],
            0.43,
            0.068,
        ),
        ViewmodelKind::Berserk | ViewmodelKind::Katana => (
            [1, 2],
            [[0.53, -0.14, 0.25], [0.34, -0.27, -0.12]],
            0.52,
            0.0,
        ),
        _ => return Err(ViewmodelError::InvalidObjAsset),
    };
    let new_count = triangle_count(kind)?;
    let stride = GPU_VIEWMODEL_VERTEX_STRIDE * 3;
    let end = output
        .len()
        .checked_sub(GPU_VIEWMODEL_METADATA_FLOATS)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    if original_count.max(new_count) * stride > end {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }

    let mut count = 0;
    for index in 0..original_count {
        let start = index * stride;
        let paw = output[start..start + stride]
            .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
            .all(|vertex| joints.contains(&(vertex[3] as usize)));
        if !paw {
            output.copy_within(start..start + stride, count * stride);
            count += 1;
        }
    }
    if count + TRIANGLES != new_count {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }
    for raw in arms()? {
        let triangle = outfit(raw, [0.; 3], avatar, true);
        let hand = usize::from(triangle.part == MeshPart::SupportPaw);
        let anchor = anchors[hand];
        let uv = triangle.uv.ok_or(ViewmodelError::InvalidWolfArmAsset)?;
        for (i, point) in triangle.points.iter().enumerate() {
            let [x, y, z] = std::array::from_fn(|axis| anchor[axis] + point[axis] * scale);
            let position = if kind.blade() && hand == 0 {
                berserk_grip_point(*point)
            } else if kind.blade() {
                // Free off-hand stays lower; the authored parry/strike palette
                // still raises it when necessary.
                let [x, y, z] = std::array::from_fn(|axis| anchor[axis] + point[axis] * 0.39);
                [z, y - 0.10, -x]
            } else if hand == 0 {
                // Jack's firing grip also runs down the handle. Keep its own
                // hand joint and resize only the contact, not the sleeve.
                let [px, py, pz] = firearm_grip_point(*point, -0.90, 0.36, scale);
                [anchor[2] + pz, anchor[1] + py + y_bias, -anchor[0] - px]
            } else {
                [z, y + y_bias, -x]
            };
            let offset = count * stride + i * GPU_VIEWMODEL_VERTEX_STRIDE;
            // Inverse of the skinned rigs' glTF-to-viewmodel rest basis.
            let vertex = &mut output[offset..offset + GPU_VIEWMODEL_VERTEX_STRIDE];
            vertex.copy_from_slice(&[
                position[0],
                position[1],
                position[2],
                joints[hand] as f32,
                0.0,
                0.0,
                uv[i][0],
                uv[i][1],
                1.0,
                1.0,
                1.0,
                1.0,
            ]);
            if matches!(avatar, ViewmodelAvatar::Field(_)) {
                vertex[8..11].copy_from_slice(&triangle.base_color);
            }
            if kind.blade() {
                if hand == 0 {
                    // The model's local x axis identifies the forearm in
                    // both guard and cuts; the fitted position no longer
                    // has a linear wrist-to-shoulder axis.
                    super::berserk::bind_katana_grip(vertex, (-raw.points[i][0] - 0.10) / 0.58);
                } else {
                    vertex[4] = 9.0;
                    let arm = ((-raw.points[i][0] * 0.39) / 0.34).clamp(0.0, 1.0);
                    vertex[5] = arm * arm * (3.0 - 2.0 * arm);
                }
            }
        }
        count += 1;
    }
    output[count * stride..end].fill(0.0);
    Ok(count)
}

/// Presentation-only fixed-tick mass, damped gait and kick. Does not change
/// hitscan, player aim, weapon stats, collision or the world camera.
#[derive(Debug, Clone, Copy, Default)]
pub struct DzekMotion {
    look: BodycamViewmodelLag,
    lateral: SpringValue,
    vertical: SpringValue,
    roll: SpringValue,
    rearward: SpringValue,
    kick_pitch: SpringValue,
    phase: f32,
}

impl DzekMotion {
    pub fn shot(&mut self, kind: ViewmodelKind) {
        // Different held-weapon masses; impulse accumulates for automatic fire.
        // Jack already has authored recoil, so only a small additive impulse.
        let (rearward, pitch) = match kind {
            ViewmodelKind::Makarov => (2.3, 3.0),
            ViewmodelKind::DesertEagle => (3.6, 4.4),
            ViewmodelKind::Saiga12 => (4.0, 4.6),
            ViewmodelKind::Mk14 => (3.4, 4.0),
            // The operator's rifle still pushes back into the shoulder. Keep
            // the additive viewmodel lift small: camera recoil is separate.
            ViewmodelKind::Ak102 => (2.9, 1.25),
            ViewmodelKind::JackTheRipper => (1.1, 1.4),
            ViewmodelKind::Berserk | ViewmodelKind::Katana => return,
        };
        self.rearward.velocity = (self.rearward.velocity + rearward).min(6.0);
        self.kick_pitch.velocity = (self.kick_pitch.velocity + pitch).min(7.0);
    }

    pub fn clear_kick(&mut self) {
        self.rearward = SpringValue::default();
        self.kick_pitch = SpringValue::default();
    }

    pub fn advance(
        &mut self,
        yaw: f32,
        pitch: f32,
        dt: f32,
        movement: f32,
        sprint: bool,
    ) -> Result<(), ViewmodelError> {
        if !movement.is_finite() || !dt.is_finite() || dt <= 0.0 || dt > 0.05 {
            return Err(ViewmodelError::NonFinitePose);
        }
        self.look.advance_weighted(yaw, pitch, dt, true)?;
        let movement = movement.clamp(0.0, 1.0);
        self.phase = (self.phase + dt * movement * if sprint { 13.5 } else { 9.0 })
            .rem_euclid(core::f32::consts::TAU);
        let weight = movement * if sprint { 1.65 } else { 0.8 };
        self.lateral
            .advance(self.phase.sin() * weight * 0.045, dt, 95.0, 15.0, 0.085);
        self.vertical.advance(
            (self.phase * 2.0).sin() * weight * 0.035,
            dt,
            135.0,
            17.0,
            0.07,
        );
        self.roll
            .advance(self.phase.cos() * weight * 0.032, dt, 85.0, 13.0, 0.065);
        self.rearward.advance(0.0, dt, 190.0, 21.0, 0.20);
        self.kick_pitch.advance(0.0, dt, 155.0, 17.0, 0.24);
        Ok(())
    }

    pub fn offsets(self) -> ViewmodelLagOffsets {
        let mut lag = self.look.offsets();
        lag.lateral += self.lateral.position;
        lag.vertical += self.vertical.position;
        lag.roll += self.roll.position;
        lag.rearward = self.rearward.position.max(0.0);
        lag.pitch += self.kick_pitch.position;
        lag
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewmodel::{
        fps_viewmodel_triangle_count, render_selected_viewmodel_gpu, ViewmodelPose,
    };

    #[test]
    fn fitted_finger_row_follows_the_grip_and_sword_sleeve_stays_back() {
        let a = [0.15, 0.05, 0.0];
        let b = [0.215, -0.026, 0.0];
        for kind in ViewmodelKind::ALL.into_iter().take(5) {
            let mesh = selected_mesh(kind).unwrap();
            let start = firearm_grip_point(a, mesh.dzek_grip_rotation, mesh.dzek_grip_scale, 0.85);
            let end = firearm_grip_point(b, mesh.dzek_grip_rotation, mesh.dzek_grip_scale, 0.85);
            assert!((0.54..=0.82).contains(&mesh.dzek_grip_scale));
            let dx = end[0] - start[0];
            let dy = end[1] - start[1];
            assert!(-dy / dx.hypot(dy) > 0.70, "{kind:?}");
        }
        let start = berserk_grip_point(a);
        let end = berserk_grip_point(b);
        let direction: [f32; 3] = std::array::from_fn(|i| end[i] - start[i]);
        let length = direction.iter().map(|v| v * v).sum::<f32>().sqrt();
        let alignment = direction
            .iter()
            .zip([-0.298, 0.551, -0.780])
            .map(|(a, b)| a * b)
            .sum::<f32>()
            / length;
        assert!(alignment > 0.98);
        let wrist = berserk_grip_point([-0.85, -0.90, 0.40]);
        assert!(wrist[2] > -0.556);
    }

    #[test]
    fn katana_operator_fingers_lock_to_hilt_without_forging_the_paw() {
        let size = fps_viewmodel_triangle_count().unwrap() * GPU_VIEWMODEL_VERTEX_STRIDE * 3
            + GPU_VIEWMODEL_METADATA_FLOATS;
        let mut out = vec![0.0; size];
        let pose = ViewmodelPose {
            avatar: ViewmodelAvatar::BlackWolfDzek,
            ..ViewmodelPose::default()
        };
        let count = render_selected_viewmodel_gpu(ViewmodelKind::Katana, pose, &mut out).unwrap();
        let start = (count - TRIANGLES) * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
        let grip = &out[start..start + ARM_TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE];
        let mut rigid = 0;
        let mut sleeve = 0;
        for (vertex, point) in grip.chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE).zip(
            arms()
                .unwrap()
                .iter()
                .take(ARM_TRIANGLES)
                .flat_map(|t| t.points),
        ) {
            assert_eq!(&vertex[..3], &berserk_grip_point(point));
            assert!(vertex[6] <= -1.0);
            if point[0] >= -0.10 {
                assert_eq!(&vertex[3..6], &[0., 1., 0.]);
                rigid += 1;
            }
            if point[0] <= -0.68 {
                assert_eq!(&vertex[3..6], &[1., 9., 1.]);
                sleeve += 1;
            }
        }
        assert!(rigid > 100 && sleeve > 10);
    }

    #[test]
    fn field_contacts_follow_both_hands_during_reload_and_parry() {
        use crate::viewmodel::{update_berserk_palette, update_katana_palette};
        let size = fps_viewmodel_triangle_count().unwrap() * 36 + GPU_VIEWMODEL_METADATA_FLOATS;
        let mut reference = vec![0.; size];
        let mut out = vec![0.; size];
        for kind in ViewmodelKind::ALL {
            for t in [0., 0.23, 0.5, 0.78, 1.] {
                let pose = ViewmodelPose {
                    avatar: ViewmodelAvatar::BlackWolfDzek,
                    reload_progress: if kind.blade() { 0. } else { t },
                    bolt_cycle: t,
                    ..Default::default()
                };
                let n = render_selected_viewmodel_gpu(kind, pose, &mut reference).unwrap();
                for id in 1..=7 {
                    let avatar =
                        ViewmodelAvatar::Field(crate::operator::Species::from_id(id).unwrap());
                    assert_eq!(
                        render_selected_viewmodel_gpu(
                            kind,
                            ViewmodelPose { avatar, ..pose },
                            &mut out
                        )
                        .unwrap(),
                        n
                    );
                    if kind == ViewmodelKind::Katana {
                        update_katana_palette(116. + t * 136., t < 0.5, &mut out).unwrap();
                    } else if kind == ViewmodelKind::Berserk {
                        update_berserk_palette(116. + t * 136., &mut out).unwrap();
                    }
                    assert!(out.iter().all(|x| x.is_finite()));
                    let mut matched = [0; 2];
                    let mut arm = 0;
                    for (a, b) in reference[..n * 36]
                        .chunks_exact(12)
                        .zip(out.chunks_exact(12))
                    {
                        if a[6] > -1. {
                            continue;
                        }
                        let hand = arm / (3 * ARM_TRIANGLES);
                        if kind.skinned() {
                            assert_eq!(a[3..6], b[3..6], "{id} {kind:?} joint");
                        }
                        if a[..3] == b[..3] {
                            matched[hand] += 1;
                        }
                        arm += 1;
                    }
                    assert_eq!(arm, TRIANGLES * 3);
                    assert!(
                        matched.iter().all(|&v| v >= 100),
                        "{id} {kind:?} {matched:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn field_arms_preserve_every_weapon_and_palette() {
        let size = fps_viewmodel_triangle_count().unwrap() * 36 + GPU_VIEWMODEL_METADATA_FLOATS;
        let mut out = vec![0.; size];
        let mut reference = out.clone();
        for kind in ViewmodelKind::ALL {
            let pose = ViewmodelPose {
                avatar: ViewmodelAvatar::BlackWolfDzek,
                ..Default::default()
            };
            let count = render_selected_viewmodel_gpu(kind, pose, &mut reference).unwrap();
            let mut shapes = std::collections::BTreeSet::new();
            for id in 1..=7 {
                let field = ViewmodelAvatar::Field(crate::operator::Species::from_id(id).unwrap());
                assert_eq!(
                    render_selected_viewmodel_gpu(
                        kind,
                        ViewmodelPose {
                            avatar: field,
                            ..pose
                        },
                        &mut out
                    )
                    .unwrap(),
                    count
                );
                let mut arm = Vec::new();
                for (a, b) in reference[..count * 36]
                    .chunks_exact(12)
                    .zip(out.chunks_exact(12))
                {
                    if a[6] <= -1. {
                        arm.push(b[0].to_bits());
                        assert_eq!(b[6], if kind.skinned() { -3. } else { 0. });
                    } else {
                        assert_eq!(a, b);
                    }
                }
                assert_eq!(arm.len(), TRIANGLES * 3);
                assert!(shapes.insert(arm));
                assert_eq!(out[count * 36..], reference[count * 36..]);
            }
        }
    }

    #[test]
    fn all_slots_replace_paws_only_for_dzek_and_keep_the_mobile_budget() {
        let size = fps_viewmodel_triangle_count().unwrap() * GPU_VIEWMODEL_VERTEX_STRIDE * 3
            + GPU_VIEWMODEL_METADATA_FLOATS;
        assert_eq!(ViewmodelAvatar::BlackWolfDzek.model_id(), "black_Wolf_Dzek");
        let mut out = vec![0.0; size];
        for kind in ViewmodelKind::ALL {
            let standard = ViewmodelPose::default();
            render_selected_viewmodel_gpu(kind, standard, &mut out).unwrap();
            assert!(out[..size - GPU_VIEWMODEL_METADATA_FLOATS]
                .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
                .all(|v| v[6] >= 0.0));
            let dzek = ViewmodelPose {
                avatar: ViewmodelAvatar::BlackWolfDzek,
                ..standard
            };
            let count = render_selected_viewmodel_gpu(kind, dzek, &mut out).unwrap();
            assert_eq!(count, triangle_count(kind).unwrap());
            assert!(count <= MAX_VIEWMODEL_TRIANGLES);
            assert_eq!(
                out[..count * 3 * GPU_VIEWMODEL_VERTEX_STRIDE]
                    .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
                    .filter(|v| v[6] <= -1.0)
                    .count(),
                TRIANGLES * 3
            );
            assert!(out.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn consumables_and_pistol_reload_keep_the_dzek_uvs_and_buffer_budget() {
        use super::super::{
            drink::DrinkVisual,
            render_drink_viewmodel_gpu, render_scroll_viewmodel_gpu,
            scroll::{Ash, PaperCell, ScrollVisual},
        };
        let size = fps_viewmodel_triangle_count().unwrap() * GPU_VIEWMODEL_VERTEX_STRIDE * 3
            + GPU_VIEWMODEL_METADATA_FLOATS;
        let mut out = vec![0.0; size];
        let pose = ViewmodelPose {
            avatar: ViewmodelAvatar::BlackWolfDzek,
            ..Default::default()
        };
        let scroll = ScrollVisual {
            reach: 0.8,
            unfold: 0.8,
            tint: [0.6, 0.3, 0.1],
            appearance: 3,
            paper: [PaperCell {
                alpha: 1.0,
                glow: 0.5,
                heat: 0.0,
            }; super::super::scroll::PAPER_CELLS],
            ash: [Ash::default(); super::super::scroll::MAX_ASH],
        };
        let drink = DrinkVisual {
            reach: 0.8,
            tilt: 0.6,
            appearance: 2,
            shatter: None,
        };
        for kind in ViewmodelKind::ALL {
            for count in [
                render_scroll_viewmodel_gpu(kind, pose, &scroll, &mut out).unwrap(),
                render_drink_viewmodel_gpu(kind, pose, &drink, &mut out).unwrap(),
            ] {
                assert!(count > TRIANGLES && count <= MAX_VIEWMODEL_TRIANGLES);
            }
            assert!(out.iter().all(|v| v.is_finite()));
            assert_eq!(
                out[..size - GPU_VIEWMODEL_METADATA_FLOATS]
                    .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
                    .filter(|v| v[6] <= -1.0)
                    .count(),
                TRIANGLES * 3
            );
        }

        let kind = ViewmodelKind::Makarov;
        render_selected_viewmodel_gpu(kind, pose, &mut out).unwrap();
        let idle = out.clone();
        render_selected_viewmodel_gpu(
            kind,
            ViewmodelPose {
                reload_progress: 0.3,
                ..pose
            },
            &mut out,
        )
        .unwrap();
        let hand = |mesh: &[f32]| {
            mesh[..size - GPU_VIEWMODEL_METADATA_FLOATS]
                .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
                .filter(|v| v[6] <= -1.0)
                .map(|v| [v[0], v[1], v[2]])
                .collect::<Vec<_>>()
        };
        let a = hand(&idle);
        let b = hand(&out);
        assert_eq!(&a[..ARM_TRIANGLES * 3], &b[..ARM_TRIANGLES * 3]);
        assert_ne!(&a[ARM_TRIANGLES * 3..], &b[ARM_TRIANGLES * 3..]);
    }

    #[test]
    fn operator_ak102_keeps_a_short_model_kick_without_stacking_upward() {
        use super::super::{bodycam_viewmodel_transform_for, CameraPose, Vec3};

        const DT: f32 = 1.0 / 120.0;
        // Hold the rendered camera fixed to measure only the additive
        // weapon-and-paws motion on the actual FPS transform.
        let camera = CameraPose::new(Vec3::new(4.0, 5.0, 0.55), 0.0, 0.0, 1.52).unwrap();
        let kind = ViewmodelKind::Ak102;
        let pose = ViewmodelPose {
            avatar: ViewmodelAvatar::BlackWolfDzek,
            ..Default::default()
        };
        let transform = |motion: DzekMotion| {
            bodycam_viewmodel_transform_for(camera, 0.0, 0.0, kind, pose, motion.offsets()).unwrap()
        };
        let mut motion = DzekMotion::default();
        let rest = transform(motion);
        let mut max_pitch = 0.0_f32;
        let mut max_rearward = 0.0_f32;
        let mut max_lift = 0.0_f32;
        for frame in 0..510 {
            if frame < 360 && frame % 12 == 0 {
                motion.shot(kind);
            }
            motion.advance(0.0, 0.0, DT, 0.0, false).unwrap();
            let offset = motion.offsets();
            max_pitch = max_pitch.max(offset.pitch);
            max_rearward = max_rearward.max(offset.rearward);
            max_lift = max_lift.max(transform(motion).muzzle_position.z - rest.muzzle_position.z);
        }
        assert!((0.04..=0.10).contains(&max_pitch), "{max_pitch}");
        assert!((0.08..=0.20).contains(&max_rearward), "{max_rearward}");
        assert!((0.04..=0.24).contains(&max_lift), "{max_lift}");
        assert!(motion.offsets().pitch.abs() < 0.0001);
        assert!(motion.offsets().rearward < 0.0001);
    }

    #[test]
    fn all_seven_slots_remain_finite_during_reload_turn_and_recoil() {
        use super::super::{bodycam_viewmodel_transform_for, dot3, CameraPose, Vec3};
        let size = fps_viewmodel_triangle_count().unwrap() * GPU_VIEWMODEL_VERTEX_STRIDE * 3
            + GPU_VIEWMODEL_METADATA_FLOATS;
        let mut out = vec![0.0; size];
        let dt = 1.0 / 60.0;
        for kind in ViewmodelKind::ALL {
            let camera = CameraPose::new(Vec3::new(4.0, 5.0, 0.55), 0.35, -0.16, 1.52).unwrap();
            let pose = ViewmodelPose {
                avatar: ViewmodelAvatar::BlackWolfDzek,
                ..Default::default()
            };
            let rest = bodycam_viewmodel_transform_for(
                camera,
                0.0,
                0.0,
                kind,
                pose,
                ViewmodelLagOffsets::default(),
            )
            .unwrap();
            let mut motion = DzekMotion::default();
            motion.shot(kind);
            motion.advance(0.0, 0.0, dt, 0.0, false).unwrap();
            let lag = motion.offsets();
            let fired = bodycam_viewmodel_transform_for(camera, 0.0, 0.0, kind, pose, lag).unwrap();
            if kind.blade() {
                assert_eq!(fired, rest);
            } else {
                assert!(lag.rearward > 0.0 && lag.pitch > 0.0, "{kind:?}");
                let change = Vec3::new(
                    fired.matrix[12] - rest.matrix[12],
                    fired.matrix[13] - rest.matrix[13],
                    fired.matrix[14] - rest.matrix[14],
                );
                assert!(dot3(change, camera.basis().forward) < 0.0, "{kind:?}");
            }
            for step in 0..=10 {
                let t = step as f32 * 0.1;
                motion.advance(t * 1.2, -t * 0.7, dt, 0.85, true).unwrap();
                let pose = ViewmodelPose {
                    reload_progress: t,
                    idle_seconds: t * 4.0,
                    bolt_cycle: 1.0 - t,
                    camera_pitch: -t * 0.7,
                    ..pose
                };
                let count = render_selected_viewmodel_gpu(kind, pose, &mut out).unwrap();
                assert_eq!(count, triangle_count(kind).unwrap());
                assert!(out.iter().all(|v| v.is_finite()), "{kind:?}, {t}");
                let transform = bodycam_viewmodel_transform_for(
                    camera,
                    t * 0.12,
                    0.026 * t,
                    kind,
                    pose,
                    motion.offsets(),
                )
                .unwrap();
                assert!(transform.matrix.iter().all(|v| v.is_finite()));
                for socket in [transform.muzzle_position, transform.flashlight_position] {
                    assert!([socket.x, socket.y, socket.z].iter().all(|v| v.is_finite()));
                }
            }
        }
    }

    #[test]
    fn heavy_impulse_and_motion_settle_and_sprint_has_more_energy() {
        let mut walk = DzekMotion::default();
        let mut sprint = DzekMotion::default();
        let dt = 1.0 / 60.0;
        let mut energy = [0.0; 2];
        for _ in 0..180 {
            walk.advance(0.0, 0.0, dt, 0.7, false).unwrap();
            sprint.advance(0.0, 0.0, dt, 0.7, true).unwrap();
            for (i, motion) in [walk, sprint].into_iter().enumerate() {
                let o = motion.offsets();
                energy[i] += o.lateral.abs() + o.vertical.abs() + o.roll.abs();
            }
        }
        assert!(energy[1] > energy[0] * 1.3);
        sprint.shot(ViewmodelKind::Saiga12);
        sprint.advance(0.0, 0.0, dt, 0.0, false).unwrap();
        assert!(sprint.offsets().rearward > 0.02);
        assert!(sprint.offsets().pitch > 0.02);
        for _ in 0..180 {
            sprint.advance(0.0, 0.0, dt, 0.0, false).unwrap();
        }
        let o = sprint.offsets();
        assert!(o.rearward < 1e-5 && o.pitch.abs() < 1e-5 && o.vertical.abs() < 1e-5);
    }
}
