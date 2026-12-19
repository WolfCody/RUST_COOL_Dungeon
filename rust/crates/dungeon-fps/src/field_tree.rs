// SPDX-License-Identifier: GPL-3.0-or-later
//! Two bits per node in Hero's campaign record. Indices are save ABI.
use crate::runtime::FieldTraining;

pub const COUNT: usize = 15;
const NODES: [(i32, i32, i32); COUNT] = [
    (-1, 4, 2),
    (0, 2, 2),
    (0, 6, 2),
    (1, 2, 1),
    (1, 2, 3),
    (2, 6, 1),
    (2, 6, 3),
    (3, 0, 1),
    (4, 0, 3),
    (5, 8, 1),
    (6, 8, 3),
    (3, 2, 0),
    (4, 2, 4),
    (5, 6, 0),
    (6, 6, 4),
];
// Each operator has two favoured disciplines in addition to their signature weapon.
const FOCUS: [[usize; 2]; 7] = [[1, 6], [12, 11], [7, 14], [3, 8], [9, 10], [4, 13], [1, 5]];
const BONUS: [i32; COUNT] = [8, 8, 4, 6, 4, 6, 6, 12, 8, 8, 10, 15, 12, 15, 10];
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct FieldTree {
    mask: i32,
    points: i32,
    focus: [usize; 2],
}
impl FieldTree {
    pub fn load(operator: i32, level: i32, saved: i32, buy: i32) -> Option<Self> {
        let mut t = Self {
            mask: 0,
            points: level.clamp(0, 30),
            focus: *FOCUS.get(operator.checked_sub(1)? as usize)?,
        };
        for i in 0..COUNT {
            let n = (saved >> (2 * i)) & 3;
            if n > 0 && t.available(i) {
                let paid = n.min(2).min(t.points);
                t.mask |= paid << (2 * i);
                t.points -= paid;
            }
        }
        if (0..COUNT as i32).contains(&buy) && t.available(buy as usize) {
            t.mask += 1 << (buy * 2);
            t.points -= 1;
        }
        // -1 only reads. -(index+2) returns exactly one paid rank.
        if let Some(i) = (-2_i32)
            .checked_sub(buy)
            .filter(|i| (0..COUNT as i32).contains(i))
        {
            if t.refundable(i as usize) {
                t.mask -= 1 << (i * 2);
                t.points += 1;
            }
        }
        Some(t)
    }
    fn rank(self, i: usize) -> i32 {
        (self.mask >> (i * 2)) & 3
    }
    fn available(self, i: usize) -> bool {
        let p = NODES[i].0;
        self.points > 0 && self.rank(i) < 2 && (p < 0 || self.rank(p as usize) > 0)
    }
    fn refundable(self, i: usize) -> bool {
        self.rank(i) == 2
            || (self.rank(i) == 1
                && !NODES
                    .iter()
                    .enumerate()
                    .any(|(child, node)| node.0 == i as i32 && self.rank(child) > 0))
    }
    // A matched pair of the operator's favourite disciplines boosts the
    // signature weapon only. Nothing extra needs to survive in a save file.
    fn mastery(self) -> i32 {
        4 * self.rank(self.focus[0]).min(self.rank(self.focus[1]))
    }
    fn step(self, i: usize) -> i32 {
        BONUS[i] * if self.focus.contains(&i) { 3 } else { 2 } / 2
    }
    fn value(self, i: usize) -> i32 {
        self.rank(i) * self.step(i)
    }
    pub fn panel(self) -> [i32; 4 + 7 * COUNT] {
        let mut out = [0; 4 + 7 * COUNT];
        out[2 + 7 * COUNT] = self.mastery();
        out[..2].copy_from_slice(&[self.mask, self.points]);
        for (i, (p, x, y)) in NODES.into_iter().enumerate() {
            if self.refundable(i) {
                out[3 + 7 * COUNT] |= 1 << i;
            }
            out[2 + i * 7..9 + i * 7].copy_from_slice(&[
                p,
                x,
                y,
                self.rank(i),
                self.available(i) as i32,
                self.step(i),
                self.focus.contains(&i) as i32,
            ]);
        }
        out
    }
    pub fn recoil(self) -> f32 {
        1. - self.value(1) as f32 / 100.
    }
    pub(crate) fn spread(self) -> f32 {
        1. - self.value(3) as f32 / 100.
    }
    pub(crate) fn motion(self) -> f32 {
        1. - self.value(7) as f32 / 100.
    }
    pub(crate) fn reach(self) -> f32 {
        self.value(9) as f32 / 100.
    }
    pub(crate) fn calm(self) -> f32 {
        1. + self.value(11) as f32 / 100.
    }
    pub(crate) fn recovery(self) -> f32 {
        1. + self.value(13) as f32 / 100.
    }
    pub(crate) fn quiet(self) -> f32 {
        1. - self.value(14) as f32 / 100.
    }
    fn damage(self, base: u16, training: FieldTraining, percent: i32) -> u16 {
        let signature = if training != FieldTraining::None {
            self.value(0) + self.mastery()
        } else {
            0
        };
        ((i32::from(base) * (100 + signature + percent) + 50) / 100).min(i32::from(u16::MAX)) as u16
    }
    pub(crate) fn shot(self, base: u16, training: FieldTraining, head: bool, empty: bool) -> u16 {
        self.damage(
            base,
            training,
            self.value(4) + self.value(8) * i32::from(head) + self.value(12) * i32::from(empty),
        )
    }
    pub(crate) fn slash(
        self,
        base: u16,
        training: FieldTraining,
        sweep: bool,
        counter: bool,
    ) -> u16 {
        self.damage(
            base,
            training,
            self.value(2)
                + self.value(if sweep {
                    5
                } else if counter {
                    10
                } else {
                    6
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budgets_parents_and_save_roundtrip() {
        for id in 1..=7 {
            let mut t = FieldTree::load(id, 1, 0, 14).unwrap();
            assert_eq!(t.mask, 0);
            for i in 0..30 {
                t = FieldTree::load(id, i + 1, t.mask, i / 2).unwrap();
                assert_eq!(t.points, 0);
                assert_eq!(FieldTree::load(id, i + 1, t.mask, 0).unwrap(), t);
                assert_eq!(t.rank((i / 2) as usize), 1 + i % 2);
            }
            assert_eq!(FieldTree::load(id, 31, -1, -1).unwrap(), t);
            assert!(t.recoil() < 1. && t.reach() > 0. && t.quiet() < 1.);
        }
        assert!(FieldTree::load(i32::MIN, 30, 0, 3).is_none());
        assert_eq!(FieldTree::load(1, 30, 1 << 28, -1).unwrap().mask, 0);
    }
    #[test]
    fn matched_specialties_and_refunds_preserve_the_tree() {
        for id in 1..=7 {
            let full = FieldTree::load(id, 30, -1, -1).unwrap();
            assert_eq!(full.panel()[107], 8);
            assert_eq!(
                full.shot(100, FieldTraining::ControlledFire, false, false)
                    - full.shot(100, FieldTraining::None, false, false),
                24
            );
            let half = FieldTree::load(id, 30, full.mask, -2 - full.focus[0] as i32).unwrap();
            assert_eq!((half.mastery(), half.points), (4, 1));
            assert_eq!(
                FieldTree::load(id, 30, half.mask, full.focus[0] as i32),
                Some(full)
            );
            let root = FieldTree::load(id, 30, full.mask, -2).unwrap();
            assert_eq!(root.panel()[108] & 1, 0);
            assert_eq!(FieldTree::load(id, 30, root.mask, -2), Some(root));
            assert_eq!(FieldTree::load(id, 30, root.mask, i32::MIN), Some(root));
            let mut empty = full;
            for i in (0..COUNT).rev() {
                for _ in 0..2 {
                    empty = FieldTree::load(id, 30, empty.mask, -2 - i as i32).unwrap();
                }
            }
            assert_eq!((empty.mask, empty.points), (0, 30));
        }
    }
    #[test]
    fn identity_and_specialty_follow_equipment() {
        let wolf = FieldTree::load(7, 3, 1, 1).unwrap();
        let owl = FieldTree::load(4, 3, 1, 1).unwrap();
        assert!(wolf.recoil() < owl.recoil());
        assert_eq!(
            wolf.shot(100, FieldTraining::ControlledFire, false, false),
            108
        );
        assert_eq!(wolf.shot(100, FieldTraining::None, false, false), 100);
        let cat = FieldTree::load(5, 30, -1, -1).unwrap();
        assert!(
            cat.slash(100, FieldTraining::Riposte, false, true)
                > cat.slash(100, FieldTraining::Riposte, false, false)
        );
    }
}
