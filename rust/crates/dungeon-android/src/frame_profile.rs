// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in wall-clock measurements. Sampling never affects the fixed-step clock.
use std::time::Instant;

const N: usize = 240;
pub(crate) struct Profile {
    previous: Instant,
    intervals: [f32; N],
    native: [f32; N],
    count: usize,
    steps: f32,
    dropped_ms: f32,
    bytes: usize,
}

fn percentiles(values: &mut [f32; N]) -> [f32; 3] {
    values.sort_unstable_by(f32::total_cmp);
    [50, 95, 99].map(|p| values[(p * N).div_ceil(100) - 1])
}

impl Profile {
    pub fn new(start: Instant) -> Self {
        Self {
            previous: start,
            intervals: [0.; N],
            native: [0.; N],
            count: 0,
            steps: 0.,
            dropped_ms: 0.,
            bytes: 0,
        }
    }

    pub fn sample(
        &mut self,
        start: Instant,
        steps: f32,
        dropped: f32,
        bytes: usize,
    ) -> Option<[f32; 9]> {
        let elapsed = start.saturating_duration_since(self.previous);
        self.previous = start;
        if elapsed.is_zero() {
            return None;
        }
        self.intervals[self.count] = elapsed.as_secs_f32() * 1000.;
        self.native[self.count] = start.elapsed().as_secs_f32() * 1000.;
        self.count += 1;
        self.steps += steps;
        self.dropped_ms += dropped * 1000.;
        self.bytes += bytes;
        if self.count < N {
            return None;
        }
        let [a, b, c] = percentiles(&mut self.intervals);
        let [d, e, f] = percentiles(&mut self.native);
        let report = [
            a,
            b,
            c,
            d,
            e,
            f,
            self.steps,
            self.dropped_ms,
            self.bytes as f32,
        ];
        self.count = 0;
        self.steps = 0.;
        self.dropped_ms = 0.;
        self.bytes = 0;
        Some(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn nearest_rank_and_disjoint_windows() {
        let mut now = Instant::now();
        let mut profile = Profile::new(now);
        assert!(profile.sample(now, 1., 1., 10).is_none());
        for window in 1..=2 {
            for i in (1..=N).rev() {
                now += Duration::from_millis((i * window) as u64);
                let result = profile.sample(now, 2., 0.125, 16);
                assert_eq!(result.is_some(), i == 1);
                if let Some(values) = result {
                    for (actual, rank) in values.iter().zip([120, 228, 238]) {
                        assert!((actual - (rank * window) as f32).abs() < 0.001);
                    }
                    assert_eq!(&values[6..], &[480., 30000., 3840.]);
                }
            }
        }
    }
}
