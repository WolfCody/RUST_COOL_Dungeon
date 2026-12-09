// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure gameplay state for the CorrosiveGas blob.
//!
//! The Android/game adapter owns cell iteration, character lookup, immunity
//! checks, buff attachment, visuals, and save-bundle IO. Source keys are
//! stable adapter-defined identifiers; this module does not serialize Java
//! class objects or prescribe a save format.

/// Corrosion duration requested by one active CorrosiveGas cell.
pub const CORROSIVE_GAS_DURATION: f32 = 2.0;

/// Provenance and strength shared by the legacy CorrosiveGas blob.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CorrosiveGasState {
    strength: i32,
    source_key: Option<String>,
}

/// Effect request produced for one occupied gas cell.
#[derive(Clone, Debug, PartialEq)]
pub struct CorrosiveGasApplication {
    /// Duration passed to the Corrosion buff.
    pub duration: f32,
    /// Gas strength passed to the Corrosion buff as damage.
    pub strength: i32,
    /// Stable provenance key, interpreted by the platform adapter.
    pub source_key: Option<String>,
}

impl CorrosiveGasState {
    /// Construct the state from values decoded by the platform save adapter.
    pub fn from_saved_state(strength: i32, source_key: Option<String>) -> Self {
        Self {
            strength,
            source_key,
        }
    }

    pub const fn strength(&self) -> i32 {
        self.strength
    }

    pub fn source_key(&self) -> Option<&str> {
        self.source_key.as_deref()
    }

    /// Match CorrosiveGas.setStrength: replace provenance only for a
    /// strictly stronger source. Equal strength does not replace the source.
    pub fn set_strength(&mut self, strength: i32, source_key: Option<String>) -> &mut Self {
        if strength > self.strength {
            self.strength = strength;
            self.source_key = source_key;
        }
        self
    }

    /// Match CorrosiveGas.evolve's empty-blob cleanup.
    pub fn clear_if_empty(&mut self, total_volume: i32) {
        if total_volume == 0 {
            self.strength = 0;
            self.source_key = None;
        }
    }

    /// Return the Corrosion buff request for an active, non-immune cell.
    pub fn application_at_cell(
        &self,
        volume: i32,
        immune: bool,
    ) -> Option<CorrosiveGasApplication> {
        crate::blob_effects::gas_affects_character(volume, immune).then(|| {
            CorrosiveGasApplication {
                duration: CORROSIVE_GAS_DURATION,
                strength: self.strength,
                source_key: self.source_key.clone(),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_stronger_source_replaces_strength_and_provenance() {
        let mut gas = CorrosiveGasState::default();
        gas.set_strength(4, Some("wand-corrosion".into()));
        gas.set_strength(4, Some("other-source".into()));
        assert_eq!(gas.strength(), 4);
        assert_eq!(gas.source_key(), Some("wand-corrosion"));

        gas.set_strength(7, None);
        assert_eq!(gas.strength(), 7);
        assert_eq!(gas.source_key(), None);
    }

    #[test]
    fn empty_blob_resets_strength_and_source() {
        let mut gas = CorrosiveGasState::from_saved_state(9, Some("wand-corrosion".into()));
        gas.clear_if_empty(1);
        assert_eq!(gas.strength(), 9);
        gas.clear_if_empty(0);
        assert_eq!(gas.strength(), 0);
        assert_eq!(gas.source_key(), None);
    }

    #[test]
    fn active_non_immune_cell_requests_corrosion_with_source() {
        let mut gas = CorrosiveGasState::default();
        gas.set_strength(6, Some("wand-corrosion".into()));
        assert_eq!(
            gas.application_at_cell(1, false),
            Some(CorrosiveGasApplication {
                duration: 2.0,
                strength: 6,
                source_key: Some("wand-corrosion".into()),
            })
        );
    }

    #[test]
    fn empty_or_immune_cells_do_not_request_corrosion() {
        let gas = CorrosiveGasState::from_saved_state(5, None);
        assert_eq!(gas.application_at_cell(0, false), None);
        assert_eq!(gas.application_at_cell(-1, false), None);
        assert_eq!(gas.application_at_cell(5, true), None);
    }

    #[test]
    fn missing_source_is_preserved_for_non_wand_corrosion() {
        let mut gas = CorrosiveGasState::default();
        gas.set_strength(3, None);
        let application = gas.application_at_cell(1, false).unwrap();
        assert_eq!(application.source_key, None);
    }
}
