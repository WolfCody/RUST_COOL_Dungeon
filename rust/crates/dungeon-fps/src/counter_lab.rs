//! Isolated timing experiment. Run or test with cargo {run,test} -p dungeon-fps --example counter_lab.
//! No campaign state, controls, or damage callbacks. All values are provisional.
use crate::clock::{ClockError, FixedStepClock};

const HZ: u32 = 120;
const RECOVERY: u32 = 54; // 450 ms
const COUNTER: u32 = 36; // 300 ms

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reward {
    Normal,
    Perfect,
}

#[derive(Default)]
struct Lab {
    // Each index identifies one distinct telegraphed strike in this encounter.
    impacts: [Option<u32>; 2],
    ready_at: u32,
    opportunity: Option<(usize, u32, Reward)>,
    last_input: u32,
}

impl Lab {
    fn interrupt(&mut self, strike: usize) {
        if let Some(slot) = self.impacts.get_mut(strike) {
            *slot = None;
        }
        if self.opportunity.is_some_and(|(id, _, _)| id == strike) {
            self.opportunity = None;
        }
    }

    // Called on the simulation timeline before processing controls for this tick.
    fn tick(&mut self, now: u32) -> usize {
        if self.opportunity.is_some_and(|(_, end, _)| now >= end) {
            self.opportunity = None;
        }
        let mut incoming = 0;
        for slot in &mut self.impacts {
            if slot.is_some_and(|impact| impact <= now) {
                incoming += 1;
                *slot = None;
            }
        }
        incoming
    }

    // Positive sequence numbers identify discrete input edges, including rejected ones.
    fn accept(&mut self, seq: u32) -> bool {
        if seq <= self.last_input {
            return false;
        }
        self.last_input = seq;
        true
    }

    fn parry(&mut self, now: u32, seq: u32, strike: usize) -> Option<Reward> {
        if !self.accept(seq) || now < self.ready_at || self.opportunity.is_some() {
            return None;
        }
        let impact = self.impacts.get(strike).copied().flatten()?;
        // Compare integer tick distances against 180/80 ms without rounding up.
        let lead = u64::from(impact.saturating_sub(now)) * 1000;
        if lead == 0 || lead > 180 * u64::from(HZ) {
            self.ready_at = now.saturating_add(RECOVERY);
            return None;
        }
        let reward = if lead <= 80 * u64::from(HZ) {
            Reward::Perfect
        } else {
            Reward::Normal
        };
        self.impacts[strike] = None;
        self.opportunity = Some((strike, now.saturating_add(COUNTER), reward));
        Some(reward)
    }

    fn counter(&mut self, now: u32, seq: u32, strike: usize) -> Option<u32> {
        if !self.accept(seq) {
            return None;
        }
        let (id, end, reward) = self.opportunity?;
        if id != strike || now >= end {
            return None;
        }
        self.opportunity = None;
        Some(match reward {
            Reward::Normal => 150,
            Reward::Perfect => 200,
        })
    }
}

fn encounter() -> Lab {
    Lab {
        impacts: [Some(60), Some(68)],
        ..Lab::default()
    }
}

fn replay(fps: u32, interrupted: bool) -> Result<(usize, Option<u32>), ClockError> {
    let mut clock = FixedStepClock::new(HZ, 0.25, 8)?;
    let mut lab = encounter();
    let mut now = 0;
    let mut incoming = 0;
    let mut bonus = None;
    for _ in 0..fps {
        let frame = clock.advance(1.0 / f64::from(fps))?;
        for _ in 0..frame.fixed_steps {
            incoming += lab.tick(now);
            match now {
                51 => {
                    lab.parry(now, 1, 0);
                }
                56 if interrupted => lab.interrupt(0),
                70 => bonus = lab.counter(now, 2, 0),
                _ => {}
            }
            now += 1;
        }
    }
    Ok((incoming, bonus))
}

const IMPACT: u32 = 144;
#[derive(Default)]
pub struct TouchCounter {
    lab: Lab,
    now: u32,
    status: i32,
}

