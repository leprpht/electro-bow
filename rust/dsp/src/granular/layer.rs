//! Each slot has a private scheduler, seed, pool and admission envelope.
use super::sample::{Band, Sample, select_filter};

pub const CAPACITY: usize = 48;
#[derive(Clone, Copy, Default)]
struct Grain {
    position: f64,
    age: u32,
    duration: u32,
    inv_duration: f32,
    amplitude: f32,
    tail_gain: f32,
    in_tail: bool,
}
pub struct Layer {
    pub sample: Option<Box<Sample>>,
    grains: [Grain; CAPACITY],
    count: usize,
    seed: u32,
    pub intensity: f32,
    phase: f32,
    event_jitter: f32,
    extra_credit: f32,
    extras: u8,
    next_extra: f32,
    extra_step: f32,
    drift_phase: f64,
    step: f64,
    filter: Option<&'static Band>,
    last: [f32; 2],
    residual: [f32; 2],
    fade: f32,
    fade_step: f32,
    level: f32,
    level_target: f32,
    level_step: f32,
    tail_decay: f32,
    cadence: f32,
    origin: f32,
    releasing: bool,
    #[cfg(test)]
    pub(crate) admissions: u64,
}
impl Layer {
    pub fn new(seed: u32) -> Self {
        Self {
            sample: None,
            grains: [Grain::default(); CAPACITY],
            count: 0,
            seed,
            intensity: 0.,
            phase: 1.,
            event_jitter: 1.,
            extra_credit: 0.,
            extras: 0,
            next_extra: 0.,
            extra_step: 0.,
            drift_phase: 0.,
            step: 1.,
            filter: None,
            last: [0.; 2],
            residual: [0.; 2],
            fade: 0.,
            fade_step: 0.,
            level: 0.,
            level_target: 0.,
            level_step: 0.,
            tail_decay: 1.,
            cadence: 0.,
            origin: 0.,
            releasing: true,
            #[cfg(test)]
            admissions: 0,
        }
    }

    /// The caller takes the old box out before returning it to a worker.
    pub fn changed_source(&mut self, rate: f64, filters: &'static [Band]) {
        self.residual = self.last;
        self.fade = 1.;
        self.fade_step = (1. / (rate * 0.006)) as f32;
        self.count = 0;
        self.phase = 1.;
        self.extras = 0;
        self.extra_credit = 0.;
        self.step = self.sample.as_ref().map_or(1., |s| s.rate / rate);
        self.filter = select_filter(filters, self.step);
    }

