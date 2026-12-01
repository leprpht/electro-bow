//! A shared aperiodic contact coefficient keeps dual-mono and opposite-polarity
//! stereo coherent. Each channel supplies its own audible excitation.
pub(super) struct Texture {
    seed: u32,
    low: [f64; 2],
    step: [f64; 2],
}

impl Texture {
    pub fn new(rate: f64) -> Self {
        Self {
            seed: 1,
            low: [0.; 2],
            step: [1250., 4300.]
                .map(|hz| 1.0 - (-std::f64::consts::TAU * (hz / rate).min(0.45)).exp()),
        }
    }

    pub fn reset(&mut self) {
        self.seed = 1;
        self.low = [0.; 2];
    }

    pub fn coefficient(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        let white = f64::from(self.seed) * (2.0 / f64::from(u32::MAX)) - 1.0;
        for (state, step) in self.low.iter_mut().zip(self.step) {
            *state += step * (white - *state);
        }
        self.low[1] - self.low[0]
    }
}
