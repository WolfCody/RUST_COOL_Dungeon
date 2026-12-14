// SPDX-License-Identifier: GPL-3.0-or-later
//! The title screen owns one modal lab. No Dungeon, FPS session or save handle.
use dungeon_core::{grocery_lab::TouchShop, lift_lab::TouchLift};
use dungeon_fps::{clock::FixedStepClock, counter_lab::TouchCounter};
use jni::{
    objects::{JClass, JIntArray},
    sys::{jboolean, jfloat, jint},
    JNIEnv,
};
use std::sync::Mutex;

const SIZE: usize = 11;
enum Mode {
    Lift(TouchLift),
    Shop(Box<TouchShop>),
    Counter(TouchCounter),
}

struct Panel {
    mode: Mode,
    clock: FixedStepClock,
}

impl Panel {
    fn new(tab: i32) -> Option<Self> {
        let mode = match tab {
            0 => Mode::Lift(TouchLift::reset()),
            1 => Mode::Shop(Box::new(TouchShop::reset())),
            2 => Mode::Counter(TouchCounter::default()),
            _ => return None,
        };
        Some(Self {
            mode,
            clock: FixedStepClock::new(120, 0.1, 12).ok()?,
        })
    }

    fn frame(&mut self, seconds: f32, button: i32) -> Option<[i32; SIZE]> {
        if !(0..=3).contains(&button) || !seconds.is_finite() || seconds < 0.0 {
            return None;
        }
        // Never replay background time after a lifecycle interruption.
        let elapsed = if seconds > 0.25 {
            self.clock.reset();
            0.0
        } else {
            f64::from(seconds)
        };
        let steps = self.clock.advance(elapsed).ok()?.fixed_steps;
        let mut out = [0; SIZE];
        match &mut self.mode {
            Mode::Lift(lift) => {
                for _ in 0..steps {
                    lift.tick();
                }
                lift.press(button);
                out[..6].copy_from_slice(&lift.frame());
            }
            Mode::Shop(shop) => {
                for _ in 0..steps {
                    shop.tick();
                }
                shop.press(button);
                out = shop.frame();
            }
            Mode::Counter(counter) => {
                for _ in 0..steps {
                    counter.tick();
                }
                counter.press(button);
                out[..6].copy_from_slice(&counter.frame());
            }
        }
        Some(out)
    }
}

// Open/reset 10..12, tick 0, input edges 1..3, close -1.
static PANEL: Mutex<Option<Panel>> = Mutex::new(None);
fn dispatch(slot: &mut Option<Panel>, cmd: i32, seconds: f32) -> Option<[i32; SIZE]> {
    if cmd == -1 {
        *slot = None;
        return Some([0; SIZE]);
    }
    if (10..=12).contains(&cmd) {
        *slot = Some(Panel::new(cmd - 10)?);
        return slot.as_mut()?.frame(0., 0);
    }
    slot.as_mut()?.frame(seconds, cmd)
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_windows_WndWolfLab_nativeFrame(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    cmd: jint,
    seconds: jfloat,
    out: JIntArray<'_>,
) -> jboolean {
    if env.get_array_length(&out).ok() != Some(SIZE as i32) {
        return 0;
    }
    let result = PANEL
        .lock()
        .ok()
        .and_then(|mut slot| dispatch(&mut slot, cmd, seconds));
    match result {
        Some(values) => env.set_int_array_region(&out, 0, &values).is_ok() as jboolean,
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elevator_round_trip_at_phone_refresh_rates() {
        for hz in [30, 60, 90, 120] {
            let mut p = Panel::new(0).unwrap();
            let mut advance = |button, frames| {
                let mut s = p.frame(0., button).unwrap();
                for _ in 0..frames {
                    s = p.frame(1. / hz as f32, 0).unwrap();
                }
                s
            };
            assert_eq!(advance(1, hz)[0], 6);
            assert_eq!(&advance(3, 4 * hz)[..4], &[6, 3600, 3600, 1000]);
            assert_eq!(&advance(1, hz)[..4], &[0, 3600, 3600, -1000]);
            assert_eq!(advance(2, 4 * hz)[0], 4);
            assert_eq!(advance(1, hz)[3], -1000);
            assert_eq!(advance(3, 4 * hz)[0], 0);
            assert_eq!(advance(1, hz)[0], 6);
            assert_eq!(&advance(2, 4 * hz)[..4], &[6, 0, 0, 1000]);
        }
    }
    #[test]
    fn shop_reset_and_exit_are_isolated() {
        let mut slot = None;
        let mut tap = |cmd| dispatch(&mut slot, cmd, 0.);
        assert!(tap(0).is_none());
        let initial = tap(11).unwrap();
        assert_eq!(tap(1).unwrap()[1], 7);
        assert_eq!(tap(2).unwrap()[0], 1);
        assert_eq!(tap(2).unwrap()[0], 2);
        assert_eq!(tap(3).unwrap()[0], 0);
        assert_eq!(tap(11).unwrap(), initial);
        assert!(tap(9).is_none());
        tap(-1);
        assert!(tap(2).is_none());
    }
    #[test]
    fn real_time_parry_and_pause_gap() {
        let mut p = Panel::new(2).unwrap();
        assert!(p.frame(f32::NAN, 1).is_none());
        p.frame(0., 1);
        for _ in 0..69 {
            p.frame(1. / 60., 0);
        }
        assert_eq!(p.frame(10., 0).unwrap()[1], 138);
        assert_eq!(p.frame(0., 2).unwrap()[0], 3);
        assert_eq!(p.frame(0.05, 3).unwrap()[0], 6);
        p.frame(0., 1);
        assert_eq!(p.frame(0., 2).unwrap()[0], 4);
    }
}
