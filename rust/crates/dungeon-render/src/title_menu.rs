//! Isolated title-screen layout, input decisions, animation and low-resolution raster.
pub const ACTIONS: usize = 12;
pub const PACKET: usize = 65;
pub const FRAME_MS: u32 = 100;
pub const UPLOAD: u64 = 1 << 62;
const INITIALIZED: u64 = 1 << 35;
const VIEW: usize = 11;
const YOUTUBE: usize = 6;
const BADGES: usize = 8;

// Actions: play, FPS, rankings, journal, settings, updates, about, lab,
// badges, exit, new run, hide/restore. Four noninteractive text bounds follow.
pub fn layout(view: [f32; 6]) -> Option<[f32; PACKET]> {
    let [w, h, l, t, r, b] = view;
    if !view.iter().all(|v| v.is_finite() && *v >= 0.0) || w < 80.0 || h < 80.0 {
        return None;
    }
    let l = l.min(w * 0.2);
    let r = r.min(w * 0.2);
    let t = t.min(h * 0.2);
    let b = b.min(h * 0.2);
    let sw = w - l - r;
    let sh = h - t - b;
    let safe = [l / w, t / h, sw / w, sh / h];
    let mut boxes = [[0.0; 4]; 16];
    if sw >= sh {
        boxes[0] = [0.035, 0.395, 0.34, 0.17];
        boxes[1] = [0.035, 0.590, 0.34, 0.155];
        boxes[10] = [0.035, 0.770, 0.34, 0.12];
        for (row, id) in [2, 3, 8, 4].into_iter().enumerate() {
            boxes[id] = [0.645, 0.155 + row as f32 * 0.133, 0.32, 0.115];
        }
        boxes[7] = [0.645, 0.687, 0.15, 0.115];
        boxes[5] = [0.810, 0.687, 0.155, 0.115];
        boxes[6] = [0.645, 0.820, 0.15, 0.115];
        boxes[9] = [0.810, 0.820, 0.155, 0.115];
        boxes[11] = [0.425, 0.855, 0.15, 0.115];
        boxes[12] = [0.035, 0.075, 0.37, 0.125];
        boxes[13] = [0.035, 0.205, 0.37, 0.14];
        boxes[14] = [0.645, 0.055, 0.32, 0.07];
        boxes[15] = [0.645, 0.945, 0.32, 0.04];
    } else {
        boxes[0] = [0.07, 0.29, 0.86, 0.125];
        boxes[1] = [0.07, 0.43, 0.42, 0.095];
        boxes[10] = [0.51, 0.43, 0.42, 0.095];
        for (i, id) in [2, 3, 8, 4, 7, 5, 6, 9].into_iter().enumerate() {
            boxes[id] = [
                0.07 + (i % 2) as f32 * 0.44,
                0.54 + (i / 2) as f32 * 0.099,
                0.42,
                0.087,
            ];
        }
        boxes[11] = [0.07, 0.937, 0.25, 0.053];
        boxes[12] = [0.07, 0.045, 0.86, 0.09];
        boxes[13] = [0.07, 0.138, 0.86, 0.09];
        boxes[14] = [0.07, 0.235, 0.86, 0.04];
        boxes[15] = [0.55, 0.948, 0.38, 0.035];
    }
    let mut out = [0.0; PACKET];
    for (dst, [x, y, rw, rh]) in out[..64].chunks_exact_mut(4).zip(boxes) {
        dst.copy_from_slice(&[
            safe[0] + x * safe[2],
            safe[1] + y * safe[3],
            rw * safe[2],
            rh * safe[3],
        ]);
    }
    out[64] = (w / h).clamp(0.4, 3.5);
    Some(out)
}

