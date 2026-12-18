// SPDX-License-Identifier: GPL-3.0-or-later
//! A render-only dolly from the final player pose to the centre of Yog's eye.
//! Only this clock advances while the campaign is held at the kill frame.
use super::*;

const SECONDS: f32 = 3.2;

#[derive(Debug, Clone, Copy)]
pub(super) struct Gate {
    origin: [f32; 5],
    eye: [f32; 3],
    elapsed: f32,
}

fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Gate {
    fn sample(&mut self, dt: f32) -> [f32; 9] {
        self.elapsed = (self.elapsed + dt.clamp(0., 0.1)).min(SECONDS);
        let t = self.elapsed;
        let [x, y, z, yaw, pitch] = self.origin;
        let [dx, dy, dz] = [self.eye[0] - x, self.eye[1] - y, self.eye[2] - z];
        let turn = ease(t / 0.58);
        let arc = dx.atan2(dy) - yaw;
        let open = ease((t - 0.58) / 1.05);
        let pull = ((t - 1.18) / 1.88).clamp(0., 1.).powi(3);
        let fade = ease((t - 2.81) / 0.31);
        [
            x + dx * pull,
            y + dy * pull,
            z + dz * pull,
            yaw + arc.sin().atan2(arc.cos()) * turn,
            pitch + (dz.atan2(dx.hypot(dy)) - pitch) * turn,
            open,
            pull,
            fade,
            t,
        ]
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeYogGate(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    cell: jint,
    dt: jfloat,
    output: JFloatArray<'_>,
) -> jint {
    if !dt.is_finite() || env.get_array_length(&output).ok() != Some(9) {
        return 0;
    }
    let mut guard = sessions();
    let Ok(session) = get_session_mut(&mut guard, handle) else {
        return 0;
    };
    if session.depth != 25
        || session.branch != 0
        || cell < 0
        || cell as usize >= session.width * session.height
    {
        return 0;
    }
    if session.yog_gate.is_none() {
        let Ok(view) = session.render_camera_state() else {
            return 0;
        };
        let p = view.pose.position;
        session.yog_gate = Some(Gate {
            origin: [
                p.x,
                p.y,
                p.z,
                view.pose.yaw_radians,
                view.pose.pitch_radians,
            ],
            eye: [
                (cell as usize % session.width) as f32 + 0.5,
                (cell as usize / session.width) as f32 + 0.5,
                1.45,
            ],
            elapsed: 0.,
        });
    }
    let Some(gate) = &mut session.yog_gate else {
        return 0;
    };
    let frame = gate.sample(dt);
    if env.set_float_array_region(&output, 0, &frame).is_err() {
        return 0;
    }
    if gate.elapsed >= SECONDS {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_then_open_then_pull_into_black_at_any_refresh_rate() {
        for fps in [30, 60, 120] {
            let mut g = Gate {
                origin: [3., 2., 1.6, 6.2, 0.],
                eye: [3., 9., 1.45],
                elapsed: 0.,
            };
            for _ in 0..fps {
                let frame = g.sample(1. / fps as f32);
                assert_eq!(frame[1], 2.);
                assert!(frame[3] >= 6.2);
            }
            assert!(g.sample(0.)[5] > 0.);
            for _ in 0..(fps * 2) {
                g.sample(1. / fps as f32);
            }
            let frame = g.sample(0.);
            assert!(frame[1] > 7. && frame[7] > 0.);
            for _ in 0..fps {
                g.sample(1. / fps as f32);
            }
            assert_eq!(g.sample(0.)[7], 1.);
            assert_eq!(g.elapsed, SECONDS);
        }
    }
}
