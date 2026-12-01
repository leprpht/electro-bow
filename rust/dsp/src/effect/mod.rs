//! Source-driven polyphonic bow effect. Every signal path has direct feedthrough
//! or a short, input-excited history. All storage is prepared by Instrument.
#![forbid(unsafe_code)]
mod articulation;
mod envelope;
mod texture;

use crate::{InstrumentControls, mode::Mode};
use envelope::{Ballistics, Envelope};

pub(crate) struct DirectEffect {
    envelopes: [[Envelope; 4]; 2],
    articulation: [articulation::Articulation; 2],
    timing: articulation::Timing,
    body: [Mode; 2],
    ballistics: Ballistics,
    texture: texture::Texture,
    samples_per_ms: f64,
    control_step: f64,
    settings: Option<[f64; 5]>,
}

impl DirectEffect {
    pub fn new(rate: f64) -> Self {
        Self {
            envelopes: Default::default(),
            articulation: Default::default(),
            timing: articulation::Timing::new(rate),
            body: [(440.0, 0.85), (1450.0, 1.10)]
                .map(|(hz, q)| Mode::new(hz * (1.0 / rate).min(0.4 / 1450.0), q)),
            ballistics: Ballistics::new(rate),
            texture: texture::Texture::new(rate),
            samples_per_ms: rate * 0.001 / std::f64::consts::LN_10,
            control_step: 1.0 - (-1.0 / (0.012 * rate)).exp(),
            settings: None,
        }
    }

    pub fn reset(&mut self) {
        self.envelopes = Default::default();
        self.articulation = Default::default();
        self.texture.reset();
        self.body.iter_mut().for_each(Mode::reset);
        self.settings = None;
    }

    pub fn process(
        &mut self,
        bands: &[[Vec<f32>; 2]; 4],
        channels: &mut [&mut [f32]],
        p: InstrumentControls,
    ) {
        let target = [
            p.attack_ms.clamp(0., 500.) * self.samples_per_ms,
            p.character.clamp(0., 1.),
            p.noise.clamp(0., 1.),
            p.saturation.clamp(0., 1.),
            p.spectral_movement.clamp(0., 1.),
        ];
        let settings = self.settings.get_or_insert(target);
        for i in 0..channels[0].len() {
            for (value, wanted) in settings.iter_mut().zip(target) {
                *value += self.control_step * (wanted - *value);
            }
            let [attack, character, noise, saturation, movement] = *settings;
            let rub = self.texture.coefficient();
            let steps = [0.85, 0.95, 1.10, 1.25].map(|weight| 1.0 / (1.0 + attack * weight));
            let depth = attack / (attack + 9.0 * self.samples_per_ms).max(f64::MIN_POSITIVE);
            for (ch, out) in channels.iter_mut().enumerate() {
                let mut direct = 0.0;
                let mut wet = [0.0; 4];
                let lane = &mut self.envelopes[ch];
                let samples = std::array::from_fn(|b| f64::from(bands[b][ch][i]));
                let strength = self.articulation[ch].observe(samples, &self.timing);
                for b in 0..4 {
                    let x = samples[b];
                    let (shaped, supported) = lane[b].apply(
                        x,
                        steps[b],
                        depth * strength[b],
                        self.timing.close_step,
                        &self.ballistics,
                    );
                    direct += shaped;
                    wet[b] = supported;
                    if b < 2 {
                        // Smooth odd saturation on the lower bands only. Parallel
                        // blend retains the chord's fundamentals at high input level.
                        // Set drive before makeup so a fading tail cannot earn more distortion.
                        let drive = 4.0 * shaped;
                        let rounded = supported / (1.0 + drive * drive).sqrt();
                        wet[b] += 0.38 * saturation * (rounded - supported);
                    }
                }
                let levels = lane.each_ref().map(|env| env.level);
                let bright = (levels[2] + levels[3]) / (0.0005 + levels.iter().sum::<f64>());
                let response = movement * bright;
                // Keep upper residual detail audible over the much quieter
                // low-mid-driven, filtered contact grain.
                let contact = levels[1] / (0.015 + levels[1]);
                let texture = noise
                    * ((0.12 + 0.32 * contact) * (wet[3] + 0.28 * wet[2])
                        + 0.045 * rub * (wet[0] + wet[1]));
                let lower = self.body[0].tick(ch, wet[1]);
                let upper = self.body[1].tick(ch, wet[2]);
                let colored = wet[0]
                    + wet[1]
                    + (0.93 - 0.18 * response) * wet[2]
                    + (0.73 - 0.36 * response) * wet[3]
                    + texture
                    + (0.08 + 0.25 * response) * lower
                    + (0.04 + 0.18 * response) * upper;
                out[i] = (direct + character * (colored - direct)) as f32;
            }
        }
        for mode in &mut self.body {
            for state in mode.history.iter_mut().flatten() {
                if state.abs() < 1e-28 {
                    *state = 0.0;
                }
            }
        }
    }
}
