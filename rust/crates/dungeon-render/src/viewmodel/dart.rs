//! First-person tavern dart, reusing the selected avatar's authored support paw.
use super::{
    black_wolf_dzek, cross, normalize, MeshPart, ViewmodelAvatar, ViewmodelError, ViewmodelKind,
    GPU_VIEWMODEL_METADATA_FLOATS, GPU_VIEWMODEL_VERTEX_STRIDE,
};

pub const DART_RELEASE_SECONDS: f32 = 22.0 / 120.0;
pub const DART_ANIMATION_SECONDS: f32 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DartPose {
    /// Negative while aiming; otherwise elapsed simulation time since press.
    pub elapsed: f32,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl DartPose {
    fn path(self, avatar: ViewmodelAvatar) -> ([f32; 3], f32) {
        let t = self.elapsed;
        let (reach, windup) = if t < 0.0 {
            (0.0, 0.0)
        } else if t < 0.12 {
            (0.0, ease(t / 0.12))
        } else if t < DART_RELEASE_SECONDS {
            let s = ease((t - 0.12) / (DART_RELEASE_SECONDS - 0.12));
            (s, 1.0 - s)
        } else {
            (
                1.0 - ease(
                    (t - DART_RELEASE_SECONDS) / (DART_ANIMATION_SECONDS - DART_RELEASE_SECONDS),
                ),
                0.0,
            )
        };
        let operator = avatar != ViewmodelAvatar::Standard;
        let scale = if operator { 1.16 } else { 1.0 };
        let shift = [
            -0.36 + scale * (0.42 * reach - 0.43 * windup),
            0.05 + scale * (0.22 * reach + 0.13 * windup),
            0.36 - scale * (0.20 * reach + 0.11 * windup),
        ];
        let roll = if operator {
            -0.21 + 0.31 * windup - 0.24 * reach
        } else {
            0.03 + 0.23 * windup - 0.17 * reach
        };
        (shift, roll)
    }
}

pub fn render_dart_viewmodel_gpu(
    avatar: ViewmodelAvatar,
    visual: DartPose,
    output: &mut [f32],
) -> Result<(), ViewmodelError> {
    if !visual.elapsed.is_finite() {
        return Err(ViewmodelError::NonFinitePose);
    }
    let rig = black_wolf_dzek::mesh_for(ViewmodelKind::Ak102, avatar)?;
    let hand = rig
        .triangles
        .iter()
        .filter(|tri| tri.part == MeshPart::SupportPaw);
    let held = visual.elapsed < DART_RELEASE_SECONDS;
    const DART_TRIANGLES: usize = 20;
    let float_count = (hand.clone().count() + usize::from(held) * DART_TRIANGLES)
        * 3
        * GPU_VIEWMODEL_VERTEX_STRIDE
        + GPU_VIEWMODEL_METADATA_FLOATS;
    if float_count > output.len() {
        return Err(ViewmodelError::OutputBufferTooSmall);
    }

    output.fill(0.0);
    let anchor = if avatar != ViewmodelAvatar::Standard {
        rig.dzek_anchors[1]
    } else {
        rig.pistol_rig
            .map_or(rig.dzek_anchors[1], |pistol| pistol.rest)
    };
    let (shift, roll) = visual.path(avatar);
    let (sin, cos) = roll.sin_cos();
    let point = |[x, y, z]: [f32; 3]| {
        let y = y - anchor[1];
        let z = z - anchor[2];
        [
            x + shift[0],
            anchor[1] + y * cos - z * sin + shift[1],
            anchor[2] + y * sin + z * cos + shift[2],
        ]
    };
    let mut count = 0;
    for tri in hand {
        let tri = black_wolf_dzek::outfit(tri, anchor, avatar, false);
        triangle(
            output,
            &mut count,
            tri.points.map(point),
            tri.uv,
            tri.base_color,
        );
    }
    if held {
        let p =
            |x: f32, y: f32, z: f32| point([anchor[0] + x, anchor[1] + y + 0.10, anchor[2] + z]);
        let axis = |x: f32, side: usize, radius: f32| {
            let (y, z) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][side];
            p(x, y * radius, z * radius)
        };
        for side in 0..4 {
            let n = (side + 1) % 4;
            let a = axis(-0.17, side, 0.019);
            let b = axis(0.30, side, 0.023);
            let c = axis(0.30, n, 0.023);
            let d = axis(-0.17, n, 0.019);
            triangle(output, &mut count, [a, c, b], None, [0.69, 0.68, 0.63]);
            triangle(output, &mut count, [a, d, c], None, [0.69, 0.68, 0.63]);
            triangle(
                output,
                &mut count,
                [b, c, p(0.43, 0.0, 0.0)],
                None,
                [0.76, 0.75, 0.70],
            );
            let base = axis(-0.12, side, 0.012);
            let tail = axis(-0.31, side, 0.012);
            let fin = axis(-0.27, side, 0.092);
            triangle(
                output,
                &mut count,
                [base, tail, fin],
                None,
                [0.76, 0.23, 0.07],
            );
            triangle(
                output,
                &mut count,
                [fin, tail, base],
                None,
                [0.76, 0.23, 0.07],
            );
        }
    }
    Ok(())
}

fn triangle(
    output: &mut [f32],
    count: &mut usize,
    points: [[f32; 3]; 3],
    uv: Option<[[f32; 2]; 3]>,
    color: [f32; 3],
) {
    let normal = normalize(cross(
        core::array::from_fn(|i| points[1][i] - points[0][i]),
        core::array::from_fn(|i| points[2][i] - points[0][i]),
    ));
    for (i, p) in points.iter().enumerate() {
        let start = (*count * 3 + i) * GPU_VIEWMODEL_VERTEX_STRIDE;
        let v = &mut output[start..start + GPU_VIEWMODEL_VERTEX_STRIDE];
        v[..3].copy_from_slice(p);
        v[3..6].copy_from_slice(&normal);
        if let Some(uv) = uv {
            v[6..8].copy_from_slice(&uv[i]);
        }
        v[8..11].copy_from_slice(&color);
        v[11] = 1.0;
    }
    *count += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_operator_atlas_and_standard_paw_with_distinct_motion() {
        let mut out =
            vec![0.0; 600 * 3 * GPU_VIEWMODEL_VERTEX_STRIDE + GPU_VIEWMODEL_METADATA_FLOATS];
        let mut last = Vec::new();
        for avatar in [ViewmodelAvatar::Standard, ViewmodelAvatar::BlackWolfDzek] {
            let render = |t, out: &mut [f32]| {
                render_dart_viewmodel_gpu(avatar, DartPose { elapsed: t }, out).unwrap()
            };
            render(-1.0, &mut out);
            assert!(out.iter().all(|v| v.is_finite()));
            assert_eq!(
                out.chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
                    .any(|v| v[6] <= -1.0),
                avatar == ViewmodelAvatar::BlackWolfDzek
            );
            let ready = out.clone();
            render(0.12, &mut out);
            assert_ne!(ready, out);
            let windup = out.clone();
            render(DART_RELEASE_SECONDS, &mut out);
            assert_ne!(windup, out);
            assert!(
                ready
                    .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
                    .filter(|v| v[11] == 1.0)
                    .count()
                    > out
                        .chunks_exact(GPU_VIEWMODEL_VERTEX_STRIDE)
                        .filter(|v| v[11] == 1.0)
                        .count()
            );
            render(DART_ANIMATION_SECONDS, &mut out);
            if !last.is_empty() {
                assert_ne!(last, out);
            }
            last = out.clone();
        }
    }
}
