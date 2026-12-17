//! Retained texture ordering for the six campaign quick slots.
//! The platform supplies live inventory state; this is presentation only.

pub const SLOTS: usize = 6;
const SLOT_MASK: u32 = (1 << SLOTS) - 1;

/// Low 6 result bits retain visibility. Following groups of 3 bits contain
/// visible icon slot indices + 1 in atlas order, with 0 ending the list.
/// Icon kind 0 has no sprite, 1–3 denote atlas/texture groups.
pub fn draw_plan(visible: u32, sources: u32) -> u32 {
    let mut result = visible & SLOT_MASK;
    let mut shift = SLOTS;
    for kind in 1..=3 {
        for slot in 0..SLOTS {
            if visible & (1 << slot) != 0 && (sources >> (2 * slot)) & 3 == kind {
                result |= ((slot + 1) as u32) << shift;
                shift += 3;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_visible_icons_in_stable_texture_groups() {
        let sources = 2 | 1 << 2 | 2 << 4 | 3 << 6 | 1 << 10;
        let visible = SLOT_MASK ^ (1 << 3);
        let plan = draw_plan(visible, sources);
        assert_eq!(plan & SLOT_MASK, visible);
        let order: Vec<_> = (0..SLOTS).map(|i| (plan >> (SLOTS + i * 3)) & 7).collect();
        // Visible empty slot 5 keeps its background/label but emits no icon.
        assert_eq!(order, [2, 6, 1, 3, 0, 0]);
    }

    #[test]
    fn empty_and_full_plans_never_overflow() {
        assert_eq!(draw_plan(0, u32::MAX), 0);
        assert_eq!(draw_plan(u32::MAX, 0), SLOT_MASK);
        assert_eq!(draw_plan(SLOT_MASK, 0x555) >> 21, 6);
    }
}
