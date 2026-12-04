//! Pitch-independent performance analysis. Peak buckets keep opposing stereo
//! channels from cancelling and prevent individual waveform zero crossings
//! from repeatedly opening the gate.
#[derive(Default)]
pub struct Performance {
    peak: f32,
    fast: f32,
    slow: f32,
    detected: bool,
    hold: f32,
    pub strength: f32,
    pub releasing: bool,
}
impl Performance {
    pub fn observe(&mut self, left: f32, right: f32) {
        self.peak = self.peak.max(left.abs()).max(right.abs()).min(2.);
    }

    pub fn update(&mut self, dt: f32, p: &[f32]) {
        let fast_decay = (-dt / 0.022).exp();
        self.fast = self.peak.max(self.fast * fast_decay);
        self.peak = 0.;
        let threshold = 0.12 * 0.0125_f32.powf(p[4] * 0.01);
        self.detected = self.fast > threshold * if self.detected { 0.64 } else { 1. };
        // A sharp rise above a slower local baseline accentuates a pluck.
        let transient = ((self.fast - 1.20 * self.slow) / (self.fast + threshold)).clamp(0., 1.);
        self.slow += (1. - (-dt / 0.055).exp()) * (self.fast - self.slow);
        if self.detected {
            self.hold = p[7] * 0.001;
            let amplitude = (self.fast / 0.25).clamp(0., 1.).sqrt();
            let dynamic_gain = 1. - p[6] * 0.01 * (1. - amplitude);
            let sustain = 0.09 + 0.91 * p[1] * 0.01;
            let target = (dynamic_gain * (sustain + 0.9 * transient * p[5] * 0.01)).min(1.);
            let time = if target > self.strength {
                p[0] * 0.001 / 2.303
            } else {
                0.038
            };
            self.strength += (1. - (-dt / time).exp()) * (target - self.strength);
        } else {
            self.hold = (self.hold - dt).max(0.);
        }
        self.releasing = !self.detected && self.hold == 0.;
        if self.releasing {
            self.strength *= (-4.605 * dt / (p[2] * 0.001)).exp();
        }
        if self.strength < 1e-8 {
            self.strength = 0.;
        }
        if self.fast < 1e-12 {
            self.fast = 0.;
        }
        if self.slow < 1e-12 {
            self.slow = 0.;
        }
    }
}
