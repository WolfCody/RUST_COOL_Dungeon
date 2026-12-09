// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure gameplay decision for the confusion-gas cell effect.
//!
//! The Android/game adapter remains responsible for finding characters in
//! active cells and applying the Vertigo buff. This module only decides
//! whether an active gas cell requests that effect and for how long.

use crate::blob_effects::gas_affects_character;

/// Legacy Vertigo extension requested by one active ConfusionGas cell.
pub const CONFUSION_GAS_VERTIGO_DURATION: f32 = 2.0;

/// Returns the Vertigo duration for an active, non-immune gas cell.
///
/// Empty cells and characters immune to this gas do not receive an effect.
pub fn confusion_gas_duration_at_cell(volume: i32, immune: bool) -> Option<f32> {
    crate::blob_effects::gas_affects_character(volume, immune)
        .then_some(CONFUSION_GAS_VERTIGO_DURATION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_non_immune_cell_requests_two_time_units_of_vertigo() {
        assert_eq!(confusion_gas_duration_at_cell(1, false), Some(2.0));
        assert_eq!(confusion_gas_duration_at_cell(12, false), Some(2.0));
    }

    #[test]
    fn empty_or_negative_cells_do_not_apply_vertigo() {
        assert_eq!(confusion_gas_duration_at_cell(0, false), None);
        assert_eq!(confusion_gas_duration_at_cell(-1, false), None);
    }

    #[test]
    fn immune_characters_do_not_receive_vertigo() {
        assert_eq!(confusion_gas_duration_at_cell(4, true), None);
    }
}
