// SPDX-License-Identifier: GPL-3.0-or-later
//! A class contract is independent of the saved active slot, ammo and unlocks.
//! No extra per-frame JNI calls or save fields are necessary.
use super::*;
use dungeon_fps::runtime::FieldTraining;

#[derive(Clone, Copy, Debug)]
pub(super) struct Operator {
    pub(super) species: dungeon_render::operator::Species,
    pub(super) specialty: ViewmodelKind,
}

impl Operator {
    fn from_id(id: i32) -> Option<Self> {
        use ViewmodelKind::*;
        let species = dungeon_render::operator::Species::from_id(id)?;
        let specialty = match species {
            dungeon_render::operator::Species::Bear => Saiga12,
            dungeon_render::operator::Species::Fox => DesertEagle,
            dungeon_render::operator::Species::Lynx => Makarov,
            dungeon_render::operator::Species::Owl => Mk14,
            dungeon_render::operator::Species::Panther => Katana,
            dungeon_render::operator::Species::Arctic => JackTheRipper,
            dungeon_render::operator::Species::Wolf => Ak102,
        };
        Some(Self { species, specialty })
    }

    pub(super) fn gun(self) -> ViewmodelKind {
        if self.specialty.blade() {
            ViewmodelKind::Makarov
        } else {
            self.specialty
        }
    }

    pub(super) fn blade(self) -> ViewmodelKind {
        if self.specialty.blade() {
            self.specialty
        } else {
            ViewmodelKind::Berserk
        }
    }

    pub(super) fn resolve(self, requested: ViewmodelKind, sealed: bool) -> ViewmodelKind {
        if sealed || requested.blade() {
            self.blade()
        } else {
            self.gun()
        }
    }

    pub(super) fn kick(self, equipped: ViewmodelKind, speed: f32) -> f32 {
        use ViewmodelKind::*;
        if equipped != self.specialty {
            return 1.;
        }
        match equipped {
            Saiga12 => 0.82,
            DesertEagle => 0.78,
            Makarov if speed > 0.5 => 0.70,
            Mk14 if speed < 0.25 => 0.72,
            JackTheRipper => 0.85,
            _ => 1.,
        }
    }
}

impl AndroidFpsSession {
    pub(super) fn refresh_training(&mut self) {
        use ViewmodelKind::*;
        let profile = if self.active_weapon == Berserk
            && !self
                .runtime
                .red_moon_boss()
                .is_some_and(|boss| boss.borrowed())
        {
            self.operator.map_or(0, |op| op.species as u8)
        } else {
            0
        };
        if profile != self.runtime.personal_blade {
            self.runtime.personal_blade = profile;
            self.gpu_weapon_key = None;
        }
        self.runtime.set_training(match self.operator {
            Some(op) if op.specialty == self.active_weapon => match op.specialty {
                Saiga12 => FieldTraining::Breach,
                DesertEagle => FieldTraining::LastRound,
                Makarov => FieldTraining::QuietStep,
                Mk14 => FieldTraining::Marksman,
                Katana => FieldTraining::Riposte,
                JackTheRipper => FieldTraining::LastStand,
                Ak102 => FieldTraining::ControlledFire,
                Berserk => FieldTraining::None,
            },
            _ => FieldTraining::None,
        });
    }

    fn bind_operator(&mut self, id: i32, fresh: bool) -> bool {
        let Some(op) = Operator::from_id(id) else {
            return false;
        };
        self.operator = Some(op);
        self.gpu_weapon_key = None;
        if op.blade() != ViewmodelKind::Katana {
            self.runtime.offer_spare();
        }
        let requested = if fresh && self.depth == 1 && self.branch == 0 && !self.moon_court {
            op.specialty
        } else {
            self.active_weapon
        };
        self.select_weapon(requested);
        self.refresh_training();
        self.extra_audio_flags = 0;
        true
    }
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeOperator(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    id: jint,
    fresh: jboolean,
) -> jboolean {
    get_session_mut(&mut sessions(), handle).is_ok_and(|s| s.bind_operator(id, fresh != 0))
        as jboolean
}

/// Preview a fresh operator's tree without creating a session or touching a save.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFieldTreePreview(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jint,
) -> jintArray {
    let Some(tree) = dungeon_fps::field_tree::FieldTree::load(id, 1, 0, -1) else {
        return std::ptr::null_mut();
    };
    tree_panel(&env, tree)
}

