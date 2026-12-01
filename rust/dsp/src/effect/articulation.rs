//! Pre-swell crest analysis. Short causal peak buckets amortize the four-band
//! comparisons. Audio flows immediately, including while a bucket fills.
#[derive(Clone, Copy, Default)]
pub(super) struct Articulation {
    peaks: [f64; 4],
    previous_crests: [f64; 4],
    crests: [f64; 4],
    crest_age: usize,
    fast: [f64; 4],
    baseline: [f64; 4],
    strength: [f64; 4],
    count: usize,
    pick_lowpass: [f64; 2],
    pick_peak: f64,
    pick_crest: f64,
    pick_baseline: f64,
}

pub(super) struct Timing {
    bucket: usize,
    crest_buckets: usize,
    fast_rise: [f64; 4],
    crest_decay: [f64; 4],
    baseline_step: f64,
    pick_lowpass_step: f64,
    pub close_step: f64,
}

impl Timing {
    pub fn new(rate: f64) -> Self {
        let bucket = (rate * 0.001).round().max(1.) as usize;
        let dt = bucket as f64 / rate;
        Self {
            bucket,
            crest_buckets: (0.012 / dt).round().max(1.) as usize,
            fast_rise: [0.004, 0.0025, 0.0015, 0.001].map(|s| 1. - (-dt / s).exp()),
            crest_decay: [0.020, 0.014, 0.009, 0.007].map(|s| (-dt / s).exp()),
            baseline_step: 1. - (-dt / 0.045).exp(),
            pick_lowpass_step: 1. - (-std::f64::consts::TAU * (4200. / rate).min(0.35)).exp(),
            close_step: 1. - (-1. / (rate * 0.0012)).exp(),
        }
    }
}

impl Articulation {
    pub fn observe(&mut self, input: [f64; 4], t: &Timing) -> [f64; 4] {
        for (peak, x) in self.peaks.iter_mut().zip(input) {
            *peak = peak.max(x.abs());
        }
        // Sharpen the analysis-only upper residual. Its gentle audio crossover
        // otherwise lets ringing fundamentals mask a much smaller pick scrape.
        let mut detail = input[3];
        for lp in &mut self.pick_lowpass {
            *lp += t.pick_lowpass_step * (detail - *lp);
            detail -= *lp;
        }
        self.pick_peak = self.pick_peak.max(detail.abs());
        self.count += 1;
        if self.count == t.bucket {
            self.count = 0;
            self.update(t);
        }
        self.strength
    }

    fn update(&mut self, t: &Timing) {
        let mut growth = [0.; 4];
        let mut fresh = [0.; 4];
        for b in 0..4 {
            let prev = self.fast[b];
            // The previous and unfinished 12 ms groups span multiple
            // low-E half cycles. A stable harmonic waveform has a stable crest even
            // in the upper residual where the instantaneous samples are spiky.
            self.crests[b] = self.crests[b].max(self.peaks[b]);
            let peak = self.crests[b].max(self.previous_crests[b]);
            self.peaks[b] = 0.;
            // Release through several low-string half cycles. Unlike a raw
            // difference, slope is measured on the smoothed rectified crest.
            let fast = (prev + t.fast_rise[b] * (peak - prev)).max(prev * t.crest_decay[b]);
            self.fast[b] = if fast < 1e-24 { 0. } else { fast };
            let norm = 1. / fast.max(0.001);
            fresh[b] = ((fast - 1.08 * self.baseline[b]) * norm).clamp(0., 1.);
            growth[b] = ((fast - prev) * norm).clamp(0., 1.);
        }

        self.crest_age += 1;
        if self.crest_age == t.crest_buckets {
            self.crest_age = 0;
            self.previous_crests = self.crests;
            self.crests = [0.; 4];
        }

        // A pick usually moves some of the crest into the upper residual.
        // Requiring a change in its share rejects common-mode beating.
        let current = self.fast.iter().sum::<f64>().max(0.002);
        let prior = self.baseline.iter().sum::<f64>().max(0.002);
        let high_share = self.fast[3] / current;
        let change = high_share - self.baseline[3] / prior;
        let pick = ((change - 0.012) * 16.).clamp(0., 1.) * (fresh[3] * 2.5).min(1.);

        let scrape = self.pick_evidence(t);

        for b in 0..4 {
            // The residual can corroborate a small local rise but cannot
            // close the bass gain on its own. New energy remains local.
            let local = (fresh[b] * 4.0).min(1.);
            let share_change = self.fast[b] / current - self.baseline[b] / prior;
            let regional = ((share_change - 0.015) * 12.).clamp(0., 1.);
            let sharp = ((growth[b] - 0.095) * 5.).clamp(0., 1.);
            let confidence = ((self.fast[b] - 0.00055) * 800.).clamp(0., 1.);
            self.strength[b] =
                confidence * local * pick.max(sharp).max(regional * (growth[b] * 30.).min(1.));
            // A pick can damp the old vibration as it excites the new one.
            // Permit a partial response to that local change only when the
            // narrow residual independently confirms fresh high-frequency energy.
            let departure = ((self.fast[b] - self.baseline[b]).abs() / self.baseline[b].max(0.001)
                - 0.045)
                .max(0.);
            let confirmation = (departure * 3.2).min(0.85);
            self.strength[b] = self.strength[b].max(confidence * scrape * confirmation);
            self.baseline[b] += t.baseline_step * (self.fast[b] - self.baseline[b]);
            if self.baseline[b] < 1e-24 {
                self.baseline[b] = 0.;
            }
        }
    }

    fn pick_evidence(&mut self, t: &Timing) -> f64 {
        self.pick_crest = self.pick_peak.max(self.pick_crest * t.crest_decay[1]);
        self.pick_peak = 0.;
        let detail = ((self.pick_crest - 1.5 * self.pick_baseline) / self.pick_crest.max(0.0005))
            .clamp(0., 1.);
        let confidence = ((self.pick_crest - 0.0004) * 1700.).clamp(0., 1.);

        self.pick_baseline += t.baseline_step * (self.pick_crest - self.pick_baseline);
        if self.pick_crest < 1e-24 {
            self.pick_crest = 0.;
        }
        if self.pick_baseline < 1e-24 {
            self.pick_baseline = 0.;
        }

        for lp in &mut self.pick_lowpass {
            if lp.abs() < 1e-24 {
                *lp = 0.;
            }
        }
        confidence * (2.5 * detail).min(1.)
    }
}
