//! Packed DZW_SWORD skin. The GPU animates both paws and blends two
//! influences on the cloth strips without changing the shared vertex stride.
use super::{ViewmodelError, GPU_VIEWMODEL_METADATA_FLOATS, GPU_VIEWMODEL_VERTEX_STRIDE};

pub(super) const TRIANGLES: usize = 7_208;
const STRIDE: usize = 14;
const JOINTS: usize = 9;
const KEYS: usize = 272;
const VERTICES: &[u8; TRIANGLES * 3 * STRIDE] =
    include_bytes!("../../assets/models/berserk/vertices.bin");
const POSES: &[u8; KEYS * JOINTS * 12 * 4] =
    include_bytes!("../../assets/models/berserk/poses.bin");

pub fn update_berserk_palette(key: f32, out: &mut [f32]) -> Result<(), ViewmodelError> {
    if !key.is_finite() {
        return Err(ViewmodelError::NonFinitePose);
    }
    let start = out
        .len()
        .checked_sub(GPU_VIEWMODEL_METADATA_FLOATS)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    let key = key.clamp(0., (KEYS - 1) as f32);
    let first = key as usize;
    let second = (first + 1).min(KEYS - 1);
    let tail = &mut out[start..];
    tail.fill(0.);
    // Row-major 3x4 affine keys become column-major 4x4 shader uniforms.
    for (joint, matrix) in tail[3..].chunks_exact_mut(16).take(JOINTS).enumerate() {
        for i in 0..12 {
            let read = |index| {
                let p: usize = ((index * JOINTS + joint) * 12 + i) * 4;
                f32::from_le_bytes([POSES[p], POSES[p + 1], POSES[p + 2], POSES[p + 3]])
            };
            let a = read(first);
            matrix[(i % 4) * 4 + i / 4] = a + (read(second) - a) * key.fract();
        }
        matrix[15] = 1.;
    }
    Ok(())
}

pub(super) fn render(out: &mut [f32]) -> Result<usize, ViewmodelError> {
    const SIZE: usize = TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
    if out.len() < SIZE + GPU_VIEWMODEL_METADATA_FLOATS {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }
    out[SIZE..].fill(0.);
    for (v, src) in out[..SIZE]
        .chunks_exact_mut(GPU_VIEWMODEL_VERTEX_STRIDE)
        .zip(VERTICES.chunks_exact(STRIDE))
    {
        let pos = |i: usize| f32::from(i16::from_le_bytes([src[i], src[i + 1]])) / 16384.;
        let uv = |i: usize| f32::from(u16::from_le_bytes([src[i], src[i + 1]])) / 65536.;
        let tint = if src[13] == 0 { 1. } else { 0. };
        v.copy_from_slice(&[
            pos(0),
            pos(2),
            pos(4),
            f32::from(src[10]),
            f32::from(src[11]),
            f32::from(src[12]) / 255.,
            uv(6),
            uv(8),
            tint,
            tint,
            tint,
            1.,
        ]);
    }
    update_berserk_palette(0., out)?;
    Ok(TRIANGLES)
}

// The steel is on joint 0, while the source wrist (1) has motion of its own.
// Use it as a transition, never as the rigid grip; the longest sleeves also
// blend out to the camera-side shoulder (9). Both blends meet at wrist 1.
pub(super) fn bind_katana_grip(v: &mut [f32], sleeve: f32) {
    let (from, to, t) = if sleeve < 0.5 {
        (0., 1., sleeve.max(0.) * 2.)
    } else {
        (1., 9., (sleeve.min(1.) - 0.5) * 2.)
    };
    v[3] = from;
    v[4] = to;
    v[5] = t * t * (3. - 2. * t);
}

// The two blades share the JackBlade bind pose, hilt, scratch atlas and
// cloth weights. Shape the steel once per mesh upload, in sword coordinates.
pub(super) fn forge_katana(out: &mut [f32], count: usize) {
    let axis = [-0.29680, 0.55806, -0.77491];
    let edge = [-0.33484, -0.82077, -0.46284];
    let flat = [-0.89431, 0.12210, 0.43046];
    for v in out
        .chunks_exact_mut(GPU_VIEWMODEL_VERTEX_STRIDE)
        .take(count * 3)
    {
        // The operator's replacement mesh has already been skinned using
        // its source arm coordinates. Never forge it as blade geometry.
        if v[6] <= -1. {
            continue;
        }
        if v[3] == 1. {
            bind_katana_grip(v, (0.395 + v[2]) / 0.45);
            continue;
        }
        if v[3] == 2. {
            v[4] = 9.;
            let arm = ((0.34 + v[2]) / 0.34).clamp(0., 1.);
            v[5] = arm * arm * (3. - 2. * arm);
        }
        if v[3] != 0. {
            continue;
        }
        let dot = |n: [f32; 3]| n[0] * v[0] + n[1] * v[1] + n[2] * v[2];
        let length = dot(axis);
        if length < 0.45 {
            continue;
        }
        let w = dot(edge) - 0.358;
        let depth = dot(flat) + 0.417;
        let t = ((length - 0.53) / 1.415).clamp(0., 1.);
        let tip = ((t - 0.84) / 0.16).clamp(0., 1.);
        // Broad black tsuba, silver cutting bevel, swept single point.
        let steel = length > 0.57;
        let bend = if steel {
            -0.68 * w - 0.135 * t * t - 0.038 * tip * tip
        } else {
            -0.38 * w
        };
        for i in 0..3 {
            v[i] += bend * edge[i] - depth * flat[i] * if steel { 0.57 } else { 0.22 };
        }
        if steel && v[8] > 0. {
            if w > 0.13 {
                v[6] = 0.31;
                v[7] = 0.31;
                v[8..11].copy_from_slice(&[1.65, 1.72, 1.9]);
            } else if w < -0.116 {
                v[6] = 0.19;
                v[7] = 0.19;
            }
        }
    }
}

