//! Amplitude measurements are taken before the swell. No energy estimate is fed
//! back from the output, so a quiet shaped onset cannot earn sustain gain.
#[derive(Clone, Copy, Default)]
pub(super) struct Envelope {
    peak: f64,
    pub level: f64,
    bowed: f64,
    recent: f64,
    reference: f64,
    lift: f64,
}

pub(super) struct Ballistics {
    peak_decay: f64,
    level_step: f64,
    recent_decay: f64,
    reference_decay: f64,
    lift_step: f64,
    withdraw_step: f64,
}

impl Ballistics {
    pub fn new(rate: f64) -> Self {
        let decay = |seconds: f64| (-1.0 / (rate * seconds)).exp();
        Self {
            peak_decay: decay(0.018),
            level_step: 1.0 - decay(0.005),
            recent_decay: decay(0.120),
            reference_decay: decay(0.90),
            lift_step: 1.0 - decay(0.035),
            withdraw_step: 1.0 - decay(0.012),
        }
    }
}

impl Envelope {
    /// Returns shaped amplitude and compensated amplitude of this same sample.
    #[inline]
    pub fn apply(&mut self, x: f64, swell_step: f64, c: &Ballistics) -> (f64, f64) {
        self.peak = x.abs().max(self.peak * c.peak_decay);
        self.level += c.level_step * (self.peak - self.level);
        if self.level < 1e-24 && self.peak < 1e-24 {
            *self = Self::default();
            return (x, x);
        }

        let follow = if self.level < self.bowed {
            swell_step.max(1.0 - c.peak_decay)
        } else {
            swell_step
        };
        self.bowed += follow * (self.level - self.bowed);
        let shaped = x * (1.10 * self.bowed / self.level.max(1e-30)).min(1.0);

        // A sustained crest never earns makeup. The reference follows a mute
        // down once it is more than the maximum useful gain above the input.
        // A slower crest follower and a 1.20:1 knee leave ordinary beating
        // alone. The fast peak still withdraws stale makeup on a repick.
        self.recent = self.level.max(self.recent * c.recent_decay);
        self.reference = self
            .recent
            .max(self.reference * c.reference_decay)
            .min(6.0 * self.peak);
        let confidence = ((self.level - 0.0004) / 0.003).clamp(0.0, 1.0);
        let desired = (self.reference / self.recent.max(0.0004) - 1.20).clamp(0.0, 4.0)
            * confidence
            * confidence
            * (3.0 - 2.0 * confidence);
        let step = if desired < self.lift {
            c.withdraw_step
        } else {
            c.lift_step
        };
        self.lift += step * (desired - self.lift);
        // Protect a fresh crest immediately, before the smoothed level catches up.
        let headroom = (self.reference / self.peak.max(0.0004) - 1.0).max(0.0);
        (shaped, shaped * (1.0 + self.lift.min(headroom)))
    }
}
