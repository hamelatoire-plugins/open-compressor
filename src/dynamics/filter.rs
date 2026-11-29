//! The sidechain high-pass filter, so the bass doesn't drive the gain reduction.

use std::f32::consts::{FRAC_1_SQRT_2, TAU};

/// A second-order Butterworth high-pass filter (the RBJ cookbook biquad, Q = 1/√2), 12 dB per
/// octave below its cutoff and -3 dB at it.
#[derive(Debug, Clone, Default)]
pub struct HighPass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl HighPass {
    pub fn new(cutoff_hz: f32, sample_rate: f32) -> Self {
        let mut filter = Self::default();
        filter.set_cutoff(cutoff_hz, sample_rate);
        filter
    }

    /// Moves the cutoff and keeps the filter's state, so it can change while playing.
    pub fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate: f32) {
        let w = TAU * cutoff_hz.clamp(1.0, sample_rate * 0.45) / sample_rate;
        let alpha = w.sin() / (2.0 * FRAC_1_SQRT_2);
        let cos = w.cos();
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 + cos) / 2.0 / a0;
        self.b1 = -(1.0 + cos) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cos / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process(&mut self, x: f32) -> f32 {
        // Transposed direct form II.
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamics::gain_to_db;

    fn gain_at(hz: f32) -> f32 {
        let rate = 48_000.0;
        let mut filter = HighPass::new(100.0, rate);
        let mut peak: f32 = 0.0;
        for i in 0..96_000 {
            let y = filter.process((TAU * hz * i as f32 / rate).sin());
            if i > 48_000 {
                peak = peak.max(y.abs());
            }
        }
        gain_to_db(peak)
    }

    #[test]
    fn high_pass_response() {
        assert!((gain_at(100.0) + 3.01).abs() < 0.1, "cutoff {}", gain_at(100.0));
        assert!((gain_at(10.0) + 40.0).abs() < 0.5, "decade below {}", gain_at(10.0));
        assert!(gain_at(2_000.0).abs() < 0.05, "passband {}", gain_at(2_000.0));
    }
}
