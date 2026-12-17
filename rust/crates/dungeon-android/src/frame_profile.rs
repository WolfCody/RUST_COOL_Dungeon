// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in wall-clock measurements. Sampling never affects the fixed-step clock.
use std::time::Instant;

const N: usize = 240;
const LEGACY_NATIVE_FIELDS: usize = 9;
const STALL_FIELDS: usize = 5;
const PROFILE_FIELDS: usize = LEGACY_NATIVE_FIELDS + STALL_FIELDS;

#[derive(Default)]
struct DropSample {
    frames: u32,
    most_dropped_ms: f32,
    gap_ms: f32,
    delta_ms: f32,
    previous_native_ms: f32,
}

impl DropSample {
    fn record(&mut self, dropped_ms: f32, gap_ms: f32, delta_ms: f32, previous_native_ms: f32) {
        if dropped_ms <= 0. {
            return;
        }
        self.frames += 1;
        if dropped_ms > self.most_dropped_ms {
            self.most_dropped_ms = dropped_ms;
            self.gap_ms = gap_ms;
            self.delta_ms = delta_ms;
            self.previous_native_ms = previous_native_ms;
        }
    }

    fn report(&self) -> [f32; STALL_FIELDS] {
        [
            self.frames as f32,
            self.most_dropped_ms,
            self.gap_ms,
            self.delta_ms,
            self.previous_native_ms,
        ]
    }
}
pub(crate) struct Profile {
    previous: Instant,
    intervals: [f32; N],
    native: [f32; N],
    count: usize,
    steps: f32,
    dropped_ms: f32,
    bytes: usize,
    last_native_ms: f32,
    stall: DropSample,
}

fn percentiles(values: &mut [f32]) -> [f32; 3] {
    values.sort_unstable_by(f32::total_cmp);
    [50, 95, 99].map(|p| values[(p * values.len()).div_ceil(100) - 1])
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
            last_native_ms: 0.,
            stall: DropSample::default(),
        }
    }

    pub fn sample(
        &mut self,
        start: Instant,
        steps: f32,
        dropped: f32,
        frame_seconds: f32,
        bytes: usize,
    ) -> Option<[f32; PROFILE_FIELDS]> {
        let elapsed = start.saturating_duration_since(self.previous);
        self.previous = start;
        if elapsed.is_zero() {
            return None;
        }
        let gap_ms = elapsed.as_secs_f32() * 1000.;
        let native_ms = start.elapsed().as_secs_f32() * 1000.;
        let dropped_ms = dropped * 1000.;
        self.stall.record(
            dropped_ms,
            gap_ms,
            frame_seconds * 1000.,
            self.last_native_ms,
        );
        self.last_native_ms = native_ms;
        self.intervals[self.count] = gap_ms;
        self.native[self.count] = native_ms;
        self.count += 1;
        self.steps += steps;
        self.dropped_ms += dropped_ms;
        self.bytes += bytes;
        if self.count < N {
            return None;
        }
        let [a, b, c] = percentiles(&mut self.intervals);
        let [d, e, f] = percentiles(&mut self.native);
        let mut report = [0.; PROFILE_FIELDS];
        report[..LEGACY_NATIVE_FIELDS].copy_from_slice(&[
            a,
            b,
            c,
            d,
            e,
            f,
            self.steps,
            self.dropped_ms,
            self.bytes as f32,
        ]);
        report[LEGACY_NATIVE_FIELDS..].copy_from_slice(&self.stall.report());
        self.count = 0;
        self.steps = 0.;
        self.dropped_ms = 0.;
        self.bytes = 0;
        self.stall = DropSample::default();
        Some(report)
    }
}

// FpsRenderStats.java packs a count followed by complete rows. Keep the old
// nine-float report prefix intact. No extra Java -> Rust call on a hot frame.
const STRIDE: usize = 6;
const INPUT: usize = 1 + N * STRIDE;
const REPORT: usize = 16;
const COUNT: usize = REPORT - 1;
const OLD_PACKET: usize = COUNT + INPUT;
const NEW_PACKET: usize = OLD_PACKET + STALL_FIELDS;

fn render_summary(input: &[f32; INPUT]) -> [f32; 7] {
    let count = input[0] as usize;
    if count == 0 || count > N || input[0] != count as f32 {
        return [0.; 7];
    }
    let mut world = [0.; N];
    let mut hud = [0.; N];
    let mut fraction = 0.;
    let mut calls = 0.;
    let mut peak = 0_f32;
    let mut writes = 0.;
    for (i, row) in input[1..].chunks_exact(STRIDE).take(count).enumerate() {
        if !row.iter().all(|v| v.is_finite() && *v >= 0.) || row[3] == 0. || row[2] > row[3] {
            return [0.; 7];
        }
        world[i] = row[0];
        hud[i] = row[1];
        fraction += row[2] / row[3];
        calls += row[4];
        peak = peak.max(row[5]);
        writes += row[5];
    }
    let n = count as f32;
    [
        percentiles(&mut world[..count])[1],
        percentiles(&mut hud[..count])[1],
        100. * fraction / n,
        calls / n,
        peak,
        writes / n,
        n,
    ]
}