// Apply a shared wrist pivot to all nine skinned joints. The second cut
// crosses the first. The thrust draws back before the authored contact.
pub fn update_katana_palette(
    key: f32,
    rising: bool,
    out: &mut [f32],
) -> Result<(), ViewmodelError> {
    let thrust = (91.0..=151.).contains(&key);
    update_berserk_palette(if thrust { 0. } else { key }, out)?;
    let pulse = |center: f32, before: f32, after: f32| {
        let t =
            (1. - (key - center).abs() / if key < center { before } else { after }).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let cut = pulse(171., 19., 23.);
    let draw = pulse(116., 25., 8.);
    let stab = pulse(124., 8., 27.);
    let counter = pulse(252., 9., 19.);
    let (sr, cr) =
        (0.19 + cut * if rising { -0.73 } else { 0.48 } - draw * 0.7 + counter * 0.55).sin_cos();
    let (sp, cp) = (-0.47 * stab - 0.34 * draw).sin_cos();
    let tail = out.len() - GPU_VIEWMODEL_METADATA_FLOATS;
    // Inverse glTF axes with shoulder pullback in camera space.
    out[tail + 3 + JOINTS * 16..tail + 3 + (JOINTS + 1) * 16].copy_from_slice(&[
        0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., 0., -0.11, -0.08, 0., 1.,
    ]);
    for matrix in out[tail + 3..].chunks_exact_mut(16).take(JOINTS) {
        for col in matrix.chunks_exact_mut(4) {
            let w = col[3];
            let x = col[0] - 0.55 * w;
            let y = col[1] + 0.24 * w;
            let z = col[2] - 0.17 * w;
            let height = sp * x + cp * y;
            col[0] = cp * x - sp * y + (0.55 - 0.21 * draw + 0.46 * stab) * w;
            col[1] = cr * height - sr * z + (-0.24 + 0.16 * stab - 0.07 * draw) * w;
            col[2] = sr * height + cr * z + (0.17 - 0.18 * stab) * w;
        }
    }
    Ok(())
}

/// Reshape the shared rig in bind space on a geometry cache miss. The stock
/// blade, katana, grips, arm mesh, outlines and skinning palette stay separate.
pub fn forge_field_blade(profile: u8, out: &mut [f32], count: usize) {
    if !matches!(profile, 1..=4 | 6 | 7) {
        return;
    }
    let axis = [-0.29680, 0.55806, -0.77491];
    let edge = [-0.33484, -0.82077, -0.46284];
    let flat = [-0.89431, 0.12210, 0.43046];
    for v in out
        .chunks_exact_mut(GPU_VIEWMODEL_VERTEX_STRIDE)
        .take(count * 3)
    {
        if v[6] <= -1. || v[3] != 0. {
            continue;
        }
        let dot = |n: [f32; 3]| n[0] * v[0] + n[1] * v[1] + n[2] * v[2];
        let length = dot(axis);
        if length < 0.57 {
            continue;
        }
        let w = dot(edge) - 0.358;
        let depth = dot(flat) + 0.417;
        let t = ((length - 0.57) / 1.375).clamp(0., 1.);
        let flare = ((t - 0.58) / 0.22).clamp(0., 1.);
        let (scale, width, bend, tint) = match profile {
            1 => (0.86, 0.8 + 0.48 * t, 0.046 * flare, [1.6, 1.17, 0.72]),
            2 => (0.90, 0.38 + 0.11 * flare, -0.18 * t * t, [1.7, 0.94, 0.59]),
            3 => (0.51, 0.56 - 0.36 * t, 0.03 * t, [0.64, 1.58, 1.38]),
            4 => (1.04, 0.34 - 0.22 * t, 0., [1.41, 1.6, 1.9]),
            6 => (0.75, 0.24 + 0.98 * flare, 0.115 * flare, [0.59, 1.4, 1.98]),
            _ => (0.89, 0.77 - 0.48 * t, 0.18 * t * t * t, [1.96, 0.28, 0.34]),
        };
        for i in 0..3 {
            v[i] += (scale - 1.) * (length - 0.57) * axis[i] + ((width - 1.) * w + bend) * edge[i]
                - depth * flat[i] * (1. - width.min(1.)) * 0.7;
        }
        if v[8] > 0. {
            if w > 0.118 {
                v[6..8].fill(0.31);
                v[8..11].copy_from_slice(&tint);
            } else if profile == 7 {
                v[8..11].fill(0.52);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn field_profiles_change_only_steel_and_preserve_the_palette() {
        let mut source =
            vec![0.; TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE + GPU_VIEWMODEL_METADATA_FLOATS];
        let n = render(&mut source).unwrap();
        let mut shapes = Vec::new();
        for id in [1, 2, 3, 4, 6, 7] {
            let mut steel = source.clone();
            forge_field_blade(id, &mut steel, n);
            assert!(steel != source);
            assert!(!shapes.contains(&steel));
            for (a, b) in steel
                .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
                .zip(source.chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE))
            {
                if b[3] != 0. || b[6] <= -1. {
                    assert_eq!(a, b);
                }
            }
            let end = n * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
            assert_eq!(steel[end..], source[end..]);
            shapes.push(steel);
        }
    }

    use super::*;

    #[test]
    fn katana_sleeves_stay_anchored_and_crosscuts_use_distinct_poses() {
        let size = TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
        let mut out = vec![0.; size + GPU_VIEWMODEL_METADATA_FLOATS];
        render(&mut out).unwrap();
        forge_katana(&mut out, TRIANGLES);
        let (vertices, tail) = out.split_at_mut(size);
        assert!(vertices
            .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
            .any(|v| v[4] == 9. && v[5] == 1.));
        update_katana_palette(171., false, tail).unwrap();
        let first = tail.to_vec();
        for (key, rising) in [(171., true), (124., false), (252., false)] {
            update_katana_palette(key, rising, tail).unwrap();
            assert_ne!(first[..19], tail[..19]);
            assert_eq!(first[3 + JOINTS * 16..], tail[3 + JOINTS * 16..]);
            assert!(tail.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn authored_katana_palm_stays_on_the_hilt_during_every_clip() {
        let size = TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
        let mut out = vec![0.; size + GPU_VIEWMODEL_METADATA_FLOATS];
        render(&mut out).unwrap();
        let grip: Vec<_> = out[..size]
            .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
            .enumerate()
            .filter_map(|(i, v)| (v[3] == 1. && v[2] <= -0.395).then_some(i))
            .collect();
        assert!(!grip.is_empty());
        forge_katana(&mut out, TRIANGLES);
        let (mesh, palette) = out.split_at_mut(size);
        let transform = |v: &[f32], joint: usize, p: &[f32]| -> [f32; 3] {
            let m = &p[3 + joint * 16..];
            std::array::from_fn(|axis| {
                m[axis] * v[0] + m[axis + 4] * v[1] + m[axis + 8] * v[2] + m[axis + 12]
            })
        };
        for (key, rising) in [
            (0., false),
            (116., false),
            (124., false),
            (171., false),
            (171., true),
            (205., false),
            (224., false),
            (252., false),
        ] {
            update_katana_palette(key, rising, palette).unwrap();
            for &i in &grip {
                let v = &mesh[i * GPU_VIEWMODEL_VERTEX_STRIDE..];
                assert_eq!(v[5], 0.);
                assert_eq!(
                    transform(v, v[3] as usize, palette),
                    transform(v, 0, palette)
                );
            }
        }
    }

    #[test]
    fn blade_skin_fits_existing_shader_and_only_palette_changes() {
        let size = TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
        let mut out = vec![0.; size + GPU_VIEWMODEL_METADATA_FLOATS];
        assert_eq!(render(&mut out), Ok(TRIANGLES));
        let (vertices, tail) = out.split_at_mut(size);
        let mut blends = 0;
        let mut outline = 0;
        let mut used = [false; JOINTS];
        for v in vertices.chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE) {
            used[v[3] as usize] = true;
            assert!(v[4] < JOINTS as f32);
            assert!(v[5..8].iter().all(|x| (0.0..=1.0).contains(x)));
            blends += usize::from(v[5] > 0.0);
            outline += usize::from(v[8] == 0.0);
        }
        assert!(used.iter().all(|x| *x) && blends > 0 && outline > 0);
        let rest = tail.to_vec();
        for key in 0..KEYS {
            update_berserk_palette(key as f32, tail).unwrap();
            assert!(tail.iter().all(|v| v.is_finite()));
            assert_eq!(tail[18], 1.0);
            if [90, 151, 194, 221, 271].contains(&key) {
                assert!(tail.iter().zip(&rest).all(|(a, b)| (a - b).abs() < 1e-4));
            }
        }
        for key in [118.5, 171., 205., 224., 252.] {
            update_berserk_palette(key, tail).unwrap();
            assert_ne!(tail, rest.as_slice());
        }
        assert_eq!(
            update_berserk_palette(f32::NAN, tail),
            Err(ViewmodelError::NonFinitePose)
        );
        out.pop();
        assert_eq!(render(&mut out), Err(ViewmodelError::OutputBufferTooSmall));
    }
}
