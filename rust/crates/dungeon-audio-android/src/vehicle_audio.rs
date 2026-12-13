//! One local, non-spatial car voice; synthesis and state edges stay in Rust.

use std::time::{Duration, Instant};

use dungeon_audio::vehicle::{
    cue_sample, engine_loop, engine_mix, EngineMix, VehicleCue, VehicleEdges, VEHICLE_SAMPLE_RATE,
};
use kira::{
    sound::{
        static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings},
        PlaybackState,
    },
    track::{TrackBuilder, TrackHandle},
    AudioManager, DefaultBackend, Frame, Tween,
};

use crate::audio_engine::gain_to_decibels;

const IMPACT_COOLDOWN: Duration = Duration::from_millis(250);

pub(crate) struct VehicleFrame {
    pub driving: bool,
    pub speed: f32,
    pub max_speed: f32,
    pub throttle: f32,
    pub impact: bool,
}

#[derive(Default)]
pub(crate) struct VehicleAudio {
    edges: VehicleEdges,
    track: Option<TrackHandle>,
    samples: Option<VehicleSamples>,
    motor: Option<(StaticSoundHandle, EngineMix)>,
    cues: [Option<StaticSoundHandle>; 3],
    last_impact: Option<Instant>,
}

struct VehicleSamples {
    motor: StaticSoundData,
    cues: [StaticSoundData; 3],
}

impl VehicleSamples {
    fn new() -> Self {
        Self {
            motor: sample(engine_loop()),
            cues: [
                sample(cue_sample(VehicleCue::Enter)),
                sample(cue_sample(VehicleCue::Exit)),
                sample(cue_sample(VehicleCue::Impact)),
            ],
        }
    }
}

impl VehicleAudio {
    pub(crate) fn update(
        &mut self,
        manager: &mut AudioManager<DefaultBackend>,
        frame: VehicleFrame,
        audible: bool,
    ) {
        let events = self.edges.observe(frame.driving, frame.impact);
        if !audible {
            self.suspend();
            return;
        }
        if !frame.driving && !events.exited {
            return;
        }
        // An unavailable car bus must not disable the rest of the FPS mix.
        if self.track.is_none() {
            self.track = manager
                .add_sub_track(TrackBuilder::new().sound_capacity(8))
                .ok();
        }
        let Some(track) = self.track.as_mut() else {
            return;
        };
        let samples = self.samples.get_or_insert_with(VehicleSamples::new);

        if frame.driving {
            let mix = engine_mix(frame.speed, frame.max_speed, frame.throttle);
            if self
                .motor
                .as_ref()
                .is_some_and(|(voice, _)| voice.state() == PlaybackState::Stopped)
            {
                self.motor = None;
            }
            if let Some((voice, previous)) = &mut self.motor {
                // Avoid rewriting tweens for unchanged/near-identical input.
                if (previous.gain - mix.gain).abs() > 0.005
                    || (previous.rate - mix.rate).abs() > 0.012
                {
                    voice.set_volume(gain_to_decibels(mix.gain), fade(95));
                    voice.set_playback_rate(mix.rate, fade(120));
                    *previous = mix;
                }
            } else {
                let settings = StaticSoundSettings::new()
                    .loop_region(..)
                    .playback_rate(mix.rate)
                    .volume(gain_to_decibels(mix.gain))
                    .fade_in_tween(fade(90));
                self.motor = track
                    .play(samples.motor.with_settings(settings))
                    .ok()
                    .map(|voice| (voice, mix));
            }
        } else if let Some((mut voice, _)) = self.motor.take() {
            voice.stop(fade(85));
        }

        if events.entered {
            play_cue(track, &samples.cues[0], &mut self.cues[0]);
        }
        if events.exited {
            play_cue(track, &samples.cues[1], &mut self.cues[1]);
        }
        if events.impact
            && self
                .last_impact
                .map_or(true, |at| at.elapsed() >= IMPACT_COOLDOWN)
        {
            play_cue(track, &samples.cues[2], &mut self.cues[2]);
            self.last_impact = Some(Instant::now());
        }
    }

    pub(crate) fn reset(&mut self) {
        self.suspend();
        self.edges = VehicleEdges::default();
        self.last_impact = None;
    }

    pub(crate) fn suspend(&mut self) {
        if let Some((mut voice, _)) = self.motor.take() {
            voice.stop(fade(0));
        }
        for cue in &mut self.cues {
            if let Some(mut voice) = cue.take() {
                voice.stop(fade(0));
            }
        }
        // Retain edge state so resume/unmute does not replay the door sound.
    }
}

fn sample(samples: Vec<f32>) -> StaticSoundData {
    StaticSoundData {
        sample_rate: VEHICLE_SAMPLE_RATE,
        frames: samples.into_iter().map(Frame::from_mono).collect(),
        settings: StaticSoundSettings::new(),
        slice: None,
    }
}

fn fade(milliseconds: u64) -> Tween {
    Tween {
        duration: Duration::from_millis(milliseconds),
        ..Tween::default()
    }
}

fn play_cue(
    track: &mut TrackHandle,
    sample: &StaticSoundData,
    voice: &mut Option<StaticSoundHandle>,
) {
    if let Some(mut old) = voice.take() {
        old.stop(fade(20));
    }
    *voice = track.play(sample.volume(gain_to_decibels(0.52))).ok();
}