// Keep the ~6 KiB temporary off the normal JNI step's stack.
#[inline(never)]
pub(crate) fn publish(
    env: &jni::JNIEnv<'_>,
    output: &jni::objects::JFloatArray<'_>,
    native: &[f32; PROFILE_FIELDS],
) -> jni::errors::Result<()> {
    let size = env.get_array_length(output)? as usize;
    if size != OLD_PACKET && size != NEW_PACKET {
        return env.set_float_array_region(output, 0, &native[..LEGACY_NATIVE_FIELDS]);
    }
    let mut input = [0.; INPUT];
    env.get_float_array_region(output, COUNT as i32, &mut input)?;
    let mut report = [0.; REPORT];
    report[..LEGACY_NATIVE_FIELDS].copy_from_slice(&native[..LEGACY_NATIVE_FIELDS]);
    report[LEGACY_NATIVE_FIELDS..].copy_from_slice(&render_summary(&input));
    env.set_float_array_region(output, 0, &report)?;
    if size == NEW_PACKET {
        env.set_float_array_region(output, OLD_PACKET as i32, &native[LEGACY_NATIVE_FIELDS..])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn nearest_rank_and_disjoint_windows() {
        let mut now = Instant::now();
        let mut profile = Profile::new(now);
        assert!(profile.sample(now, 1., 1., 0.2, 10).is_none());
        for window in 1..=2 {
            for i in (1..=N).rev() {
                now += Duration::from_millis((i * window) as u64);
                let result = profile.sample(now, 2., 0.125, 0.2, 16);
                assert_eq!(result.is_some(), i == 1);
                if let Some(values) = result {
                    for (actual, rank) in values.iter().zip([120, 228, 238]) {
                        assert!((actual - (rank * window) as f32).abs() < 0.001);
                    }
                    assert_eq!(&values[6..LEGACY_NATIVE_FIELDS], &[480., 30000., 3840.]);
                    assert_eq!(values[9], N as f32);
                    assert_eq!(values[10], 125.);
                    assert!((values[11] - (N * window) as f32).abs() < 0.001);
                    assert_eq!(values[12], 200.);
                }
            }
        }
    }

    #[test]
    fn worst_drop_reports_the_corresponding_frame_not_the_longest_interval() {
        let mut drops = DropSample::default();
        drops.record(0., 450., 0., 2.);
        drops.record(133.333, 240., 200., 3.);
        drops.record(41.666, 260., 108.333, 5.);
        assert_eq!(drops.report(), [2., 133.333, 240., 200., 3.]);
    }

    #[test]
    fn render_stats_include_skipped_draws_and_ignore_stale_rows() {
        assert_eq!(OLD_PACKET, 1456);
        assert_eq!(NEW_PACKET, 1461);
        let mut input = [0.; INPUT];
        input[0] = N as f32;
        for (i, row) in input[1..].chunks_exact_mut(STRIDE).enumerate() {
            let mut sample = [i as f32 + 1., (N - i) as f32, 900., 1200., 2., 144.];
            if i % 2 == 0 {
                sample[2] = 0.;
                sample[4] = 0.;
                sample[5] = 0.;
            }
            row.copy_from_slice(&sample);
        }
        let full = render_summary(&input);
        assert_eq!(full, [228., 228., 37.5, 1., 144., 72., 240.]);
        input[0] = 1.;
        assert_eq!(render_summary(&input), [1., 240., 0., 0., 0., 0., 1.]);
        input[1] = f32::NAN;
        assert_eq!(render_summary(&input), [0.; 7]);
        for count in [0., -1., 0.5, 241., f32::INFINITY] {
            input[0] = count;
            assert_eq!(render_summary(&input), [0.; 7]);
        }
    }

    #[test]
    #[ignore = "release-mode CPU cost per 240 frames, excluding JNI"]
    fn render_summary_bench() {
        use std::hint::black_box;
        let mut input = [1.; INPUT];
        input[0] = N as f32;
        for (i, row) in input[1..].chunks_exact_mut(STRIDE).enumerate() {
            row[0] = (i * 137 % 241) as f32;
            row[1] = (i * 23 % 127) as f32;
        }
        let start = Instant::now();
        for _ in 0..10_000 {
            black_box(render_summary(black_box(&input)));
        }
        eprintln!("CPU per 240 render samples: {:?}", start.elapsed() / 10_000);
    }
}
