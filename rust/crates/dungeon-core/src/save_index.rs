// SPDX-License-Identifier: GPL-3.0-or-later
//! Slot numbers start at 1. A negative level denotes an occupied file with
//! no readable preview. Only an absent file or a deletion marker is free.
pub const MAX_SLOTS: usize = 15;

/// The low nibble identifies the first free slot (0 if full). Remaining
/// nibbles contain readable slots in display order, then protected slots.
pub fn catalog(records: &[i64], recent: bool) -> Option<u64> {
    if records.len() % 2 != 0 || records.len() > MAX_SLOTS * 2 {
        return None;
    }
    let mut order = [0usize; MAX_SLOTS];
    let (mut n, mut free) = (0, 0);
    for (i, pair) in records.chunks_exact(2).enumerate() {
        if pair[0] == 0 {
            if free == 0 {
                free = i + 1;
            }
        } else {
            order[n] = i;
            n += 1;
        }
    }
    order[..n].sort_unstable_by_key(|&i| {
        let level = records[2 * i];
        (
            level < 0,
            std::cmp::Reverse(if recent { 0 } else { level }),
            std::cmp::Reverse(records[2 * i + 1]),
            i,
        )
    });
    let mut packed = free as u64;
    for (rank, &i) in order[..n].iter().enumerate() {
        packed |= ((i + 1) as u64) << (4 * (rank + 1));
    }
    Some(packed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protect_unreadable_files_and_break_ties_by_slot() {
        let data = [-1, 0, 0, 0, 8, i64::MIN, 7, i64::MAX, 8, i64::MIN];
        assert_eq!(catalog(&data, false), Some(0x14532));
        assert_eq!(catalog(&data, true), Some(0x15342));
        assert_eq!(catalog(&[-1, 0, -1, 0], false), Some(0x210));
        assert_eq!(catalog(&[0; 14], false), Some(1));
        assert_eq!(catalog(&[1; 30], true), Some(0xfedcba9876543210));
        assert_eq!(catalog(&[1; 32], true), None);
        assert_eq!(catalog(&[1], true), None);
    }
}