impl TouchCounter {
    pub fn press(&mut self, button: i32) {
        match button {
            1 => {
                self.lab = Lab {
                    impacts: [Some(IMPACT), None],
                    ..Lab::default()
                };
                self.now = 0;
                self.status = 1;
            }
            2 if self.status == 1 => {
                self.status = match self.lab.parry(self.now, 1, 0) {
                    Some(Reward::Normal) => 2,
                    Some(Reward::Perfect) => 3,
                    None => 4,
                }
            }
            3 if matches!(self.status, 2 | 3) => {
                self.status = match self.lab.counter(self.now, 2, 0) {
                    Some(150) => 5,
                    Some(200) => 6,
                    _ => 7,
                }
            }
            _ => (),
        }
    }
    pub fn tick(&mut self) {
        if !(1..=3).contains(&self.status) {
            return;
        }
        self.now += 1;
        if self.lab.tick(self.now) > 0 {
            self.status = 8;
        } else if self.status != 1 && self.lab.opportunity.is_none() {
            self.status = 7;
        }
    }
    /// Cursor and window endpoints in fixed ticks.
    pub fn frame(&self) -> [i32; 6] {
        [
            self.status,
            self.now.min(IMPACT) as i32,
            IMPACT as i32,
            (IMPACT - 180 * HZ / 1000) as i32,
            (IMPACT - 80 * HZ / 1000) as i32,
            self.lab
                .opportunity
                .map_or(0, |(_, end, _)| ((end - self.now) * 100 / COUNTER) as i32),
        ]
    }
}

/// Command-line smoke test for the same simulation as the title screen.
pub fn demo() -> Result<(), ClockError> {
    for fps in [30, 60, 120] {
        let (hits, counter) = replay(fps, false)?;
        println!("{fps} FPS, incoming hits {hits}, counter percent {counter:?}");
        println!("{fps} FPS, interrupted result {:?}", replay(fps, true)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_timeline_preserves_second_opponent() {
        for fps in [30, 60, 120] {
            assert_eq!(replay(fps, false), Ok((1, Some(200))));
            assert_eq!(replay(fps, true), Ok((1, None)));
        }
    }

    #[test]
    fn timing_and_exact_recovery_boundaries() {
        let mut lab = encounter();
        assert_eq!(lab.parry(0, 1, 0), None);
        assert_eq!(lab.parry(53, 2, 0), None);
        assert_eq!(lab.parry(54, 3, 0), Some(Reward::Perfect));
        assert_eq!(encounter().parry(38, 1, 0), None);
        assert_eq!(encounter().parry(39, 1, 0), Some(Reward::Normal));
        assert_eq!(encounter().parry(50, 1, 0), Some(Reward::Normal));
        assert_eq!(encounter().parry(51, 1, 0), Some(Reward::Perfect));
        let mut late = encounter();
        assert_eq!(late.tick(60), 1);
        assert_eq!(late.parry(60, 1, 0), None);
    }

    #[test]
    fn cannot_replay_transfer_or_bank_reward() {
        let mut lab = encounter();
        lab.parry(40, 1, 0);
        assert_eq!(lab.counter(41, 1, 0), None);
        assert_eq!(lab.counter(42, 2, 1), None);
        assert_eq!(lab.counter(75, 3, 0), Some(150));
        assert_eq!(lab.counter(75, 4, 0), None);
        let mut expired = encounter();
        expired.parry(40, 1, 0);
        expired.tick(76);
        assert_eq!(expired.counter(76, 2, 0), None);
    }

    #[test]
    fn interruption_cancels_only_matching_strike_or_reward() {
        let mut lab = encounter();
        lab.interrupt(1);
        assert_eq!(lab.parry(50, 1, 1), None);
        assert_eq!(lab.parry(51, 2, 0), Some(Reward::Perfect));
        lab.interrupt(0);
        assert_eq!(lab.counter(52, 3, 0), None);
        assert_eq!(lab.tick(68), 0);
    }
}