/// Welcome shares the title raster and packet ABI, with negative aspect as
/// its mode tag and zero rectangles for inactive actions.
pub fn welcome_layout(view: [f32; 6], changes: bool) -> Option<[f32; PACKET]> {
    let mut out = layout(view)?;
    let [w, h, l, t, r, b] = view;
    let l = l.min(w * 0.2);
    let r = r.min(w * 0.2);
    let t = t.min(h * 0.2);
    let b = b.min(h * 0.2);
    let sw = w - l - r;
    let sh = h - t - b;
    out[..64].fill(0.0);
    let mut boxes = [[0.0; 4]; 16];
    boxes[12] = [0.075, 0.065, 0.85, 0.125];
    boxes[13] = [0.075, 0.20, 0.85, 0.065];
    boxes[14] = [0.075, 0.30, 0.85, 0.45];
    boxes[15] = [0.075, 0.95, 0.85, 0.035];
    if sw >= sh {
        boxes[0] = [0.075, 0.79, if changes { 0.37 } else { 0.49 }, 0.14];
        boxes[1] = if changes {
            [0.465, 0.79, 0.22, 0.14]
        } else {
            [0.585, 0.79, 0.34, 0.14]
        };
        if changes {
            boxes[2] = [0.705, 0.79, 0.22, 0.14];
        }
    } else {
        boxes[14][3] = 0.39;
        boxes[0] = [0.075, 0.72, 0.85, 0.105];
        boxes[1] = [0.075, 0.845, if changes { 0.41 } else { 0.85 }, 0.09];
        if changes {
            boxes[2] = [0.515, 0.845, 0.41, 0.09];
        }
    }
    for (dst, [x, y, rw, rh]) in out[..64].chunks_exact_mut(4).zip(boxes) {
        if rw > 0.0 && rh > 0.0 {
            dst.copy_from_slice(&[(l + x * sw) / w, (t + y * sh) / h, rw * sw / w, rh * sh / h]);
        }
    }
    out[64] = -out[64];
    Some(out)
}

/// Legacy single-entry layout. Preserve the classic packet ABI
/// for older clients, while reserving the welcome area only when needed.
pub fn fps_only_layout(view: [f32; 6], briefing: bool) -> Option<[f32; PACKET]> {
    let mut out = welcome_layout(view, false)?;
    let wide = view[0] - view[2].min(view[0] * 0.2) - view[4].min(view[0] * 0.2)
        >= view[1] - view[3].min(view[1] * 0.2) - view[5].min(view[1] * 0.2);
    if wide {
        out[2] = out[4] + out[6] - out[0];
    }
    out[4..48].fill(0.0);
    if !briefing {
        // Keep the corridor unobstructed; the small reserved text strip
        // never overlaps the entry action.
        out[59] *= 0.1;
    }
    Some(out)
}

/// Single-action front page. Keeping the terminal's title and entry bounds
/// lets a long press reveal the tools without moving the player's finger.
pub fn front_page_layout(view: [f32; 6], briefing: bool) -> Option<[f32; PACKET]> {
    let mut out = terminal_layout(view, briefing)?;
    out[4..ACTIONS * 4].fill(0.0);
    Some(out)
}

/// The expanded terminal keeps slot 0 as its only campaign entrance.
/// Slots 4/5/6/7/8/11 are utility actions, never play.
pub fn terminal_layout(view: [f32; 6], briefing: bool) -> Option<[f32; PACKET]> {
    let mut out = welcome_layout(view, false)?;
    let [w, h, l, t, r, b] = view;
    let l = l.min(w * 0.2);
    let t = t.min(h * 0.2);
    let sw = w - l - r.min(w * 0.2);
    let sh = h - t - b.min(h * 0.2);
    let mut boxes = [[0.0; 4]; 16];
    boxes[12] = [0.065, 0.065, 0.87, 0.125];
    boxes[13] = [0.065, 0.202, 0.87, 0.063];
    boxes[15] = [0.065, 0.945, 0.25, 0.04];
    if sw >= sh {
        boxes[VIEW] = [0.40, 0.908, 0.20, 0.08];
        boxes[YOUTUBE] = [0.745, 0.908, 0.19, 0.08];
        boxes[0] = [0.065, 0.718, 0.39, 0.175];
        if briefing {
            boxes[14] = [0.065, 0.30, 0.87, 0.26];
            boxes[7] = [0.48, 0.591, 0.12, 0.135];
            boxes[BADGES] = [0.48, 0.748, 0.12, 0.135];
            boxes[4] = [0.615, 0.748, 0.16, 0.135];
            boxes[5] = [0.79, 0.748, 0.145, 0.135];
        } else {
            boxes[14] = [0.065, 0.31, 0.39, 0.30];
            boxes[7] = [0.705, 0.288, 0.23, 0.135];
            boxes[BADGES] = [0.705, 0.445, 0.23, 0.135];
            boxes[4] = [0.705, 0.602, 0.23, 0.135];
            boxes[5] = [0.705, 0.759, 0.23, 0.135];
        }
    } else {
        boxes[VIEW] = [0.68, 0.912, 0.255, 0.076];
        boxes[YOUTUBE] = [0.365, 0.912, 0.27, 0.076];
        boxes[14] = [0.065, 0.29, 0.87, 0.305];
        boxes[0] = [0.065, 0.625, 0.54, 0.135];
        boxes[7] = [0.625, 0.611, 0.31, 0.073];
        boxes[BADGES] = [0.625, 0.697, 0.31, 0.073];
        boxes[4] = [0.065, 0.785, 0.425, 0.112];
        boxes[5] = [0.51, 0.785, 0.425, 0.112];
    }
    out[..64].fill(0.0);
    for (dst, [x, y, rw, rh]) in out[..64].chunks_exact_mut(4).zip(boxes) {
        if rw > 0.0 && rh > 0.0 {
            dst.copy_from_slice(&[(l + x * sw) / w, (t + y * sh) / h, rw * sw / w, rh * sh / h]);
        }
    }
    Some(out)
}

