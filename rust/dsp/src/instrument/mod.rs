//! Host-facing stream. Research modules are compiled only for tests or offline replay.
#![forbid(unsafe_code)]

#[cfg(any(test, feature = "i1-replay"))]
#[allow(dead_code)]
pub(crate) mod a2;
#[cfg(any(test, feature = "i1-replay"))]
#[allow(dead_code)]
mod body;
#[cfg(any(test, feature = "i1-replay"))]
#[allow(dead_code)]
mod friction;
#[cfg(any(test, feature = "i1-replay"))]
#[allow(dead_code)]
pub(crate) mod i1;
#[cfg(any(test, feature = "i1-replay"))]
#[allow(dead_code)]
mod legacy;
#[cfg(any(test, feature = "i1-replay"))]
#[allow(dead_code)]
mod o2;
#[cfg(any(test, feature = "i1-replay"))]
#[allow(dead_code)]
mod ring;
#[cfg(any(test, feature = "i1-replay"))]
#[allow(dead_code)]
mod voice;
#[cfg(any(test, feature = "i1-replay"))]
#[allow(dead_code)]
mod waveguide;
#[cfg(feature = "i1-replay")]
pub use legacy::integrated_replay;

use crate::{effect::DirectEffect, filter_bank::BandSplit, output::Output};

/// Physical values of the six faceplate controls. Attack is in ms, the rest in 0..1.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct InstrumentControls {
    pub attack_ms: f64,
    pub character: f64,
    pub noise: f64,
    pub saturation: f64,
    pub spectral_movement: f64,
    pub out: f64,
}

impl InstrumentControls {
    pub(crate) fn finite(self) -> bool {
        [
            self.attack_ms,
            self.character,
            self.noise,
            self.saturation,
            self.spectral_movement,
            self.out,
        ]
        .into_iter()
        .all(f64::is_finite)
    }
}

pub struct Instrument {
    pub(crate) split: BandSplit,
    effect: DirectEffect,
    output: Output,
    meter_release: f64,
    levels: [f64; 2],
}

impl Instrument {
    pub(crate) fn new(rate: f64, frames: usize, channels: usize) -> Option<Self> {
        Some(Self {
            split: BandSplit::new(rate, frames, channels)?,
            effect: DirectEffect::new(rate),
            output: Output::new(rate),
            meter_release: (-1.0 / (0.035 * rate)).exp(),
            levels: [0.; 2],
        })
    }

    pub(crate) fn reset(&mut self) {
        self.split.reset();
        self.effect.reset();
        self.output.reset();
        self.levels = [0.; 2];
    }

    pub(crate) fn input_level(&self) -> f32 {
        self.levels[0].max(self.levels[1]) as f32
    }

    /// Splits one input channel into prepared scratch storage and updates its
    /// meter from sanitized samples before any effect is applied.
    pub(crate) fn ingest(&mut self, ch: usize, input: &[f32]) {
        let level = &mut self.levels[ch];
        self.split.split_channel_observing(ch, input, |sample| {
            *level = sample.abs().max(*level * self.meter_release);
        });
    }

    /// Renders the block already staged by `ingest` for every channel. Staging
    /// all inputs first lets the host reuse its input buffers for output.
    pub(crate) fn render(&mut self, channels: &mut [&mut [f32]], controls: InstrumentControls) {
        self.effect.process(&self.split.bands, channels, controls);
        self.output.process(channels, controls.out);
    }
}

#[cfg(test)]
mod direct_tests {
    use super::*;

    #[test]
    fn prepared_storage_depends_only_on_block_capacity() {
        for rate in [1000., 44100., 192000., 384000.] {
            for channels in 1..=2 {
                for frames in [16, 64, 512, 8192] {
                    let stream = Instrument::new(rate, frames, channels).unwrap();
                    let bands: usize = stream
                        .split
                        .bands
                        .iter()
                        .flatten()
                        .map(|band| band.capacity() * size_of::<f32>())
                        .sum();
                    assert_eq!(bands, 8 * frames * size_of::<f32>());
                    assert!(size_of::<Instrument>() <= 2048);
                    if rate == 192000. && channels == 2 {
                        println!(
                            "frames={frames} fixed={} bands={bands}",
                            size_of::<Instrument>()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn direct_stereo_reset_and_automation_are_sample_continuous() {
        let open = InstrumentControls {
            attack_ms: 0.,
            character: 0.,
            noise: 0.,
            saturation: 0.,
            spectral_movement: 0.,
            out: 0.5,
        };
        let bowed = InstrumentControls {
            attack_ms: 500.,
            character: 1.,
            noise: 1.,
            saturation: 1.,
            spectral_movement: 1.,
            out: 1.,
        };
        let mut a = Instrument::new(48000., 128, 2).unwrap();
        let mut b = Instrument::new(48000., 128, 2).unwrap();
        let play = |s: &mut Instrument, src: &[f32], ctl| {
            let mut l = src.to_vec();
            let mut r = src.iter().map(|x| -x).collect::<Vec<_>>();
            s.ingest(0, &l);
            s.ingest(1, &r);
            s.render(&mut [&mut l, &mut r], ctl);
            assert!(l.iter().zip(r).all(|(&x, y)| x == -y));
            l
        };
        let mut first = Vec::new();
        for pass in 0..2 {
            a.reset();
            b.reset();
            let mut previous = open;
            let mut delivered = Vec::new();
            for block in 0..200 {
                let x: Vec<_> = (0..128)
                    .map(|i| 0.18 * ((block * 128 + i) as f32 * 0.037).sin())
                    .collect();
                let next = if block % 2 == 0 { open } else { bowed };
                let changed = play(&mut a, &x, next);
                let mut later = play(&mut b, &x[..1], previous);
                later.extend(play(&mut b, &x[1..], next));
                assert!(
                    changed
                        .iter()
                        .zip(later)
                        .all(|(v, w)| (v - w).abs() < 0.004)
                );
                delivered.extend(changed);
                previous = next;
            }
            if pass == 0 {
                first = delivered;
            } else {
                assert_eq!(delivered, first);
            }
        }
    }
}
