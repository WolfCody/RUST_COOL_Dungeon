// SPDX-License-Identifier: GPL-3.0-or-later
//! The same joint 9 and palette as the depth-tested sword. World ribbons
//! remain at contact even if the knight or the bodycam moves away.
use crate::moon_avatar::{write_combat_palette, CombatPose, PALETTE_FLOATS, WEAPON_PALETTE_FLOATS};
use dungeon_core::red_moon_floor::{leads_with_katana, DUEL_TIP};
type V = [f32; 3];
const SAMPLES: usize = 7;
pub const WORDS: usize = 16;
#[derive(Default, Clone, Copy, Debug)]
pub struct ScreenSlashEffect {
    pub active: bool,
    pub center: [f32; 2],
    pub angle: f32,
    pub max_shift: f32,
    pub intensity: f32,
    pub decay_speed: f32,
    pub is_berserk_crit: bool,
    arc: [[V; 2]; SAMPLES],
    age: f32,
    flashes: u8,
    origin: V,
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Judgment {
    cuts: [ScreenSlashEffect; 3],
    stop: f32,
}
fn mix(a: V, b: V, t: f32) -> V {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn distance(a: V, b: V) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

// LibGDX combined.val is column-major P*V. Clip in homogeneous space before
// dividing; a tip behind the eye must never reflect across the display.
fn project(vp: &[f32; 16], a: V, b: V) -> Option<[[f32; 2]; 2]> {
    let clip = |p: V| -> [f32; 4] {
        std::array::from_fn(|i| vp[i] * p[0] + vp[i + 4] * p[1] + vp[i + 8] * p[2] + vp[i + 12])
    };
    let (mut p, mut q) = (clip(a), clip(b));
    if !p.iter().chain(q.iter()).all(|x| x.is_finite()) {
        return None;
    }
    for (axis, sign) in [(2, 1.), (2, -1.), (0, 1.), (0, -1.), (1, 1.), (1, -1.)] {
        let x = p[3] + sign * p[axis];
        let y = q[3] + sign * q[axis];
        if x < 0. && y < 0. {
            return None;
        }
        if (x < 0.) != (y < 0.) {
            let t = x / (x - y);
            let point = std::array::from_fn(|i| p[i] + t * (q[i] - p[i]));
            if x < 0. {
                p = point;
            } else {
                q = point;
            }
        }
    }
    if p[3] <= 1e-5 || q[3] <= 1e-5 {
        return None;
    }
    let uv = [p, q].map(|c| [0, 1].map(|i| (0.5 + 0.5 * c[i] / c[3]).clamp(0., 1.)));
    let [[x, y], [u, v]] = uv;
    ((x - u).hypot(y - v) > 0.003).then_some(uv)
}
impl Judgment {
    pub fn active(&self) -> bool {
        self.cuts.iter().any(|s| s.active)
    }
    pub fn recoil(&self) -> f32 {
        0.012 * (self.stop * 20.).clamp(0., 1.)
    }
    pub fn advance(&mut self, dt: f32) -> bool {
        let paused = self.stop > 0.00001;
        self.stop = (self.stop - dt).max(0.);
        for s in &mut self.cuts {
            if !s.active {
                continue;
            }
            s.age += dt;
            s.intensity = (1. - s.age.max(0.) * s.decay_speed).max(0.);
            s.active = s.intensity > 0.;
        }
        paused
    }
    pub fn strike(&mut self, pose: CombatPose, count: usize) {
        let origin = pose.position;
        let contact = pose.progress;
        let mut weapons = [0.; WEAPON_PALETTE_FLOATS];
        let mut palette = [0.; PALETTE_FLOATS];
        // First sweep, then the returning edge, then the line traced by
        // the forte across the tip's path. No authored screen diagonals.
        for (i, s) in self.cuts.iter_mut().take(count).enumerate() {
            let (start, end) = match i {
                0 => (contact * 0.38, contact + 0.12),
                // Include the incoming edge. At point blank the follow-through
                // alone can be entirely beneath the bodycam's frustum.
                1 => (contact * 0.65, (contact + 0.34).min(1.)),
                _ => (contact * 0.76, contact + 0.065),
            };
            let mut arc = [[[0.; 3]; 2]; SAMPLES];
            for (j, pair) in arc.iter_mut().enumerate() {
                let t = start + (end - start) * j as f32 / (SAMPLES - 1) as f32;
                if !write_combat_palette(
                    CombatPose {
                        progress: t,
                        stage_progress: t,
                        ..pose
                    },
                    &mut palette,
                    &mut weapons,
                ) {
                    return;
                }
                let m = if leads_with_katana(pose.phase, pose.action) {
                    &weapons[..16]
                } else {
                    &palette[9 * 16..]
                };
                *pair = [0.28, DUEL_TIP]
                    .map(|d| std::array::from_fn(|axis| m[12 + axis] + m[4 + axis] * d));
            }
            let crit = i == 0 && count == 3;
            *s = ScreenSlashEffect {
                active: true,
                origin,
                arc,
                age: -(i as f32) * 0.1,
                intensity: 1.,
                max_shift: if crit { 0.038 } else { 0.023 },
                decay_speed: 3.45,
                is_berserk_crit: crit,
                flashes: if crit { 2 } else { 0 },
                ..Default::default()
            };
        }
        self.stop = 0.05;
    }
    /// Three vec4(center, aspect-correct normal times shift), then three
    /// strengths and the critical flash. Append to the existing additive VBO.
    pub fn present(
        &mut self,
        eye: V,
        vp: &[f32; 16],
        aspect: f32,
        packet: &mut [f32; WORDS],
        out: &mut [f32],
    ) -> usize {
        packet.fill(0.);
        if !aspect.is_finite() || aspect <= 0. {
            return 0;
        }
        let mut n = 0;
        for (i, s) in self.cuts.iter_mut().enumerate() {
            if !s.active || s.age < -0.00001 {
                continue;
            }
            let mut line = None;
            let mut best = 0.;
            let mut nearest = distance(s.origin, eye);
            for pair in &s.arc {
                let [base, tip] = *pair;
                let mut dot = 0.;
                let mut norm = 0.;
                for axis in 0..3 {
                    let d = tip[axis] - base[axis];
                    dot += (eye[axis] - base[axis]) * d;
                    norm += d * d;
                }
                nearest = nearest.min(distance(
                    mix(base, tip, (dot / norm.max(1e-6)).clamp(0., 1.)),
                    eye,
                ));
            }
            for (j, pair) in s.arc.windows(2).enumerate() {
                let [a, b] = pair[0];
                let [c, d] = pair[1];
                let alpha = s.intensity * (0.13 + 0.32 * j as f32 / 6.);
                if let Some(dest) = out.get_mut(n..n + 42) {
                    for (v, (p, k)) in dest.chunks_exact_mut(7).zip([
                        (a, 0.),
                        (b, alpha),
                        (d, alpha),
                        (a, 0.),
                        (d, alpha),
                        (c, 0.),
                    ]) {
                        v.copy_from_slice(&[p[0], p[1], p[2], 1., 0.024, 0.085, k]);
                    }
                    n += 42;
                }
            }
            // Keep the first cut on the tip track. For echoes prefer visible
            // blade chords crossing the previous projected tracks in-frame.
            // The score never modifies the chosen 3D endpoints or their angle.
            for radial in [false, true] {
                for (j, p) in s.arc.iter().enumerate() {
                    for q in &s.arc[j..] {
                        let a = if radial { p[0] } else { mix(p[0], p[1], 0.82) };
                        let b = if radial { q[1] } else { mix(q[0], q[1], 0.82) };
                        let Some([[x, y], [u, v]]) = project(vp, a, b) else {
                            continue;
                        };
                        let dx = (u - x) * aspect;
                        let dy = v - y;
                        let length = dx.hypot(dy);
                        let mut score = if i == 0 { length } else { length.sqrt() };
                        for k in 0..i {
                            if packet[12 + k] <= 0. {
                                continue;
                            }
                            let prev = &packet[4 * k..4 * k + 4];
                            let dot = dx * prev[2] + dy * prev[3];
                            let separation =
                                dot.abs() / (length * prev[2].hypot(prev[3])).max(1e-8);
                            let origin = (x - prev[0]) * aspect * prev[2] + (y - prev[1]) * prev[3];
                            let inside = dot.abs() > 1e-8 && {
                                let t = -origin / dot;
                                (0.0..=1.).contains(&(x + t * (u - x)))
                                    && (0.0..=1.).contains(&(y + t * dy))
                            };
                            score *=
                                (0.14 + separation * separation) * if inside { 1. } else { 0.23 };
                        }
                        if score > best {
                            line = Some(([0.5 * (x + u), 0.5 * (y + v)], dy.atan2(dx)));
                            best = score;
                        }
                    }
                }
                if i == 0 && best > 0.045 {
                    break;
                }
            }
            let Some((center, angle)) = line else {
                s.flashes = 0;
                continue;
            };
            s.center = center;
            s.angle = angle;
            // A long Fang still leaves a visible scar at the end of its lane.
            let gain = 1. / (1. + 0.09 * distance(s.origin, eye) + 0.18 * nearest);
            let power = gain * s.intensity;
            let (sin, cos) = angle.sin_cos();
            packet[4 * i..4 * i + 4].copy_from_slice(&[
                center[0],
                center[1],
                -sin * s.max_shift,
                cos * s.max_shift,
            ]);
            packet[12 + i] = power;
            if s.is_berserk_crit && s.flashes > 0 {
                packet[15] = power.sqrt();
                s.flashes -= 1;
            }
        }
        n
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn impact(position: V, action: i32, progress: f32, time: f32) -> CombatPose {
        CombatPose {
            position,
            yaw: 0.,
            action,
            progress,
            time,
            phase: 3,
            stage_progress: progress,
        }
    }

    const P: [f32; 16] = [
        1., 0., 0., 0., 0., 1., 0., 0., 0., 0., -1.01, -1., 0., 0., -0.1, 0.,
    ];
    #[test]
    fn clips_at_near_and_rejects_mirrored_or_degenerate_lines() {
        let front = [0.3, 0., -1.];
        let back = [-0.2, 0., 0.3];
        let p = project(&P, front, back).unwrap();
        assert!(p.iter().flatten().all(|x| (0.0..=1.).contains(x)));
        assert_eq!(p[0], project(&P, back, front).unwrap()[1]);
        assert!(project(&P, back, back).is_none());
        assert!(project(&P, front, front).is_none());
        assert!(project(&P, [0., 0., -0.01], [0.01, 0., -0.02]).is_none());
        assert!(project(&P, [f32::NAN; 3], front).is_none());
    }
    #[test]
    fn close_rush_and_distant_fang_cross_in_a_wide_bodycam() {
        // Camera at +X looking back at Dzek, with +Z up.
        for (action, count, key, d) in [(30, 2, 0.74, 1.3), (30, 2, 0.74, 2.1), (51, 3, 0.48, 8.)] {
            let mut fx = Judgment::default();
            fx.strike(impact([0.; 3], action, key, 10.), count);
            fx.advance(0.2);
            let mut packet = [0.; WORDS];
            let vp = [
                0.,
                0.,
                -1.01,
                -1.,
                0.54,
                0.,
                0.,
                0.,
                0.,
                1.2,
                0.,
                0.,
                0.,
                -1.8,
                d * 1.01 - 0.1,
                d,
            ];
            fx.present([d, 0., 1.5], &vp, 2.22, &mut packet, &mut []);
            assert!(packet[12..12 + count].iter().all(|&p| p > 0.));
            let [first, second, ..] = fx.cuts;
            assert!((first.angle - second.angle).sin().abs() > 0.45);
        }
    }

    #[test]
    fn a_distant_fang_still_projects_and_the_camera_changes_the_cut() {
        let mut fx = Judgment::default();
        fx.strike(impact([0., 0., -8.], 51, 0.48, 2.), 3);
        let mut packet = [0.; WORDS];
        fx.present([0.; 3], &P, 1.8, &mut packet, &mut []);
        let far = packet;
        assert!(far[12] > 0. && far[15] > 0.);
        let mut roll = P;
        roll[0] = 0.;
        roll[1] = 1.;
        roll[4] = -1.;
        roll[5] = 0.;
        fx.present([0.; 3], &roll, 1.8, &mut packet, &mut []);
        assert_ne!(packet[..4], far[..4]);
        fx.strike(impact([0., 0., -2.], 51, 0.48, 2.), 3);
        fx.present([0.; 3], &P, 1.8, &mut packet, &mut []);
        assert!(packet[12] > far[12]);
    }

    #[test]
    fn fixed_pause_three_echoes_two_presented_flashes_then_expire() {
        let mut fx = Judgment::default();
        fx.strike(impact([0., 0., -3.], 51, 0.48, 2.), 3);
        let mut packet = [0.; WORDS];
        let mut stop = 0;
        for frame in 0..61 {
            let n = fx.present([0.; 3], &P, 1.8, &mut packet, &mut [0.; 900]);
            if frame <= 24 {
                assert_eq!(n, 252 * (1 + frame / 12));
                assert_eq!(packet[15] > 0., frame < 2);
                assert!(packet.iter().all(|f| f.is_finite()));
            }
            stop += usize::from(fx.advance(1. / 120.));
        }
        assert_eq!(stop, 6);
        assert!(!fx.active());
        assert_eq!(packet, [0.; WORDS]);
    }
}
