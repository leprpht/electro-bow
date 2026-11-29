//! Pre-swell evidence retained independently of injected A3 decisions.
use super::prepared::Prepared;
#[derive(Default, Clone, Copy)]
struct Peak {
    sample: f64,
    tick: u64,
}
#[derive(Default)]
pub struct Levels {
    power: [f64; 4],
    peaks: [Peak; 11],
    bucket: usize,
    amplitudes: [f64; 7],
    hop: usize,
}
impl Levels {
    pub fn push(&mut self, p: &Prepared, age: u64, x: f64, hp: f64, bands: [f64; 2]) {
        let alpha = [p.rms_alpha, p.slow_alpha, p.bright_alpha, p.bright_alpha];
        for ((energy, a), v) in self
            .power
            .iter_mut()
            .zip(alpha)
            .zip([hp, hp, bands[0], bands[1]])
        {
            *energy += a * (v * v - *energy);
        }
        if age > 0 && age.is_multiple_of(p.bucket_ticks) {
            self.bucket = (self.bucket + 1) % 11;
            self.peaks[self.bucket] = Peak::default();
        }
        if x.abs() > self.peaks[self.bucket].sample.abs() {
            self.peaks[self.bucket] = Peak {
                sample: x,
                tick: age,
            };
        }
        if (age + 1).is_multiple_of(p.a2_hop as u64) {
            self.amplitudes[self.hop] = self.power[0].max(0.).sqrt();
            self.hop = (self.hop + 1) % 7;
        }
    }
    pub(crate) fn fast(&self) -> f64 {
        self.power[0].max(0.).sqrt()
    }
    pub(crate) fn slow(&self) -> f64 {
        self.power[1].max(0.).sqrt()
    }
    pub(crate) fn brightness(&self) -> f64 {
        self.power[3] / (self.power[2] + self.power[3] + 1e-12)
    }
    pub(crate) fn amplitude_ago(&self, hops: usize) -> f64 {
        self.amplitudes[(self.hop + 6 - hops) % 7]
    }
    pub fn signed_peak(&self) -> f64 {
        let mut best = Peak::default();
        for &peak in &self.peaks {
            if peak.sample.abs() > best.sample.abs()
                || (peak.sample.abs() == best.sample.abs() && peak.tick < best.tick)
            {
                best = peak;
            }
        }
        best.sample
    }
}
