//! Run-wide identity and appearance mapping for ordinary potions and scrolls.
//! Import the original campaign mapping on FPS entry; never reroll an existing
//! 2D save. Seeded construction is for future Rust-owned new campaigns only.

pub const IDENTITY_COUNT: usize = 12;
pub const SNAPSHOT_VERSION: u8 = 1;
const KNOWN_MASK: u16 = (1 << IDENTITY_COUNT) - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Potion,
    Scroll,
}

/// Stable codes in Generator.Category order, not randomized appearance IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub family: Family,
    pub code: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub family: Family,
    pub label: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdentificationSnapshot {
    pub version: u8,
    pub potion_labels: [u8; IDENTITY_COUNT],
    pub scroll_labels: [u8; IDENTITY_COUNT],
    pub known_potions: u16,
    pub known_scrolls: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidIdentification;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdentificationBook {
    snapshot: IdentificationSnapshot,
}

impl IdentificationBook {
    /// A native-only new run. Never use to replace an imported campaign map.
    pub fn seeded(seed: u64) -> Self {
        let mut rng = seed;
        let potion_labels = permutation(&mut rng);
        let scroll_labels = permutation(&mut rng);
        Self {
            snapshot: IdentificationSnapshot {
                version: SNAPSHOT_VERSION,
                potion_labels,
                scroll_labels,
                known_potions: 0,
                known_scrolls: 0,
            },
        }
    }

    pub fn restore(snapshot: IdentificationSnapshot) -> Result<Self, InvalidIdentification> {
        if snapshot.version != SNAPSHOT_VERSION
            || !valid_permutation(&snapshot.potion_labels)
            || !valid_permutation(&snapshot.scroll_labels)
            || snapshot.known_potions & !KNOWN_MASK != 0
            || snapshot.known_scrolls & !KNOWN_MASK != 0
        {
            return Err(InvalidIdentification);
        }
        Ok(Self { snapshot })
    }

    pub const fn snapshot(self) -> IdentificationSnapshot {
        self.snapshot
    }

    fn labels(&self, family: Family) -> &[u8; IDENTITY_COUNT] {
        match family {
            Family::Potion => &self.snapshot.potion_labels,
            Family::Scroll => &self.snapshot.scroll_labels,
        }
    }

    fn known(&self, family: Family) -> u16 {
        match family {
            Family::Potion => self.snapshot.known_potions,
            Family::Scroll => self.snapshot.known_scrolls,
        }
    }

    pub fn appearance(&self, identity: Identity) -> Option<Appearance> {
        let label = *self
            .labels(identity.family)
            .get(usize::from(identity.code))?;
        Some(Appearance {
            family: identity.family,
            label,
        })
    }

    /// Simulation-only resolution. Do not pass the result to an unknown-item HUD.
    pub fn resolve(&self, appearance: Appearance) -> Option<Identity> {
        let code = self
            .labels(appearance.family)
            .iter()
            .position(|label| *label == appearance.label)?;
        Some(Identity {
            family: appearance.family,
            code: code as u8,
        })
    }

    /// The only identity query intended for presentation.
    pub fn inspect(&self, appearance: Appearance) -> Option<Identity> {
        let identity = self.resolve(appearance)?;
        (self.known(identity.family) & (1 << identity.code) != 0).then_some(identity)
    }

    /// Reveal all instances of an appearance after confirmed use/identification.
    pub fn identify(&mut self, appearance: Appearance) -> Result<bool, InvalidIdentification> {
        let identity = self.resolve(appearance).ok_or(InvalidIdentification)?;
        let known = match identity.family {
            Family::Potion => &mut self.snapshot.known_potions,
            Family::Scroll => &mut self.snapshot.known_scrolls,
        };
        let mask = 1 << identity.code;
        let changed = *known & mask == 0;
        *known |= mask;
        Ok(changed)
    }
}

fn valid_permutation(labels: &[u8; IDENTITY_COUNT]) -> bool {
    let mut seen = 0_u16;
    for &label in labels {
        if usize::from(label) >= IDENTITY_COUNT {
            return false;
        }
        let bit = 1 << label;
        if seen & bit != 0 {
            return false;
        }
        seen |= bit;
    }
    seen == KNOWN_MASK
}

fn next_random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

fn permutation(state: &mut u64) -> [u8; IDENTITY_COUNT] {
    let mut labels = core::array::from_fn(|i| i as u8);
    for i in (1..IDENTITY_COUNT).rev() {
        let bound = (i + 1) as u64;
        let threshold = bound.wrapping_neg() % bound;
        let mut random = next_random(state);
        while random < threshold {
            random = next_random(state);
        }
        labels.swap(i, (random % bound) as usize);
    }
    labels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_seed_and_bijections_for_both_families() {
        for seed in 0..128 {
            let book = IdentificationBook::seeded(seed);
            assert_eq!(book, IdentificationBook::seeded(seed));
            for family in [Family::Potion, Family::Scroll] {
                for code in 0..IDENTITY_COUNT as u8 {
                    let identity = Identity { family, code };
                    let appearance = book.appearance(identity).unwrap();
                    assert_eq!(book.resolve(appearance), Some(identity));
                    assert_eq!(book.inspect(appearance), None);
                }
            }
            assert_eq!(IdentificationBook::restore(book.snapshot()), Ok(book));
        }
        assert_ne!(IdentificationBook::seeded(0), IdentificationBook::seeded(1));
    }

    #[test]
    fn identification_is_family_scoped_and_survives_restore() {
        let mut book = IdentificationBook::seeded(42);
        let potion = Appearance {
            family: Family::Potion,
            label: 3,
        };
        let scroll = Appearance {
            family: Family::Scroll,
            label: 3,
        };
        assert!(book.identify(potion).unwrap());
        assert!(!book.identify(potion).unwrap());
        let restored = IdentificationBook::restore(book.snapshot()).unwrap();
        assert_eq!(restored.inspect(potion), book.resolve(potion));
        assert_eq!(restored.inspect(scroll), None);
    }

    #[test]
    fn rejects_corrupt_mapping_version_and_knowledge() {
        let book = IdentificationBook::seeded(7);
        let mut snapshot = book.snapshot();
        snapshot.potion_labels[0] = snapshot.potion_labels[1];
        assert_eq!(
            IdentificationBook::restore(snapshot),
            Err(InvalidIdentification)
        );
        snapshot = book.snapshot();
        snapshot.version = 2;
        assert_eq!(
            IdentificationBook::restore(snapshot),
            Err(InvalidIdentification)
        );
        snapshot = book.snapshot();
        snapshot.known_scrolls = u16::MAX;
        assert_eq!(
            IdentificationBook::restore(snapshot),
            Err(InvalidIdentification)
        );
    }
}