fn inside(rect: &[f32], x: f32, y: f32) -> bool {
    x >= rect[0] && x < rect[0] + rect[2] && y >= rect[1] && y < rect[1] + rect[3]
}

pub fn hit(packet: &[f32; PACKET], x: f32, y: f32, hidden: bool) -> i32 {
    for (i, rect) in packet.chunks_exact(4).take(ACTIONS).enumerate() {
        if (!hidden || i == VIEW) && inside(rect, x, y) {
            return i as i32;
        }
    }
    -1
}

pub fn valid_packet(packet: &[f32; PACKET]) -> bool {
    (0.4..=3.5).contains(&packet[64].abs())
        && packet[..64].chunks_exact(4).enumerate().all(|(i, r)| {
            if packet[64] < 0.0 && (1..12).contains(&i) && r == [0.0; 4] {
                return true;
            }
            r.iter().all(|v| v.is_finite() && *v >= 0.0)
                && r[2] > 0.0
                && r[3] > 0.0
                && r[0] + r[2] <= 1.000001
                && r[1] + r[3] <= 1.000001
        })
}

fn action(id: i32) -> u64 {
    if (0..ACTIONS as i32).contains(&id) {
        (id + 1) as u64
    } else {
        0
    }
}

/// Stateless packed clock. Only Rust decides frame cadence and press pulse.
/// A held button or hover change can request an immediate visual update.
pub fn advance(old: u64, elapsed: f32, pressed: i32, hovered: i32, tap: bool, hidden: bool) -> u64 {
    let old = old & !UPLOAD;
    let dt = if elapsed.is_finite() {
        (elapsed.clamp(0.0, 0.25) * 1000.0).round() as u32
    } else {
        0
    };
    let last = (old & 0xffff) as u32;
    let ms = (last + dt) % 60_000;
    let press = action(pressed);
    let hover = action(hovered);
    let previous_press = (old >> 24) & 15;
    let pulse = if tap || (press != 0 && previous_press != press) {
        180
    } else {
        (((old >> 16) & 255) as u32).saturating_sub(dt)
    };
    let next = u64::from(ms)
        | (u64::from(pulse) << 16)
        | (press << 24)
        | (hover << 28)
        | (u64::from(hidden) << 32)
        | INITIALIZED;
    let changed = old & INITIALIZED == 0
        || last / FRAME_MS != ms / FRAME_MS
        || (old >> 24) != (next >> 24)
        || tap;
    next | if changed { UPLOAD } else { 0 }
}

fn hash(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^ (n >> 16)
}

