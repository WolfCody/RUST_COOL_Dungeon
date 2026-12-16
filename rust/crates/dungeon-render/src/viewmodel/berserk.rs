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

#[cfg(test)]
mod tests {
    use super::*;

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