    pub fn reset(&mut self, rate: f64, filters: &'static [Band]) {
        self.changed_source(rate, filters);
        self.last = [0.; 2];
        self.residual = [0.; 2];
        self.fade = 0.;
        self.intensity = 0.;
        self.drift_phase = 0.;
        self.event_jitter = 1.;
    }

    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16777216.
    }

    pub fn region(&self, p: &[f32]) -> f32 {
        (p[2] * 0.01 + self.drift_offset(p)).clamp(0., 1.)
    }
    fn drift_offset(&self, p: &[f32]) -> f32 {
        self.drift_phase.sin() as f32 * p[3] * 0.0015
    }
    pub fn update(
        &mut self,
        dt: f32,
        rate: f32,
        performance: (f32, bool),
        frozen: Option<(f32, f32)>,
        global: &[f32],
        slot: &[f32],
    ) {
        let releasing = frozen.is_none() && performance.1;
        if releasing && !self.releasing {
            for g in &mut self.grains[..self.count] {
                g.in_tail = true;
            }
        }
        self.releasing = releasing;
        // Individual Release scales the global time over ±2 octaves.
        if let Some((strength, _)) = frozen {
            self.intensity += (strength - self.intensity) * (1. - (-dt / 0.018).exp());
        } else if releasing {
            let time = global[2] * 0.001 * (2_f32).powf(slot[6] * 0.04 - 2.);
            self.intensity *= (-4.605 * dt / time).exp();
        } else {
            self.intensity = performance.0;
        }
        if self.intensity < 1e-8 {
            self.intensity = 0.;
        }
        self.cadence = slot[1] * self.intensity / rate;
        self.level_target = slot[7] * 0.01;
        self.level_step = (self.level_target - self.level) / (dt * rate).round().max(1.);
        self.tail_decay = (-4.605 / (global[3] * 0.001 * rate)).exp();
        // Drift is measured in wall time, independent of cadence. Freeze holds
        // the region; Texture still varies starts locally around that anchor.
        self.origin = if let Some((_, origin)) = frozen {
            origin
        } else {
            self.drift_phase += f64::from(dt * (0.012 + slot[3] * 0.0017)) * std::f64::consts::TAU;
            if self.drift_phase >= std::f64::consts::TAU {
                self.drift_phase -= std::f64::consts::TAU;
            }
            self.region(slot)
        };
    }

    fn launch(&mut self, rate: f32, slot: &[f32]) {
        if self.count == CAPACITY {
            return;
        } // Decline arrivals; never steal a sounding grain.
        let jitter = 2. * self.random() - 1.;
        let amp_random = self.random();
        let sample = self
            .sample
            .as_ref()
            .expect("scheduler only runs with a sample");
        let texture = slot[5] * 0.01;
        let duration = (slot[0] * 0.001 * rate).round();
        // For short material end the window at EOF; tiny impulses get a
        // three-frame window with an endpoint hold, never a hidden speed change.
        let duration = duration
            .min((sample.frames as f64 / self.step).floor() as f32)
            .max(3.) as u32;
        let span = ((f64::from(duration) - 1.) * self.step).min((sample.frames - 1) as f64);
        let max_start = (sample.frames - 1) as f64 - span;
        let center = f64::from(self.origin) * (sample.frames - 1) as f64;
        let scatter = f64::from(texture * jitter) * sample.rate * 0.085;
        let position = (center + scatter - span * 0.5).clamp(0., max_start).floor();
        self.grains[self.count] = Grain {
            position,
            age: 0,
            duration,
            inv_duration: 1. / (duration - 1) as f32,
            amplitude: (0.32 + 0.68 * self.intensity.sqrt()) * (1. - texture * 0.32 * amp_random),
            tail_gain: 1.,
            in_tail: self.releasing,
        };
        self.count += 1;
        #[cfg(test)]
        {
            self.admissions += 1;
        }
    }

    pub fn render(&mut self, rate: f32, slot: &[f32]) -> [f32; 2] {
        if self.sample.is_some() && self.intensity > 0.002 {
            // Density controls the base events. Overlap adds up to two evenly
            // staggered companions within that interval, without moving the base clock.
            if self.phase >= 1. {
                self.phase -= 1.;
                self.launch(rate, slot);
                self.event_jitter = 1. + (self.random() - 0.5) * slot[5] * 0.006;
                self.extra_credit += slot[4] * 0.02;
                self.extras = self.extra_credit.floor() as u8;
                self.extra_credit -= f32::from(self.extras);
                self.extra_step = 1. / (f32::from(self.extras) + 1.);
                self.next_extra = self.extra_step;
            } else if self.extras != 0 && self.phase >= self.next_extra {
                self.launch(rate, slot);
                self.extras -= 1;
                self.next_extra += self.extra_step;
            }
            self.phase += self.cadence * self.event_jitter;
        } else {
            self.phase = 1.;
            self.extras = 0;
        }
        let mut wet = [0.; 2];
        let mut weights = 0.;
        if let Some(sample) = &self.sample {
            let mut i = 0;
            while i < self.count {
                let g = &mut self.grains[i];
                let t = g.age as f32 * g.inv_duration;
                let arch = 4. * t * (1. - t);
                let window = arch * arch; // zero value and zero slope at both ends
                let weight = window * g.tail_gain;
                let frame = sample.read(g.position, self.filter);
                for ch in 0..2 {
                    wet[ch] += frame[ch] * weight * g.amplitude;
                }
                weights += weight;
                g.age += 1;
                g.position += self.step;
                if g.in_tail {
                    g.tail_gain *= self.tail_decay;
                }
                if g.age == g.duration || g.tail_gain < 1e-6 {
                    self.count -= 1;
                    self.grains.swap(i, self.count);
                } else {
                    i += 1;
                }
            }
        }
        // Interpolate gain between control ticks to eliminate millisecond stair steps.
        self.level = if self.level_step >= 0. {
            (self.level + self.level_step).min(self.level_target)
        } else {
            (self.level + self.level_step).max(self.level_target)
        };
        let gain = 0.56 * self.level / (1. + 0.65 * weights);
        let blend = self.fade * self.fade * (3. - 2. * self.fade);
        for (ch, s) in wet.iter_mut().enumerate() {
            *s = *s * gain * (1. - blend) + self.residual[ch] * blend;
        }
        self.fade = (self.fade - self.fade_step).max(0.);
        self.last = wet;
        wet
    }
}
#[cfg(test)]
impl Layer {
    pub fn active(&self) -> usize {
        self.count
    }
}
