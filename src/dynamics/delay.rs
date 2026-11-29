//! The lookahead: the audio is delayed so the gain reduction can start before a peak arrives.

/// A delay line of up to a fixed number of samples, allocated up front.
#[derive(Debug, Clone)]
pub struct Delay {
    buffer: Box<[f32]>,
    write: usize,
    delay: usize,
}

impl Delay {
    pub fn new(max_delay: usize) -> Self {
        Self { buffer: vec![0.0; max_delay + 1].into_boxed_slice(), write: 0, delay: 0 }
    }

    /// The delay in samples, capped at the length it was made for.
    pub fn set_delay(&mut self, samples: usize) {
        self.delay = samples.min(self.buffer.len() - 1);
    }

    pub fn delay(&self) -> usize {
        self.delay
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Writes a sample and returns the one from `delay` samples ago.
    pub fn process(&mut self, x: f32) -> f32 {
        let len = self.buffer.len();
        self.buffer[self.write] = x;
        let read = (self.write + len - self.delay) % len;
        self.write = (self.write + 1) % len;
        self.buffer[read]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_by_the_set_number_of_samples() {
        for d in [0, 1, 7, 480] {
            let mut delay = Delay::new(480);
            delay.set_delay(d);
            let out: Vec<f32> = (0..600).map(|i| delay.process(if i == 3 { 1.0 } else { 0.0 })).collect();
            assert_eq!(out.iter().position(|&y| y == 1.0), Some(3 + d));
        }
        let mut delay = Delay::new(10);
        delay.set_delay(50);
        assert_eq!(delay.delay(), 10);
    }
}
