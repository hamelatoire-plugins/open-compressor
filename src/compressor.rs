//! The compressor: the blocks in [`crate::dynamics`] wired together for up to two channels.

use crate::dynamics::delay::Delay;
use crate::dynamics::detector::{self, Detection, LevelDetector};
use crate::dynamics::envelope::Ballistics;
use crate::dynamics::filter::HighPass;
use crate::dynamics::gain_computer::GainComputer;
use crate::dynamics::{db_to_gain, FLOOR_DB};

pub const MAX_CHANNELS: usize = 2;
/// The longest lookahead, and so the most latency the compressor adds.
pub const MAX_LOOKAHEAD_MS: f32 = 10.0;

/// Everything the knobs set. Cheap to build every sample: the compressor only recomputes
/// coefficients when a value changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub curve: GainComputer,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub auto_release: bool,
    pub detection: Detection,
    pub makeup_db: f32,
    pub auto_makeup: bool,
    /// The compressed sound over the dry one, 0 to 1.
    pub mix: f32,
    /// Stereo link, 0 to 1 (see [`detector::link`]).
    pub link: f32,
    /// The sidechain high-pass filter's cutoff, or `None` for no filter.
    pub sidechain_hpf_hz: Option<f32>,
    /// Output the (filtered) sidechain instead, to hear what drives the compressor.
    pub listen: bool,
    pub lookahead_ms: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            curve: GainComputer { threshold_db: -18.0, ratio: 4.0, knee_db: 6.0 },
            attack_ms: 10.0,
            release_ms: 150.0,
            auto_release: false,
            detection: Detection::Peak,
            makeup_db: 0.0,
            auto_makeup: false,
            mix: 1.0,
            link: 1.0,
            sidechain_hpf_hz: None,
            listen: false,
            lookahead_ms: 0.0,
        }
    }
}

impl Settings {
    /// The makeup gain in dB, with auto makeup worked out from the curve.
    pub fn makeup(&self) -> f32 {
        if self.auto_makeup {
            auto_makeup_db(&self.curve)
        } else {
            self.makeup_db
        }
    }
}

/// Auto makeup: half the gain reduction the curve applies to a full-scale (0 dBFS) input. That
/// brings the loud parts back up most of the way without pushing the quiet ones much past where
/// they started (ADR 0005).
pub fn auto_makeup_db(curve: &GainComputer) -> f32 {
    -0.5 * curve.gain_reduction(0.0)
}

/// The lookahead in whole samples.
pub fn lookahead_samples(lookahead_ms: f32, sample_rate: f32) -> usize {
    (lookahead_ms.clamp(0.0, MAX_LOOKAHEAD_MS) * 0.001 * sample_rate).round() as usize
}

/// What one sample did, for the meters.
#[derive(Debug, Clone, Copy, Default)]
pub struct Frame {
    /// The detector's level after linking, the loudest channel's, in dB.
    pub level_db: f32,
    /// The deepest gain reduction across the channels, in dB (zero or negative).
    pub gain_reduction_db: f32,
}

pub struct Compressor {
    sample_rate: f32,
    settings: Settings,
    detectors: [LevelDetector; MAX_CHANNELS],
    filters: [HighPass; MAX_CHANNELS],
    envelopes: [Ballistics; MAX_CHANNELS],
    delays: [Delay; MAX_CHANNELS],
}

impl Compressor {
    pub fn new(sample_rate: f32) -> Self {
        let max_delay = lookahead_samples(MAX_LOOKAHEAD_MS, sample_rate);
        let settings = Settings::default();
        let mut compressor = Self {
            sample_rate,
            settings,
            detectors: std::array::from_fn(|_| LevelDetector::new(sample_rate)),
            filters: std::array::from_fn(|_| HighPass::new(100.0, sample_rate)),
            envelopes: std::array::from_fn(|_| Ballistics::new(sample_rate)),
            delays: std::array::from_fn(|_| Delay::new(max_delay)),
        };
        compressor.apply(&settings);
        compressor
    }