fn tree_panel(env: &JNIEnv<'_>, tree: dungeon_fps::field_tree::FieldTree) -> jintArray {
    let panel = tree.panel();
    let Ok(out) = env.new_int_array(panel.len() as jint) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&out, 0, &panel).is_err() {
        return std::ptr::null_mut();
    }
    out.into_raw()
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_com_shatteredpixel_shatteredpixeldungeon_utils_RustFpsBridge_nativeFieldTree(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    handle: jlong,
    level: jint,
    saved: jint,
    buy: jint,
) -> jintArray {
    let mut bank = sessions();
    let Ok(session) = get_session_mut(&mut bank, handle) else {
        return std::ptr::null_mut();
    };
    let Some(op) = session.operator else {
        return std::ptr::null_mut();
    };
    let Some(tree) = dungeon_fps::field_tree::FieldTree::load(op.species as i32, level, saved, buy)
    else {
        return std::ptr::null_mut();
    };
    let out = tree_panel(&env, tree);
    if !out.is_null() {
        session.runtime.field_tree = tree;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_keeps_one_pair_and_the_spare_is_a_real_persistent_choice() {
        for id in 1..=7 {
            let op = Operator::from_id(id).unwrap();
            let mut field = super::super::tests::test_session();
            assert!(field.bind_operator(id, true));
            for kind in ViewmodelKind::ALL {
                let mut legacy = field.campaign_loadout();
                legacy[1] = kind as i32;
                assert!(field.restore_campaign_loadout(legacy));
                let pair = [op.gun(), op.blade()];
                assert_eq!(field.active_weapon, pair[kind.blade() as usize]);
                field.switch_weapon();
                assert_eq!(field.active_weapon, pair[(!kind.blade()) as usize]);
            }
            for reply in [1, 2] {
                let mut s = red_moon_session().unwrap();
                assert!(s.bind_operator(id, true));
                s.switch_weapon();
                assert_eq!(s.active_weapon, op.blade());
                assert_eq!(s.field_blade(), Some(op.species));
                let boss = s.runtime.red_moon_boss().unwrap();
                if id == 5 {
                    assert_eq!(boss.dialogue(), 1);
                    continue;
                }
                assert_eq!(boss.dialogue(), 34);
                assert_eq!(s.runtime.personal_blade, id as u8);
                let start = boss.save();
                assert!(s.runtime.restore_red_moon(&start));
                assert!(!s.runtime.choose_red_moon(3));
                assert!(s.runtime.choose_red_moon(reply));
                s.refresh_training();
                assert_eq!(
                    s.runtime.personal_blade,
                    if reply == 1 { 0 } else { id as u8 }
                );
                let checkpoint = s.runtime.red_moon_boss().unwrap().save();
                assert!(s.runtime.restore_red_moon(&checkpoint));
                assert!(s.bind_operator(id, false));
                let boss = s.runtime.red_moon_boss().unwrap();
                assert_eq!(boss.dialogue(), 1);
                assert_eq!(boss.borrowed(), reply == 1);
                assert!(s.runtime.choose_red_moon(3));
                assert_eq!(s.runtime.red_moon_boss().unwrap().dialogue(), 30);
            }
        }
    }

    #[test]
    fn issue_specialty_only_once_and_keep_an_existing_save() {
        use ViewmodelKind::*;
        for (idx, kind) in [
            Saiga12,
            DesertEagle,
            Makarov,
            Mk14,
            Katana,
            JackTheRipper,
            Ak102,
        ]
        .into_iter()
        .enumerate()
        {
            let mut s = super::super::tests::test_session();
            s.depth = 1;
            let id = idx as i32 + 1;
            assert!(s.bind_operator(id, true));
            assert_eq!(s.active_weapon, kind);
            let training = s.runtime.training();
            assert_ne!(training, FieldTraining::None);
            let profile = s.campaign_loadout();
            s.switch_weapon();
            assert_eq!(s.runtime.training(), FieldTraining::None);
            assert!(s.restore_campaign_loadout(profile));
            assert_eq!(s.runtime.training(), training);
            s.select_weapon(Berserk);
            let saved = s.campaign_loadout();
            assert!(s.bind_operator(id, false));
            assert_eq!(s.campaign_loadout(), saved);
            assert!(!s.bind_operator(0, true));
            s.depth = 25;
            assert!(s.bind_operator(id, true));
            assert_eq!(s.campaign_loadout(), saved);
        }
        let owl = Operator::from_id(4).unwrap();
        assert!(owl.kick(Mk14, 0.) < owl.kick(Mk14, 1.));
        assert_eq!(owl.kick(Ak102, 0.), 1.);
        let lynx = Operator::from_id(3).unwrap();
        assert!(lynx.kick(Makarov, 2.) < lynx.kick(Makarov, 0.));
    }
}
