//! CPU-side camera-facing sprite geometry for the FPS world renderer.
//!
//! Gameplay/animation state is supplied by the Rust FPS runtime. This module
//! turns that state into world-space vertices; the Android host only uploads
//! the resulting buffers and submits GLES draw calls.

/// Position XYZ followed by atlas UV.
pub type BillboardVertex = [f32; 5];

pub const BILLBOARD_VERTEX_COUNT: usize = 6;
pub const BILLBOARD_VERTEX_FLOATS: usize = BILLBOARD_VERTEX_COUNT * 5;

/// Build the six vertices for one original 16x15-pixel RatSprite atlas frame.
///
/// The horizontal camera-right basis makes the quad face the camera while its
/// feet stay on the sampled floor plane. UVs sample texel centres so nearest
/// filtering cannot bleed pixels from adjacent frames.
pub fn rat_billboard_vertices(
    x: f32,
    y: f32,
    floor_z: f32,
    frame: u32,
    flip: bool,
    camera_right_x: f32,
    camera_right_y: f32,
) -> Option<[BillboardVertex; BILLBOARD_VERTEX_COUNT]> {
    if ![x, y, floor_z, camera_right_x, camera_right_y]
        .into_iter()
        .all(f32::is_finite)
    {
        return None;
    }

    let frame = frame.min(63);
    let column = frame % 16;
    let row = frame / 16;

    let mut u_left = (column as f32 * 16.0 + 0.5) / 256.0;
    let mut u_right = (column as f32 * 16.0 + 15.5) / 256.0;
    if flip {
        core::mem::swap(&mut u_left, &mut u_right);
    }
    let v_top = (row as f32 * 15.0 + 0.5) / 64.0;
    let v_bottom = (row as f32 * 15.0 + 14.5) / 64.0;

    let half_width = 0.22;
    let top_z = floor_z + 0.34;
    let left_x = x - camera_right_x * half_width;
    let left_y = y - camera_right_y * half_width;
    let right_x = x + camera_right_x * half_width;
    let right_y = y + camera_right_y * half_width;

    Some([
        [left_x, left_y, floor_z, u_left, v_bottom],
        [right_x, right_y, floor_z, u_right, v_bottom],
        [right_x, right_y, top_z, u_right, v_top],
        [left_x, left_y, floor_z, u_left, v_bottom],
        [right_x, right_y, top_z, u_right, v_top],
        [left_x, left_y, top_z, u_left, v_top],
    ])
}

/// Build a flat, camera-oriented ground ellipse for a rat billboard.
pub fn rat_shadow_vertices(
    x: f32,
    y: f32,
    floor_z: f32,
    camera_right_x: f32,
    camera_right_y: f32,
    camera_forward_x: f32,
    camera_forward_y: f32,
) -> Option<[BillboardVertex; BILLBOARD_VERTEX_COUNT]> {
    if ![
        x,
        y,
        floor_z,
        camera_right_x,
        camera_right_y,
        camera_forward_x,
        camera_forward_y,
    ]
    .into_iter()
    .all(f32::is_finite)
    {
        return None;
    }

    let half_width = 0.34;
    let half_depth = 0.16;
    let z = floor_z + 0.012;
    let left_x = x - camera_right_x * half_width;
    let left_y = y - camera_right_y * half_width;
    let right_x = x + camera_right_x * half_width;
    let right_y = y + camera_right_y * half_width;
    let back_x = -camera_forward_x * half_depth;
    let back_y = -camera_forward_y * half_depth;
    let front_x = camera_forward_x * half_depth;
    let front_y = camera_forward_y * half_depth;

    Some([
        [left_x + back_x, left_y + back_y, z, 0.0, 0.0],
        [right_x + back_x, right_y + back_y, z, 1.0, 0.0],
        [right_x + front_x, right_y + front_y, z, 1.0, 1.0],
        [left_x + back_x, left_y + back_y, z, 0.0, 0.0],
        [right_x + front_x, right_y + front_y, z, 1.0, 1.0],
        [left_x + front_x, left_y + front_y, z, 0.0, 1.0],
    ])
}

#[cfg(test)]
mod tests {
    use super::{rat_billboard_vertices, rat_shadow_vertices};

    #[test]
    fn billboard_feet_stay_on_floor_and_head_uses_expected_height() {
        let vertices = rat_billboard_vertices(2.0, 3.0, 0.75, 0, false, 1.0, 0.0)
            .expect("finite billboard input");
        assert!((vertices[0][0] - 1.78).abs() < 0.00001);
        assert!((vertices[1][0] - 2.22).abs() < 0.00001);
        assert!((vertices[0][2] - 0.75).abs() < 0.00001);
        assert!((vertices[1][2] - 0.75).abs() < 0.00001);
        assert!((vertices[2][2] - 1.09).abs() < 0.00001);
        assert!((vertices[5][2] - 1.09).abs() < 0.00001);
    }

    #[test]
    fn atlas_uvs_sample_the_selected_frame_and_flip_only_horizontal_uv() {
        let normal = rat_billboard_vertices(0.0, 0.0, 0.0, 18, false, 1.0, 0.0)
            .expect("finite billboard input");
        let flipped = rat_billboard_vertices(0.0, 0.0, 0.0, 18, true, 1.0, 0.0)
            .expect("finite billboard input");

        let expected_left = (2.0 * 16.0 + 0.5) / 256.0;
        let expected_right = (2.0 * 16.0 + 15.5) / 256.0;
        let expected_top = (1.0 * 15.0 + 0.5) / 64.0;
        let expected_bottom = (1.0 * 15.0 + 14.5) / 64.0;
        assert_eq!(normal[0][3], expected_left);
        assert_eq!(normal[1][3], expected_right);
        assert_eq!(normal[0][4], expected_bottom);
        assert_eq!(normal[2][4], expected_top);
        assert_eq!(flipped[0][3], expected_right);
        assert_eq!(flipped[1][3], expected_left);
        assert_eq!(flipped[0][4], expected_bottom);
        assert_eq!(flipped[2][4], expected_top);
    }

    #[test]
    fn ground_shadow_is_offset_above_floor_and_uses_camera_basis() {
        let vertices =
            rat_shadow_vertices(1.0, 2.0, 0.5, 1.0, 0.0, 0.0, 1.0).expect("finite shadow input");
        assert!((vertices[0][0] - 0.66).abs() < 0.00001);
        assert!((vertices[0][1] - 1.84).abs() < 0.00001);
        assert!((vertices[0][2] - 0.512).abs() < 0.00001);
        assert!((vertices[2][0] - 1.34).abs() < 0.00001);
        assert!((vertices[2][1] - 2.16).abs() < 0.00001);
        assert!((vertices[5][0] - 0.66).abs() < 0.00001);
        assert!((vertices[5][1] - 2.16).abs() < 0.00001);
        assert!((vertices[5][2] - 0.512).abs() < 0.00001);
        assert_eq!(vertices[0][3], 0.0);
        assert_eq!(vertices[0][4], 0.0);
        assert_eq!(vertices[2][3], 1.0);
        assert_eq!(vertices[2][4], 1.0);
        assert_eq!(vertices[5][3], 0.0);
        assert_eq!(vertices[5][4], 1.0);
    }

    #[test]
    fn non_finite_billboard_and_shadow_inputs_are_rejected() {
        assert!(rat_billboard_vertices(f32::NAN, 0.0, 0.0, 0, false, 1.0, 0.0).is_none());
        assert!(rat_shadow_vertices(0.0, 0.0, 0.0, 1.0, 0.0, f32::INFINITY, 1.0).is_none());
    }
}
