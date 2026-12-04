//! Guitar-controlled stereo granular layers. All audio-thread state is bounded.
//! Only worker-owned loading or final engine destruction can reclaim sample data.
mod layer;
mod parameters;
mod performance;
mod sample;

use layer::Layer;
pub use parameters::{COUNT, Descriptor, PARAMETERS, defaults};
use performance::Performance;
pub use sample::Sample;
use sample::{Band, filters};

pub struct Engine {
    rate: f32,
    pub layers: [Layer; 2],
    filters: &'static [Band],
    params: [f32; COUNT],
    target: [f32; COUNT],
    tick: u32,
    until_tick: u32,
    initialized: bool,
    performance: Performance,
    pub frozen: Option<[f32; 3]>,
    pub restored: Option<[f32; 3]>,
    fresh_anchor: bool,
    freeze_knobs: Option<[f32; 2]>,
    wet_limit: f32,
    recovery: f32,
}
impl Engine {
    pub fn new(rate: f64) -> Option<Self> {
        if !(4000.0..=384000.).contains(&rate) {
            return None;
        }
        let mut engine = Self {
            rate: rate as f32,
            layers: [Layer::new(0xcf8e8d73), Layer::new(0x812d7d95)],
            filters: filters(),
            params: defaults(),
            target: defaults(),
            tick: 1,
            until_tick: 0,
            initialized: false,
            performance: Performance::default(),
            frozen: None,
            restored: None,
            fresh_anchor: false,
            freeze_knobs: None,
            wet_limit: 1.,
            recovery: 0.,
        };
        engine.prepare(rate);
        Some(engine)
    }
    pub fn prepare(&mut self, rate: f64) -> bool {
        if !(4000.0..=384000.).contains(&rate) {
            return false;
        }
        self.rate = rate as f32;
        self.tick = (rate * 0.001).round() as u32;
        self.recovery = 1. - (-1. / (self.rate * 0.035)).exp();
        self.reset();
        true
    }
    /// Resets the render clock, active grains, and input analysis while retaining
    /// loaded sources and Freeze context.
    pub fn reset(&mut self) {
        for layer in &mut self.layers {
            layer.reset(f64::from(self.rate), self.filters);
        }
        self.performance = Performance::default();
        self.initialized = false;
        self.freeze_knobs = None;
        self.until_tick = 0;
        self.wet_limit = 1.;
    }
    /// Installs a source in slot 0 or 1 and returns the old source for off-thread
    /// reclamation. The layer fades from its last wet frame without reading the
    /// old sample again.
    pub fn swap(&mut self, index: usize, sample: Option<Box<Sample>>) -> Option<Box<Sample>> {
        let layer = &mut self.layers[index];
        let old = std::mem::replace(&mut layer.sample, sample);
        layer.changed_source(f64::from(self.rate), self.filters);
        old
    }
    /// Accepts a complete control snapshot in descriptor order. A non-finite
    /// value rejects the whole snapshot. Finite values are clamped to their ranges.
    /// The first snapshot after reset applies immediately. Later continuous
    /// controls are smoothed on the control clock.
    pub fn controls(&mut self, values: &[f32; COUNT]) -> bool {
        if !values.iter().all(|v| v.is_finite()) {
            return false;
        }
        for ((target, value), spec) in self.target.iter_mut().zip(values).zip(&PARAMETERS) {
            *target = value.clamp(spec.minimum, spec.maximum);
        }
        if !self.initialized {
            self.params = self.target;
            self.initialized = true;
        }
        true
    }
    /// A recalled state may request Freeze before it has ever been processed.
    /// Its own position controls anchor that texture, even over a frozen preset.
    pub fn clear_freeze(&mut self) {
        self.frozen = None;
        self.restored = None;
        self.fresh_anchor = true;
        self.freeze_knobs = None;
        self.until_tick = 0;
    }
    fn control_tick(&mut self) {
        let dt = self.tick as f32 / self.rate;
        let smoothing = 1. - (-dt / 0.009).exp();
        for (value, target) in self.params.iter_mut().zip(self.target) {
            let delta = target - *value;
            if delta.abs() < 1e-4 {
                *value = target;
            } else {
                *value += smoothing * delta;
            }
        }
        let p = &self.params;
        self.performance.update(dt, p);
        if self.target[8] >= 0.5 {
            if let Some(ctx) = self.restored.take() {
                self.frozen = Some(ctx);
                self.freeze_knobs = None;
            }
            if self.frozen.is_none() {
                self.frozen = Some([
                    self.performance.strength.max(0.55),
                    if self.fresh_anchor {
                        self.target[11] * 0.01
                    } else {
                        self.layers[0].region(&p[9..17])
                    },
                    if self.fresh_anchor {
                        self.target[19] * 0.01
                    } else {
                        self.layers[1].region(&p[17..25])
                    },
                ]);
            }
            // Preserve a captured drift offset until the player turns Position.
            // A restored anchor belongs to the current preset's physical knobs.
            let knobs = [self.target[11], self.target[19]];
            if let (Some(last), Some(context)) = (self.freeze_knobs, &mut self.frozen) {
                for i in 0..2 {
                    context[i + 1] = (context[i + 1] + (knobs[i] - last[i]) * 0.01).clamp(0., 1.);
                }
            }
            self.freeze_knobs = Some(knobs);
        } else {
            self.freeze_knobs = None;
            self.frozen = None;
            self.restored = None;
        }
        self.fresh_anchor = false;
        for (idx, layer) in self.layers.iter_mut().enumerate() {
            let slot = &p[(9 + 8 * idx)..(17 + 8 * idx)];
            let frozen = self.frozen.map(|c| (c[0], c[idx + 1]));
            layer.update(
                dt,
                self.rate,
                (self.performance.strength, self.performance.releasing),
                frozen,
                p,
                slot,
            );
        }
    }
    /// Advances one host frame, collecting input peaks for the next control tick.
    /// For mono, the caller duplicates dry input and the engine folds the wet mix.
    /// Stereo uses one linked headroom gain for the wet sum.
    pub fn frame(&mut self, dry: [f32; 2], mono: bool) -> [f32; 2] {
        let dry = dry.map(|x| if x.is_finite() { x } else { 0. });
        self.performance.observe(dry[0], dry[1]);
        if self.until_tick == 0 {
            self.control_tick();
            self.until_tick = self.tick;
        }
        self.until_tick -= 1;
        let a = self.layers[0].render(self.rate, &self.params[9..17]);
        let b = self.layers[1].render(self.rate, &self.params[17..25]);
        let mut wet = [a[0] + b[0], a[1] + b[1]];
        if mono {
            wet = [(wet[0] + wet[1]) * 0.5; 2];
        }
        // Give dry first claim on headroom. Stereo-linked instantaneous attack
        // and 35 ms recovery scale only the added layers near full scale.
        let mut limit = 1.0_f32;
        for (d, w) in dry.into_iter().zip(wet) {
            if w > 0. && d + w > 1. {
                limit = limit.min(((1. - d) / w).max(0.));
            }
            if w < 0. && d + w < -1. {
                limit = limit.min(((-1. - d) / w).max(0.));
            }
        }
        self.wet_limit = limit.min(self.wet_limit + self.recovery * (1. - self.wet_limit));
        [
            dry[0] + wet[0] * self.wet_limit,
            dry[1] + wet[1] * self.wet_limit,
        ]
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod measurements;
