//! Short-lived enemy-to-enemy visual-contact relay.
//!
//! A confirmed sighting broadcasts the spotter's last position as an acoustic
//! alert. Recipients use the ordinary hearing perception path and investigate
//! the spotter's position; the network never reveals the player's exact position.

use crate::controller::Vec2;
use crate::enemy::NoiseStimulus;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EnemyAlertNetwork {
    alert: Option<NoiseStimulus>,
    remaining_seconds: f32,
    ally_down_alert: Option<NoiseStimulus>,
    ally_down_remaining_seconds: f32,
}

impl EnemyAlertNetwork {
    const ALERT_SECONDS: f32 = 1.35;
    const ALERT_INTENSITY: f32 = 0.78;

    /// Broadcast a sighting from a living enemy's world position.
    /// Invalid positions and zero IDs are ignored without mutating the network.
    pub fn report_visual_contact(&mut self, source_id: u64, position: Vec2) {
        if !position.x.is_finite() || !position.y.is_finite() {
            return;
        }
        self.alert = Some(NoiseStimulus {
            source_id,
            position,
            intensity: Self::ALERT_INTENSITY,
        });
        self.remaining_seconds = Self::ALERT_SECONDS;
    }

    /// Broadcast an ally being neutralized. This is kept separately from
    /// ordinary visual contacts so a later sighting cannot overwrite the
    /// squad's stronger "operator down" stimulus during its short lifetime.
    pub fn report_ally_down(&mut self, source_id: u64, position: Vec2) {
        if !position.x.is_finite() || !position.y.is_finite() {
            return;
        }
        self.ally_down_alert = Some(NoiseStimulus {
            source_id,
            position,
            intensity: 0.92,
        });
        self.ally_down_remaining_seconds = 2.4;
    }

    /// Return the strongest active alert for an ally, never echoing its own
    /// broadcast. A downed-ally call takes priority over an ordinary sighting.
    pub fn noise_for(self, listener_id: u64) -> Option<NoiseStimulus> {
        self.ally_down_alert
            .filter(|alert| {
                self.ally_down_remaining_seconds > 0.0 && alert.source_id != listener_id
            })
            .or_else(|| {
                self.alert
                    .filter(|alert| self.remaining_seconds > 0.0 && alert.source_id != listener_id)
            })
    }

    /// Expire stale sightings on the fixed simulation clock.
    pub fn advance(&mut self, delta_seconds: f32) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }
        self.remaining_seconds = (self.remaining_seconds - delta_seconds).max(0.0);
        if self.remaining_seconds == 0.0 {
            self.alert = None;
        }
        self.ally_down_remaining_seconds =
            (self.ally_down_remaining_seconds - delta_seconds).max(0.0);
        if self.ally_down_remaining_seconds == 0.0 {
            self.ally_down_alert = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_contact_is_heard_by_allies_but_not_the_spotter() {
        let mut network = EnemyAlertNetwork::default();
        network.report_visual_contact(7, Vec2::new(4.0, 5.0));

        let ally_noise = network.noise_for(8).unwrap();
        assert_eq!(ally_noise.source_id, 7);
        assert_eq!(ally_noise.position, Vec2::new(4.0, 5.0));
        assert_eq!(network.noise_for(7), None);
    }

    #[test]
    fn alert_expires_and_invalid_reports_do_not_replace_valid_state() {
        let mut network = EnemyAlertNetwork::default();
        network.report_visual_contact(7, Vec2::new(4.0, 5.0));
        let before = network;
        network.report_visual_contact(8, Vec2::new(f32::NAN, 1.0));
        assert_eq!(network, before);

        network.advance(0.5);
        assert!(network.noise_for(8).is_some());
        network.advance(1.0);
        assert_eq!(network.noise_for(8), None);
    }

    #[test]
    fn ally_down_alert_overrides_sighting_and_expires_independently() {
        let mut network = EnemyAlertNetwork::default();
        network.report_visual_contact(7, Vec2::new(4.0, 5.0));
        network.report_ally_down(8, Vec2::new(6.0, 7.0));

        let alert = network.noise_for(9).unwrap();
        assert_eq!(alert.source_id, 8);
        assert_eq!(alert.position, Vec2::new(6.0, 7.0));
        assert_eq!(
            network.noise_for(8),
            Some(NoiseStimulus {
                source_id: 7,
                position: Vec2::new(4.0, 5.0),
                intensity: EnemyAlertNetwork::ALERT_INTENSITY,
            })
        );

        network.advance(2.3);
        network.report_visual_contact(9, Vec2::new(8.0, 9.0));
        network.advance(0.2);
        assert_eq!(network.noise_for(10).unwrap().source_id, 9);
    }

    #[test]
    fn zero_is_preserved_as_a_valid_stable_actor_id() {
        let mut network = EnemyAlertNetwork::default();
        network.report_visual_contact(0, Vec2::new(2.0, 3.0));
        assert_eq!(network.noise_for(1).unwrap().source_id, 0);
        assert_eq!(network.noise_for(0), None);
    }

    #[test]
    fn invalid_time_does_not_advance_alert() {
        let mut network = EnemyAlertNetwork::default();
        network.report_visual_contact(7, Vec2::new(4.0, 5.0));
        let before = network;
        network.advance(f32::NAN);
        assert_eq!(network, before);
    }
}
