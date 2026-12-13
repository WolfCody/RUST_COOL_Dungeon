//! Save compatibility for the prison's two-phase Tengu fight.
//!
//! Older FPS builds ran the boss's death hook without updating the prison
//! state. A saved defeated boss outside the actor list is the evidence that
//! victory side effects already happened; restoring the exit must not rerun them.

/// Stable phase IDs from the Java prison adapter. Unknown phases fail closed.
pub fn recover_legacy_tengu_defeat(phase: i32, sealed: bool, detached_hp: Option<i32>) -> bool {
    const FIGHT_START: i32 = 1;
    const FIGHT_ARENA: i32 = 3;
    sealed && matches!(phase, FIGHT_START | FIGHT_ARENA) && detached_hp == Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_both_old_fps_softlocks_without_reopening_other_phases() {
        for phase in [-1, 0, 1, 2, 3, 4, 5] {
            assert_eq!(
                recover_legacy_tengu_defeat(phase, true, Some(0)),
                matches!(phase, 1 | 3)
            );
        }
    }

    #[test]
    fn requires_a_sealed_floor_and_a_confirmed_detached_defeat() {
        for phase in [1, 3] {
            for hp in [None, Some(-1), Some(1), Some(50)] {
                assert!(!recover_legacy_tengu_defeat(phase, true, hp));
            }
            assert!(!recover_legacy_tengu_defeat(phase, false, Some(0)));
        }
    }
}