fn sat(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn write(out: &mut [i8], offset: usize, rgb: [f32; 3]) {
    for i in 0..3 {
        out[offset + i] = (rgb[i].clamp(0.0, 255.0) as u8) as i8;
    }
    out[offset + 3] = -1;
}

// Convert the normalized hit rectangles to half-open pixel spans once per
// raster. Use exactly the same sample centres and comparisons as hit(), not
// rounded screen coordinates: a seam pixel must never change its owner.
#[derive(Clone, Copy)]
struct PixelSpan {
    x: (usize, usize),
    y: (usize, usize),
}

fn sample_centres(extent: usize) -> [f32; 256] {
    std::array::from_fn(|i| (i as f32 + 0.5) / extent as f32)
}

fn pixel_interval(samples: &[f32], start: f32, length: f32) -> (usize, usize) {
    (
        samples.partition_point(|&value| value < start),
        samples.partition_point(|&value| value < start + length),
    )
}

fn action_spans(
    packet: &[f32; PACKET],
    xs: &[f32],
    ys: &[f32],
    hidden: bool,
) -> [PixelSpan; ACTIONS] {
    std::array::from_fn(|i| {
        let r = &packet[i * 4..i * 4 + 4];
        if (hidden && i != VIEW) || r[2] == 0.0 || r[3] == 0.0 {
            return PixelSpan {
                x: (0, 0),
                y: (0, 0),
            };
        }
        PixelSpan {
            x: pixel_interval(xs, r[0], r[2]),
            y: pixel_interval(ys, r[1], r[3]),
        }
    })
}

fn action_row(spans: &[PixelSpan; ACTIONS], y: usize, ids: &mut [i8]) {
    ids.fill(-1);
    // hit() returns the lowest matching action index even if a supplied
    // packet overlaps. Paint the higher indices first to preserve that rule.
    for (id, span) in spans.iter().enumerate().rev() {
        if (span.y.0..span.y.1).contains(&y) {
            ids[span.x.0..span.x.1].fill(id as i8);
        }
    }
}

/// 256x144 (or portrait transpose), ten updates/sec. A camera ray meets
/// corridor walls/floor/ceiling or distant door. No world session, assets,
/// allocations inside the raster loop or dependencies on platform graphics.
pub fn raster(
    packet: &[f32; PACKET],
    width: usize,
    height: usize,
    clock: u64,
    out: &mut [i8],
) -> bool {
    if !matches!((width, height), (256, 144) | (144, 256))
        || out.len() != width * height * 4
        || !valid_packet(packet)
    {
        return false;
    }
    let frame = ((clock & 0xffff) as u32) / FRAME_MS;
    let time = frame as f32 * 0.1;
    let pulse = ((clock >> 16) & 255) as f32 / 180.0;
    let pressed = ((clock >> 24) & 15) as usize;
    let hovered = ((clock >> 28) & 15) as usize;
    let hidden = clock & (1 << 32) != 0;
    let aspect = packet[64].abs();
    let xs = sample_centres(width);
    let ys = sample_centres(height);
    let spans = action_spans(packet, &xs[..width], &ys[..height], hidden);
    let sway = (time * 0.7).sin() * 0.018;
    let flicker = 0.82 + 0.12 * (time * 8.1).sin() + (hash(frame / 2) & 7) as f32 * 0.025;
    for (y, &v) in ys[..height].iter().enumerate() {
        let ry = (v - 0.48) * 1.65;
        let plane = 1.25 / ry.abs().max(0.0001);
        let scan = if y & 1 == 0 { 0.90 } else { 1.0 };
        for (x, &u) in xs[..width].iter().enumerate() {
            let rx = (u - 0.5 + sway) * aspect * 1.65;
            let wall = 1.8 / rx.abs().max(0.0001);
            let depth = wall.min(plane).min(23.0);
            let along = depth * 0.62;
            let coord = if wall < plane { ry * depth } else { rx * depth };
            let row = (along * 2.0).floor() as i32;
            let col = (coord * 1.4 + (row & 1) as f32 * 0.5).floor() as i32;
            let stone = (hash((row as u32).wrapping_mul(739) ^ col as u32) & 15) as f32;
            let seam = along.mul_add(2.0, 0.0).fract() < 0.055
                || (coord * 1.4 + (row & 1) as f32 * 0.5).rem_euclid(1.0) < 0.045;
            let rib = along.rem_euclid(2.5) < 0.19;
            let fog = 1.0 / (1.0 + depth * 0.14);
            let torch = sat(1.0 - ((along - 3.6).abs() * 0.47 + (ry * depth + 0.38).abs() * 0.34));
            let beam = sat(1.0 - (rx * rx * 0.18 + ry * ry * 0.54));
            let mut luminance = (23.0 + stone) * fog * beam;
            if seam {
                luminance *= 0.53;
            }
            if rib {
                luminance *= 0.46;
            }
            if plane < wall && ry < 0.0 {
                luminance *= 0.65;
            }
            let warm = torch * flicker * 34.0;
            let mut rgb = [
                luminance + warm,
                luminance * 1.04 + warm * 0.38,
                luminance * 1.05 + warm * 0.09,
            ];
            if depth >= 22.9 {
                let dx = rx * depth;
                let dy = ry * depth;
                let jamb = dx.abs() > 1.0 && dx.abs() < 1.20;
                let glint = (dx.abs() - 0.26).abs() < 0.09 && (dy + 0.11).abs() < 0.09;
                rgb = if glint && frame % 100 < 55 {
                    [58.0, 35.0, 19.0]
                } else if jamb {
                    [20.0, 24.0, 23.0]
                } else {
                    [5.0, 9.0, 10.0]
                };
            }
            let grain =
                (hash((x as u32).wrapping_mul(1973) ^ (y as u32).wrapping_mul(9277) ^ frame) & 7)
                    as f32
                    - 3.0;
            let vignette = sat(1.04 - ((u - 0.5).powi(2) + (v - 0.5).powi(2)) * 1.1);
            for channel in &mut rgb {
                *channel = ((*channel * scan * vignette + grain) / 3.0).round() * 3.0;
            }
            if hash((x as u32 / 2) ^ (y as u32 + frame / 3).wrapping_mul(65537)) % 1807 == 0 {
                rgb = [87.0, 63.0, 36.0];
            }
            write(out, (y * width + x) * 4, rgb);
        }
    }
    // One-pixel channel separation only on the peripheral world image.
    // Fixed row scratch keeps UI crisp and the cost independent of viewport size.
    let mut row = [0_i8; 256 * 4];
    let mut ids = [-1_i8; 256];
    for (y, &v) in ys[..height].iter().enumerate() {
        action_row(&spans, y, &mut ids[..width]);
        let pulse_line = pulse > 0.0 && (v - (1.0 - pulse)).abs() < 0.012;
        let start = y * width * 4;
        row[..width * 4].copy_from_slice(&out[start..start + width * 4]);
        for (x, &u) in xs[..width].iter().enumerate() {
            let shift = if u < 0.25 {
                -1
            } else if u > 0.75 {
                1
            } else {
                0
            };
            let red_x = (x as i32 + shift).clamp(0, width as i32 - 1) as usize;
            let blue_x = (x as i32 - shift).clamp(0, width as i32 - 1) as usize;
            let red = row[red_x * 4];
            let green = row[x * 4 + 1];
            let blue = row[blue_x * 4 + 2];
            let id = ids[x];
            let dim = !hidden && packet[64] < 0.0 && inside(&packet[56..60], u, v);
            let offset = (y * width + x) * 4;
            // Most corridor pixels are outside all panels. Their already
            // quantized channels need no byte-to-float-to-byte round trip.
            if id < 0 && !dim && !pulse_line {
                out[offset..offset + 4].copy_from_slice(&[red, green, blue, -1]);
                continue;
            }
            let mut rgb = [
                f32::from(red as u8),
                f32::from(green as u8),
                f32::from(blue as u8),
            ];
            // Dim the briefing area only in welcome mode, keeping the corridor visible.
            if dim {
                for channel in &mut rgb {
                    *channel = *channel * 0.27 + 5.0;
                }
            }
            // The same Rust rectangles supply both visible panels and hit targets.
            if id >= 0 {
                let i = id as usize;
                let rect = &packet[i * 4..i * 4 + 4];
                let px = (u - rect[0]) / rect[2];
                let py = (v - rect[1]) / rect[3];
                let cut = (px < 0.045 && py < 0.19 && px / 0.045 + py / 0.19 < 1.0)
                    || (px > 0.955 && py > 0.81 && (1.0 - px) / 0.045 + (1.0 - py) / 0.19 < 1.0);
                if !cut {
                    let active = pressed == i + 1;
                    let hover = hovered == i + 1;
                    let primary = i == 0;
                    let mint = i == 1 || (i == BADGES && packet[64] < 0.0);
                    // Slot 6 was About in the legacy (positive aspect) layout.
                    let youtube = i == YOUTUBE && packet[64] < 0.0;
                    let edge = !(0.018..=0.982).contains(&px) || !(0.06..=0.94).contains(&py);
                    let stripe = (primary || mint) && px < 0.045;
                    let boost = if active {
                        26.0
                    } else if hover {
                        13.0
                    } else {
                        0.0
                    };
                    rgb = if edge || stripe {
                        if primary {
                            [184.0 + boost, 145.0 + boost, 84.0 + boost]
                        } else if youtube {
                            [210.0, 67.0, 61.0]
                        } else if mint {
                            [93.0 + boost, 183.0 + boost, 157.0 + boost]
                        } else {
                            [63.0 + boost, 99.0 + boost, 94.0 + boost]
                        }
                    } else if primary {
                        [51.0 + boost, 43.0 + boost, 28.0 + boost]
                    } else if youtube {
                        [134.0, 28.0, 29.0]
                    } else if mint {
                        [15.0 + boost, 49.0 + boost, 44.0 + boost]
                    } else {
                        [19.0 + boost, 30.0 + boost, 31.0 + boost]
                    };
                    if active && (py * 12.0 + time * 5.0).fract() < 0.12 {
                        rgb[1] += 18.0;
                    }
                }
            }
            if pulse_line {
                rgb[0] += 11.0 * pulse;
                rgb[1] += 17.0 * pulse;
            }
            write(out, offset, rgb);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_area_layout_and_hitboxes() {
        for view in [
            [320.0, 180.0, 0.0, 0.0, 0.0, 0.0],
            [400.0, 180.0, 16.0, 5.0, 10.0, 3.0],
            [256.0, 192.0, 0.0, 0.0, 0.0, 0.0],
            [1536.0, 691.0, 60.0, 0.0, 0.0, 0.0],
            [240.0, 160.0, 3.0, 0.0, 10.0, 5.0],
            [160.0, 280.0, 4.0, 10.0, 4.0, 8.0],
        ] {
            let p = layout(view).unwrap();
            assert!(valid_packet(&p));
            // Include the title, signal and version when checking clearance.
            for i in 0..16 {
                let a = &p[i * 4..i * 4 + 4];
                assert!(a[0] >= view[2] / view[0]);
                assert!(a[1] >= view[3] / view[1]);
                assert!(a[0] + a[2] <= 1.0 - view[4] / view[0]);
                assert!(a[1] + a[3] <= 1.0 - view[5] / view[1]);
                let x = a[0] + a[2] * 0.5;
                let y = a[1] + a[3] * 0.5;
                assert_eq!(
                    hit(&p, x, y, false),
                    if i < ACTIONS { i as i32 } else { -1 }
                );
                assert_eq!(hit(&p, x, y, true), if i == VIEW { i as i32 } else { -1 });
                for b in p.chunks_exact(4).skip(i + 1) {
                    assert!(
                        a[0] + a[2] <= b[0]
                            || b[0] + b[2] <= a[0]
                            || a[1] + a[3] <= b[1]
                            || b[1] + b[3] <= a[1]
                    );
                }
            }
        }
        assert!(layout([320.0, 180.0, 999.0, 999.0, 999.0, 999.0]).is_some());
        assert!(layout([f32::NAN; 6]).is_none());
    }

    #[test]
    fn welcome_actions_and_briefing_are_disjoint() {
        for view in [
            [320.0, 180.0, 0.0, 0.0, 0.0, 0.0],
            [400.0, 180.0, 16.0, 5.0, 10.0, 3.0],
            [160.0, 280.0, 4.0, 10.0, 4.0, 8.0],
        ] {
            for changes in [false, true] {
                let p = welcome_layout(view, changes).unwrap();
                assert!(valid_packet(&p));
                assert!(p[64] < 0.0);
                let count = if changes { 3 } else { 2 };
                for i in 0..count {
                    let a = &p[i * 4..i * 4 + 4];
                    assert_eq!(
                        hit(&p, a[0] + a[2] / 2.0, a[1] + a[3] / 2.0, false),
                        i as i32
                    );
                    assert!(a[1] >= p[57] + p[59]);
                    for b in p.chunks_exact(4).take(count).skip(i + 1) {
                        assert!(
                            a[0] + a[2] <= b[0]
                                || b[0] + b[2] <= a[0]
                                || a[1] + a[3] <= b[1]
                                || b[1] + b[3] <= a[1]
                        );
                    }
                }
                assert_eq!(hit(&p, p[56] + p[58] / 2.0, p[57] + p[59] / 2.0, false), -1);
                assert!(p[count * 4..48].iter().all(|v| *v == 0.0));
            }
        }
    }

    #[test]
    fn terminal_has_one_left_hand_entry_and_disjoint_utilities() {
        for view in [
            [400., 180., 25., 4., 13., 3.],
            [180., 400., 8., 28., 7., 20.],
            [256., 192., 0., 0., 0., 0.],
            [100., 100., 20., 20., 20., 20.],
        ] {
            for briefing in [false, true] {
                let p = terminal_layout(view, briefing).unwrap();
                assert!(valid_packet(&p));
                assert!(p[64] < 0.);
                assert!(p[0] + p[2] * 0.5 < 0.5);
                assert!(p[7 * 4 + 1] + p[7 * 4 + 3] < p[BADGES * 4 + 1]);
                let visible = [0, 4, 5, YOUTUBE, 7, BADGES, VIEW, 12, 13, 14, 15];
                for i in 0..16 {
                    let a = &p[i * 4..i * 4 + 4];
                    if !visible.contains(&i) {
                        assert_eq!(a, [0.; 4]);
                        continue;
                    }
                    assert!(a[0] >= view[2] / view[0] && a[1] >= view[3] / view[1]);
                    assert!(a[0] + a[2] <= 1. - view[4] / view[0]);
                    assert!(a[1] + a[3] <= 1. - view[5] / view[1]);
                    let x = a[0] + a[2] / 2.;
                    let y = a[1] + a[3] / 2.;
                    assert_eq!(
                        hit(&p, x, y, false),
                        if i < ACTIONS { i as i32 } else { -1 }
                    );
                    assert_eq!(hit(&p, x, y, true), if i == VIEW { i as i32 } else { -1 });
                    for b in p.chunks_exact(4).skip(i + 1).filter(|b| b[2] != 0.) {
                        assert!(
                            a[0] + a[2] <= b[0]
                                || b[0] + b[2] <= a[0]
                                || a[1] + a[3] <= b[1]
                                || b[1] + b[3] <= a[1]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn youtube_badge_is_red_and_disappears_in_preview() {
        for (view, w, h) in [
            ([400., 180., 16., 5., 10., 3.], 256, 144),
            ([180., 400., 8., 28., 7., 20.], 144, 256),
        ] {
            let p = terminal_layout(view, false).unwrap();
            let r = &p[YOUTUBE * 4..YOUTUBE * 4 + 4];
            let x = ((r[0] + r[2] / 2.) * w as f32) as usize;
            let y = ((r[1] + r[3] / 2.) * h as f32) as usize;
            let offset = (y * w + x) * 4;
            let state = advance(0, 0.0, -1, -1, false, false);
            let mut pixels = vec![0; w * h * 4];
            assert!(raster(&p, w, h, state, &mut pixels));
            assert_eq!(&pixels[offset..offset + 4], &[134_u8 as i8, 28, 29, -1]);

            let preview = advance(state, 0.0, -1, -1, false, true);
            assert!(raster(&p, w, h, preview, &mut pixels));
            let mut no_badge = p;
            no_badge[YOUTUBE * 4..YOUTUBE * 4 + 4].fill(0.0);
            let mut expected = vec![0; w * h * 4];
            assert!(raster(&no_badge, w, h, preview, &mut expected));
            assert_eq!(pixels, expected);
        }
    }

    #[test]
    fn clock_is_bounded_and_press_transitions_are_immediate() {
        let initial = advance(0, 0.0, -1, -1, false, false);
        assert_ne!(initial & UPLOAD, 0);
        let quiet = advance(initial, 0.016, -1, -1, false, false);
        assert_eq!(quiet & UPLOAD, 0);
        let press = advance(quiet, 0.016, 0, -1, true, false);
        assert_ne!(press & UPLOAD, 0);
        assert_eq!((press >> 16) & 255, 180);
        let release = advance(press, 0.016, -1, -1, false, false);
        assert_ne!(release & UPLOAD, 0);
        let hide = advance(release, 0.016, -1, -1, false, true);
        assert_ne!(hide & UPLOAD, 0);
        let idle = advance(hide, 10.0, -1, -1, false, true);
        assert_eq!((idle >> 16) & 255, 0);
    }

    #[test]
    fn raster_action_spans_preserve_hit_order_and_boundaries() {
        for (width, height) in [(256, 144), (144, 256)] {
            let xs = sample_centres(width);
            let ys = sample_centres(height);
            let view = [width as f32, height as f32, 4.0, 6.0, 5.0, 3.0];
            let mut overlap = terminal_layout(view, true).unwrap();
            overlap[0..4].copy_from_slice(&[xs[7], ys[9], xs[34] - xs[7], ys[28] - ys[9]]);
            overlap[VIEW * 4..VIEW * 4 + 4].copy_from_slice(&[0.0, 0.0, 0.5, 0.5]);
            for packet in [
                layout(view).unwrap(),
                terminal_layout(view, false).unwrap(),
                terminal_layout(view, true).unwrap(),
                front_page_layout(view, false).unwrap(),
                overlap,
            ] {
                assert!(valid_packet(&packet));
                for hidden in [false, true] {
                    let spans = action_spans(&packet, &xs[..width], &ys[..height], hidden);
                    let mut ids = [-1; 256];
                    for (y, &v) in ys[..height].iter().enumerate() {
                        action_row(&spans, y, &mut ids[..width]);
                        for (x, &u) in xs[..width].iter().enumerate() {
                            assert_eq!(i32::from(ids[x]), hit(&packet, u, v, hidden));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn raster_is_deterministic_and_changes_with_time() {
        let p = layout([320.0, 180.0, 0.0, 0.0, 0.0, 0.0]).unwrap();
        let mut a = vec![0; 256 * 144 * 4];
        let mut b = a.clone();
        let state = advance(0, 0.0, -1, -1, false, false);
        assert!(raster(&p, 256, 144, state, &mut a));
        assert!(raster(&p, 256, 144, state, &mut b));
        assert_eq!(a, b);
        assert!(a.chunks_exact(4).all(|px| px[3] == -1));
        assert!(raster(
            &p,
            256,
            144,
            advance(state, 0.2, 0, -1, true, false),
            &mut b
        ));
        assert_ne!(a, b);
        assert!(!raster(&p, 256, 144, state, &mut b[..8]));
    }
}

#[cfg(test)]
mod fps_only_tests {
    use super::*;

    #[test]
    fn only_entry_is_hittable_and_rasterizable() {
        for view in [
            [400.0, 180.0, 16.0, 5.0, 10.0, 3.0],
            [180.0, 400.0, 8.0, 28.0, 0.0, 20.0],
            [80.0, 80.0, 100.0, 100.0, 100.0, 100.0],
        ] {
            for briefing in [false, true] {
                let p = fps_only_layout(view, briefing).expect("layout");
                let front = front_page_layout(view, briefing).expect("front page");
                let tools = terminal_layout(view, briefing).expect("tools");
                assert!(valid_packet(&front));
                assert_eq!(front[..4], tools[..4]);
                assert_eq!(front[4..48], [0.0; 44]);
                assert_eq!(front[48..], tools[48..]);
                for r in tools[4..48].chunks_exact(4).filter(|r| r[2] > 0.0) {
                    assert_eq!(hit(&front, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, false), -1);
                }
                assert!(valid_packet(&p));
                assert_eq!(p[4..48], [0.0; 44]);
                assert_eq!(hit(&p, p[0] + p[2] / 2.0, p[1] + p[3] / 2.0, false), 0);
                for x in 0..100 {
                    for y in 0..100 {
                        let id = hit(&p, x as f32 / 100.0, y as f32 / 100.0, false);
                        assert!(id == -1 || id == 0);
                    }
                }
                assert!(raster(&p, 256, 144, 0, &mut vec![0; 256 * 144 * 4]));
            }
        }
    }
}

/// Roster uses slots 0..7 for portraits, 7 for the reading panel.
/// Save rows use the same safe-area coordinate system and a separate mode.
pub fn roster(view: [f32; 6], mode: u8) -> Option<[f32; PACKET]> {
    let [w, h, l, t, r, b] = view;
    let (sw, sh) = (w - l - r, h - t - b);
    if !view.iter().all(|v| v.is_finite() && *v >= 0.) || sw < 100. || sh < 100. {
        return None;
    }
    let mut out = [0.; PACKET];
    let mut put = |i: usize, x: f32, y: f32, width: f32, height: f32| {
        out[i * 4..i * 4 + 4].copy_from_slice(&[(l + x) / w, (t + y) / h, width / w, height / h]);
    };
    match mode {
        8 => {
            let panel = (sw * 0.35).max(104.).min(sw);
            let side = ((panel - 14.) / 4.)
                .min((sh * 0.16).clamp(16., 38.))
                .floor();
            let top = ((sh - 2. * side - 78.) * 0.46).clamp(18., 50.);
            for i in 0..7 {
                let n = if i < 4 { 4. } else { 3. };
                put(
                    i,
                    (panel - n * (side + 2.) + 2.) * 0.5 + (i % 4) as f32 * (side + 2.),
                    top + (i / 4) as f32 * (side + 2.),
                    side,
                    side,
                );
            }
            put(7, 0., 0., panel, sh);
        }
        9 => {
            let side = ((sw - 12.) / 7.).min(32.).floor();
            for i in 0..7 {
                put(
                    i,
                    (sw - 7. * side - 12.) * 0.5 + i as f32 * (side + 2.),
                    sh - side,
                    side,
                    side,
                );
            }
        }
        11..=17 => {
            let count = (mode - 10) as usize;
            let width = (sw - 12.).min(168.);
            let stride = ((sh - 42.) / count as f32).min(32.);
            let y = 22. + (sh - 42. - stride * count as f32) * 0.5;
            for i in 0..count {
                put(
                    i,
                    (sw - width) * 0.5,
                    y + i as f32 * stride,
                    width,
                    stride - 2.,
                );
            }
        }
        _ => return None,
    }
    Some(out)
}

#[cfg(test)]
mod roster_tests {
    use super::*;
    #[test]
    fn safe_portraits_and_saves() {
        for (w, h) in [(320., 180.), (400., 180.), (240., 180.), (180., 320.)] {
            for mode in [if w > h { 8 } else { 9 }, 11, 14, 17] {
                let p = roster([w, h, 5., 2., 4., 3.], mode).unwrap();
                let slots = &p[..4 * if mode < 10 { 7 } else { (mode - 10) as usize }];
                for (i, a) in slots.chunks_exact(4).enumerate() {
                    assert!(
                        a[0] * w >= 4.99
                            && a[1] * h >= 1.99
                            && (a[0] + a[2]) * w <= w - 3.99
                            && (a[1] + a[3]) * h <= h - 2.99
                    );
                    if mode < 10 {
                        assert!((a[2] * w - a[3] * h).abs() < 0.01);
                    }
                    for b in slots[..4 * i].chunks_exact(4) {
                        assert!(a[0] >= b[0] + b[2] || a[1] >= b[1] + b[3]);
                    }
                }
            }
        }
        assert!(roster([f32::NAN; 6], 8).is_none());
    }
}
