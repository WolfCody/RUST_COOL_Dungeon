// SPDX-License-Identifier: GPL-3.0-or-later
//! Джек Потрошитель. tools/pack_jack_the_ripper.py bakes the owner's rigid
//! GLB skin. Only the joint palette and the animated socket change per frame.

use super::{ViewmodelError, ViewmodelPose, GPU_VIEWMODEL_VERTEX_STRIDE};

pub(super) const TRIANGLES: usize = 7_718;
const PACKED_STRIDE: usize = 12;
const VERTICES: &[u8; TRIANGLES * 3 * PACKED_STRIDE] =
    include_bytes!("../../assets/models/jack_the_ripper/vertices.bin");

pub(super) const JOINTS: usize = 10;
const FLOATS: usize = 3 + JOINTS * 16;
const FPS: f32 = 30.0;
const IDLE: usize = 61;
const FIRE: usize = 13;
const PUMP: usize = 21;
const POSES: &[u8; (IDLE + FIRE + PUMP) * FLOATS * 4] =
    include_bytes!("../../assets/models/jack_the_ripper/poses.bin");

/// Interpolate the exported 30 Hz frames at the simulation rate. Duplicate
/// endpoints are included in each clip and must never cost an extra tick.
fn sample(pose: ViewmodelPose, out: &mut [f32]) {
    let (offset, count, frame) = match pose.shot_elapsed {
        Some(t) if t * FPS >= (FIRE - 1) as f32 => (IDLE + FIRE, PUMP, t * FPS - (FIRE - 1) as f32),
        Some(t) => (IDLE, FIRE, t * FPS),
        None => (
            0,
            IDLE,
            (pose.idle_seconds * FPS).rem_euclid((IDLE - 1) as f32),
        ),
    };
    let frame = frame.clamp(0.0, (count - 1) as f32);
    let a = offset + frame as usize;
    let b = (a + 1).min(offset + count - 1);
    for (i, dest) in out.iter_mut().enumerate() {
        let read = |key: usize| {
            let p = (key * FLOATS + i) * 4;
            f32::from_le_bytes([POSES[p], POSES[p + 1], POSES[p + 2], POSES[p + 3]])
        };
        let x = read(a);
        *dest = x + (read(b) - x) * frame.fract();
    }
}

pub(super) fn socket(pose: ViewmodelPose) -> [f32; 3] {
    let mut xyz = [0.0; 3];
    sample(pose, &mut xyz);
    xyz
}

pub(super) fn write_palette(pose: ViewmodelPose, out: &mut [f32]) -> Result<(), ViewmodelError> {
    pose.gpu_geometry_key()?;
    let start = out
        .len()
        .checked_sub(FLOATS)
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    sample(pose, &mut out[start..]);
    Ok(())
}

pub(super) fn render(pose: ViewmodelPose, out: &mut [f32]) -> Result<usize, ViewmodelError> {
    const SIZE: usize = TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE;
    if out.len() < SIZE + FLOATS {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }
    out[SIZE..].fill(0.0);
    write_palette(pose, out)?;
    // Keep the shared GLES stride. The unlit shader uses normal.x for the
    // rigid joint index and a black tint for the inverted outline.
    for (v, src) in out[..SIZE]
        .chunks_exact_mut(GPU_VIEWMODEL_VERTEX_STRIDE)
        .zip(VERTICES.chunks_exact(PACKED_STRIDE))
    {
        let pos = |i: usize| f32::from(i16::from_le_bytes([src[i], src[i + 1]])) / 32767.0;
        let uv = |i: usize| f32::from(u16::from_le_bytes([src[i], src[i + 1]])) / 65536.0;
        let tint = if src[11] == 0 { 1.0 } else { 0.0 };
        v.copy_from_slice(&[
            pos(0),
            pos(2),
            pos(4),
            f32::from(src[10]),
            0.0,
            0.0,
            uv(6),
            uv(8),
            tint,
            tint,
            tint,
            1.0,
        ]);
    }
    Ok(TRIANGLES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skin_is_bounded_and_keeps_lit_faces_outline_and_both_paws() {
        let mut out = vec![0.0; TRIANGLES * 3 * GPU_VIEWMODEL_VERTEX_STRIDE + FLOATS];
        assert_eq!(render(ViewmodelPose::default(), &mut out), Ok(TRIANGLES));
        assert!(out.iter().all(|v| v.is_finite()));
        let mut joints = [false; JOINTS];
        let mut outline = 0;
        for v in out[..out.len() - FLOATS].chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE) {
            joints[v[3] as usize] = true;
            assert!((0.0..=1.0).contains(&v[6]) && (0.0..=1.0).contains(&v[7]));
            outline += usize::from(v[8] == 0.0);
        }
        assert_eq!(
            joints,
            [false, true, true, true, true, true, true, true, false, true]
        );
        assert!(outline > 0 && outline < TRIANGLES * 3);
        out.pop();
        assert_eq!(
            render(ViewmodelPose::default(), &mut out),
            Err(ViewmodelError::OutputBufferTooSmall)
        );
    }

    #[test]
    fn clips_move_the_rig_together_and_return_to_the_rest_socket() {
        let frame = |shot_elapsed, idle_seconds| {
            let pose = ViewmodelPose {
                shot_elapsed,
                idle_seconds,
                ..Default::default()
            };
            let mut values = [0.0; FLOATS];
            write_palette(pose, &mut values).unwrap();
            assert_eq!(values[..3], socket(pose));
            assert!(values.iter().all(|v| v.is_finite()));
            values
        };
        let rest = frame(None, 0.0);
        assert_eq!(rest, frame(None, 2.0));
        assert_ne!(rest, frame(None, 0.5));
        assert!((rest[0] - 0.795).abs() < 0.0001);
        let fire = frame(Some(1.0 / FPS), 0.0);
        assert!(fire[1] > rest[1] + 0.08);
        let joint = |id: usize| 3 + 16 * id..3 + 16 * (id + 1);
        for id in [4, 5, 7] {
            assert_ne!(rest[joint(id)], fire[joint(id)]);
        }
        let pump = frame(Some(0.68), 0.0);
        for id in [2, 3, 6] {
            assert_ne!(rest[joint(id)], pump[joint(id)]);
        }
        let end = frame(Some(32.0 / FPS), 0.0);
        for i in 0..3 {
            assert!((end[i] - rest[i]).abs() < 1e-5);
        }
    }
}