    fn apply(&mut self, s: &Settings) {
        for c in 0..MAX_CHANNELS {
            self.detectors[c].set_mode(s.detection);
            self.envelopes[c].set_times(s.attack_ms, s.release_ms, s.auto_release);
            if let Some(hz) = s.sidechain_hpf_hz {
                self.filters[c].set_cutoff(hz, self.sample_rate);
            }
            self.delays[c].set_delay(lookahead_samples(s.lookahead_ms, self.sample_rate));
        }
        self.settings = *s;
    }

    /// Takes new settings. Only does work when something changed.
    pub fn set(&mut self, settings: &Settings) {
        if *settings != self.settings {
            let s = *settings;
            self.apply(&s);
        }
    }

    /// The latency the lookahead adds, in samples. The host has to be told whenever it changes.
    pub fn latency(&self) -> usize {
        self.delays[0].delay()
    }

    pub fn reset(&mut self) {
        for c in 0..MAX_CHANNELS {
            self.detectors[c].reset();
            self.filters[c].reset();
            self.envelopes[c].reset();
            self.delays[c].reset();
        }
    }

    /// Processes one sample of each channel. `sidechain` drives the gain reduction: the input
    /// itself, or the external sidechain. Each output channel uses the sidechain channel with
    /// the same index, or the last one if the sidechain has fewer.
    pub fn process(&mut self, input: &[f32], sidechain: &[f32], output: &mut [f32]) -> Frame {
        let channels = input.len().min(output.len()).min(MAX_CHANNELS);
        let s = self.settings;

        let mut keyed = [0.0; MAX_CHANNELS];
        let mut levels = [FLOOR_DB; MAX_CHANNELS];
        for c in 0..channels {
            let x = sidechain.get(c).or(sidechain.last()).copied().unwrap_or(0.0);
            keyed[c] = match s.sidechain_hpf_hz {
                Some(_) => self.filters[c].process(x),
                None => x,
            };
            levels[c] = self.detectors[c].process(keyed[c]);
        }
        detector::link(&mut levels[..channels], s.link);

        let makeup = db_to_gain(s.makeup());
        let mut frame = Frame { level_db: FLOOR_DB, gain_reduction_db: 0.0 };
        for c in 0..channels {
            let target = s.curve.gain_reduction(levels[c]);
            let reduction = self.envelopes[c].process(target);
            let dry = self.delays[c].process(input[c]);
            let wet = dry * db_to_gain(reduction) * makeup;
            output[c] = if s.listen { keyed[c] } else { dry + (wet - dry) * s.mix };
            frame.level_db = frame.level_db.max(levels[c]);
            frame.gain_reduction_db = frame.gain_reduction_db.min(reduction);
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamics::gain_to_db;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    fn sine(amplitude: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| amplitude * (TAU * 1_000.0 * i as f32 / RATE).sin()).collect()
    }

    fn run(compressor: &mut Compressor, input: &[f32]) -> Vec<f32> {
        input
            .iter()
            .map(|&x| {
                let mut out = [0.0];
                compressor.process(&[x], &[x], &mut out);
                out[0]
            })
            .collect()
    }

    fn peak_db(samples: &[f32]) -> f32 {
        gain_to_db(samples.iter().fold(0.0f32, |m, x| m.max(x.abs())))
    }

    #[test]
    fn steady_tone_settles_on_the_static_curve() {
        let mut comp = Compressor::new(RATE);
        let settings = Settings {
            curve: GainComputer { threshold_db: -20.0, ratio: 4.0, knee_db: 0.0 },
            attack_ms: 1.0,
            release_ms: 1_000.0,
            ..Settings::default()
        };
        comp.set(&settings);
        // -6 dB in: 14 dB over, so the curve wants -16.5 dB out. The long release keeps the
        // gain steady between the sine's peaks.
        let out = run(&mut comp, &sine(0.5, 48_000));
        let level = peak_db(&out[40_000..]);
        assert!((level + 16.5).abs() < 0.3, "{level}");
    }

    #[test]
    fn below_threshold_passes_unchanged() {
        let mut comp = Compressor::new(RATE);
        comp.set(&Settings { curve: GainComputer { threshold_db: -10.0, ratio: 8.0, knee_db: 0.0 }, ..Settings::default() });
        let input = sine(0.1, 4_800);
        assert_eq!(run(&mut comp, &input), input);
    }

    #[test]
    fn lookahead_sets_the_latency_and_delays_dry_and_wet_alike() {
        for (ms, rate) in [(0.0, 48_000.0), (1.5, 48_000.0), (5.0, 44_100.0), (10.0, 96_000.0), (50.0, 48_000.0)] {
            let mut comp = Compressor::new(rate);
            let settings = Settings { lookahead_ms: ms, mix: 0.5, ..Settings::default() };
            comp.set(&settings);
            let expected = (ms.min(MAX_LOOKAHEAD_MS) * rate / 1000.0).round() as usize;
            assert_eq!(comp.latency(), expected, "{ms} ms at {rate} Hz");
            assert_eq!(lookahead_samples(ms, rate), expected);

            // A quiet click comes out exactly `latency` samples later, at the same level.
            let mut input = vec![0.0; expected + 100];
            input[10] = 0.01;
            let out = run(&mut comp, &input);
            let at = out.iter().position(|&y| y != 0.0);
            assert_eq!(at, Some(10 + expected));
            assert!((out[10 + expected] - 0.01).abs() < 1e-7);
        }
    }

    #[test]
    fn lookahead_catches_the_start_of_a_burst() {
        let settings = Settings {
            curve: GainComputer { threshold_db: -20.0, ratio: f32::INFINITY, knee_db: 0.0 },
            attack_ms: 1.0,
            ..Settings::default()
        };
        let mut input = vec![0.0; 4_800];
        input.extend(sine(1.0, 4_800));
        let overshoot = |lookahead_ms: f32| {
            let mut comp = Compressor::new(RATE);
            comp.set(&Settings { lookahead_ms, ..settings });
            let latency = comp.latency();
            let out = run(&mut comp, &input);
            // The first 2 ms of the burst, wherever the latency put it.
            peak_db(&out[4_800 + latency..4_800 + latency + 96])
        };
        let without = overshoot(0.0);
        let with = overshoot(5.0);
        assert!(with < without - 6.0, "without {without}, with {with}");
    }

    #[test]
    fn auto_makeup_is_half_the_reduction_at_full_scale() {
        let curve = GainComputer { threshold_db: -18.0, ratio: 4.0, knee_db: 0.0 };
        assert!((auto_makeup_db(&curve) - 6.75).abs() < 1e-5);
        let settings = Settings { curve, auto_makeup: true, makeup_db: -3.0, ..Settings::default() };
        assert!((settings.makeup() - 6.75).abs() < 1e-5);
    }

    #[test]
    fn mix_blends_dry_and_compressed() {
        let settings = Settings {
            curve: GainComputer { threshold_db: -40.0, ratio: f32::INFINITY, knee_db: 0.0 },
            attack_ms: 0.0,
            release_ms: 1_000.0,
            ..Settings::default()
        };
        let input = sine(1.0, 9_600);
        let level = |mix: f32| {
            let mut comp = Compressor::new(RATE);
            comp.set(&Settings { mix, ..settings });
            peak_db(&run(&mut comp, &input)[4_800..])
        };
        assert!(level(0.0).abs() < 0.01);
        assert!((level(1.0) + 40.0).abs() < 0.5, "{}", level(1.0));
        // Half dry: a little more than -6 dB, since the wet half adds a bit.
        assert!((level(0.5) + 5.94).abs() < 0.1, "{}", level(0.5));
    }

    #[test]
    fn stereo_link_shares_the_gain_reduction() {
        let settings = Settings {
            curve: GainComputer { threshold_db: -20.0, ratio: f32::INFINITY, knee_db: 0.0 },
            attack_ms: 0.0,
            release_ms: 1_000.0,
            ..Settings::default()
        };
        let quiet_side_level = |link: f32| {
            let mut comp = Compressor::new(RATE);
            comp.set(&Settings { link, ..settings });
            let (loud, quiet) = (sine(1.0, 4_800), sine(0.01, 4_800));
            let mut out = Vec::new();
            for i in 0..4_800 {
                let mut o = [0.0; 2];
                comp.process(&[loud[i], quiet[i]], &[loud[i], quiet[i]], &mut o);
                out.push(o[1]);
            }
            peak_db(&out[2_400..])
        };
        // Unlinked, the quiet channel is under the threshold and untouched.
        assert!((quiet_side_level(0.0) + 40.0).abs() < 0.01);
        // Linked, it's turned down by the loud channel's 20 dB.
        assert!((quiet_side_level(1.0) + 60.0).abs() < 0.5, "{}", quiet_side_level(1.0));
    }

    #[test]
    fn external_sidechain_drives_the_gain_reduction() {
        let mut comp = Compressor::new(RATE);
        comp.set(&Settings {
            curve: GainComputer { threshold_db: -20.0, ratio: f32::INFINITY, knee_db: 0.0 },
            attack_ms: 0.0,
            release_ms: 1_000.0,
            ..Settings::default()
        });
        let (quiet, key) = (sine(0.05, 4_800), sine(1.0, 4_800));
        let mut out = Vec::new();
        for i in 0..4_800 {
            let mut o = [0.0];
            comp.process(&[quiet[i]], &[key[i]], &mut o);
            out.push(o[0]);
        }
        // The key is 20 dB over, so the quiet input loses 20 dB.
        assert!((peak_db(&out[2_400..]) - (gain_to_db(0.05) - 20.0)).abs() < 0.5);
    }

    #[test]
    fn sidechain_filter_ignores_the_bass() {
        let settings = Settings {
            curve: GainComputer { threshold_db: -20.0, ratio: f32::INFINITY, knee_db: 0.0 },
            attack_ms: 0.0,
            release_ms: 1_000.0,
            ..Settings::default()
        };
        let bass: Vec<f32> = (0..48_000).map(|i| 0.5 * (TAU * 30.0 * i as f32 / RATE).sin()).collect();
        let reduction = |hpf: Option<f32>| {
            let mut comp = Compressor::new(RATE);
            comp.set(&Settings { sidechain_hpf_hz: hpf, ..settings });
            bass.iter().map(|&x| comp.process(&[x], &[x], &mut [0.0]).gain_reduction_db).last().unwrap()
        };
        assert!(reduction(None) < -10.0);
        // 30 Hz is nearly two octaves under a 120 Hz filter: about 24 dB down, so ~2 dB over.
        assert!(reduction(Some(120.0)) > -3.0, "{}", reduction(Some(120.0)));
    }

    #[test]
    fn processing_never_allocates() {
        let mut comp = Compressor::new(96_000.0);
        let input = sine(1.0, 20_000);
        nice_assert_no_alloc::assert_no_alloc(|| {
            for (i, &x) in input.iter().enumerate() {
                let settings = Settings {
                    lookahead_ms: (i / 1_000) as f32 * 0.5,
                    auto_release: i % 3 == 0,
                    detection: if i % 2 == 0 { Detection::Peak } else { Detection::Rms },
                    sidechain_hpf_hz: Some(80.0 + (i % 100) as f32),
                    ..Settings::default()
                };
                comp.set(&settings);
                let mut out = [0.0; 2];
                comp.process(&[x, -x], &[x, -x], &mut out);
            }
        });
    }
}
