//! Bounded development item grants, independent of normal loot RNG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grant {
    pub family: u8,
    pub code: u8,
    pub count: u8,
}

/// Only a developer-enabled, living campaign may request a grant. The
/// campaign inventory remains authoritative and may reject a full pack.
pub fn grant(enabled: bool, alive: bool, family: i32, code: i32, count: i32) -> Option<Grant> {
    if !enabled || !alive || !(0..=1).contains(&family) || !(0..12).contains(&code) {
        return None;
    }
    if !(1..=10).contains(&count) {
        return None;
    }
    Some(Grant {
        family: family as u8,
        code: code as u8,
        count: count as u8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_are_bounded_and_require_explicit_dev_mode() {
        for family in 0..2 {
            for code in 0..12 {
                assert_eq!(grant(true, true, family, code, 3).unwrap().count, 3);
            }
        }
        assert!(grant(false, true, 0, 1, 3).is_none());
        assert!(grant(true, false, 0, 1, 3).is_none());
        assert!(grant(true, true, 2, 1, 3).is_none());
        assert!(grant(true, true, 0, 12, 3).is_none());
        assert!(grant(true, true, 0, 1, 11).is_none());
    }
}
