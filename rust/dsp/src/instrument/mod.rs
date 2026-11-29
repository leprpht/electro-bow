//! Six-control production instrument. Per-stream storage is prepared off the audio thread.
#![forbid(unsafe_code)]

#[allow(dead_code)]
pub(crate) mod a2;
mod body;
#[allow(dead_code)]
pub(crate) mod i1;
mod voice;
// Internal physical modules are shared by live rendering and component qualification.
#[cfg_attr(not(test), allow(dead_code))]
mod friction;
#[cfg_attr(not(test), allow(dead_code))]
mod o2;
#[cfg_attr(not(test), allow(dead_code))]
mod ring;
#[cfg_attr(not(test), allow(dead_code))]
mod waveguide;

use crate::{attack::Attack, filter_bank::BandSplit, output::Output};
use body::Body;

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

/// Opaque state of the production C API.
struct Physical {
    stereo: i1::Stereo,
    voices: [voice::Voice; 2],
    selector: a2::Selector,
    source: [Vec<[f32; 3]>; 2],
    attack_ms: Option<f64>,
}
enum Engine {
    Physical(Box<Physical>),
    Legacy(Box<Body>),
}

pub struct Instrument {
    pub(crate) split: BandSplit,
    attack: Attack,
    engine: Engine,
    output: Output,
    depths: Option<[f64; 4]>,
    smoothing: f64,
    meter_release: f64,
    levels: [f64; 2],
}

impl Instrument {
    pub(crate) fn new(rate: f64, frames: usize, channels: usize) -> Option<Self> {
        let split = BandSplit::new(rate, frames, channels)?;
        let engine = if (32000. ..=192000.).contains(&rate) {
            let mut source = [Vec::new(), Vec::new()];
            for ch in &mut source[..channels] {
                ch.try_reserve_exact(frames).ok()?;
                ch.resize(frames, [0.; 3]);
            }
            Engine::Physical(Box::new(Physical {
                stereo: i1::Stereo::prepare(rate)?,
                voices: Default::default(),
                selector: Default::default(),
                source,
                attack_ms: None,
            }))
        } else {
            Engine::Legacy(Box::new(Body::new(rate)))
        };
        Some(Self {
            split,
            attack: Attack::new(rate),
            engine,
            output: Output::new(rate),
            depths: None,
            smoothing: 1.0 - (-1.0 / (0.015 * rate)).exp(),
            meter_release: (-1.0 / (0.035 * rate)).exp(),
            levels: [0.; 2],
        })
    }

    pub(crate) fn reset(&mut self) {
        self.split.reset();
        self.attack.reset();
        match &mut self.engine {
            Engine::Legacy(body) => body.reset(),
            Engine::Physical(p) => {
                let _ = p.stereo.reset_clock();
                p.voices.iter_mut().for_each(voice::Voice::reset);
                p.attack_ms = None;
            }
        }
        self.output.reset();
        self.depths = None;
        self.levels = [0.; 2];
    }

    pub(crate) fn input_level(&self) -> f32 {
        self.levels[0].max(self.levels[1]) as f32
    }

    pub(crate) fn ingest(&mut self, ch: usize, input: &[f32]) {
        let mut level = self.levels[ch];
        self.split.split_channel_observing(ch, input, |sample| {
            level = sample.abs().max(level * self.meter_release);
        });
        if let Engine::Physical(p) = &mut self.engine {
            let bands = &self.split.bands;
            for (i, (&x, entry)) in input.iter().zip(&mut p.source[ch]).enumerate() {
                *entry = [
                    if x.is_finite() {
                        x.clamp(-16., 16.)
                    } else {
                        f32::NAN
                    },
                    bands[0][ch][i] + bands[1][ch][i],
                    bands[2][ch][i] + bands[3][ch][i],
                ];
            }
        }
        self.levels[ch] = level;
    }

    pub(crate) fn render(&mut self, channels: &mut [&mut [f32]], controls: InstrumentControls) {
        let samples = channels[0].len();
        let bands = &mut self.split.bands;
        self.attack
            .process(bands, channels.len(), samples, controls.attack_ms);
        let targets = [
            controls.character,
            controls.noise,
            controls.saturation,
            controls.spectral_movement,
        ]
        .map(|v| v.clamp(0., 1.));
        let depths = self.depths.get_or_insert(targets);
        for i in 0..samples {
            for (value, target) in depths.iter_mut().zip(targets) {
                *value += self.smoothing * (target - *value);
            }
            let [character, noise, saturation, movement] = *depths;
            let body = match &mut self.engine {
                Engine::Physical(p) => {
                    let target = controls.attack_ms.clamp(0., 500.);
                    let attack = p.attack_ms.get_or_insert(target);
                    *attack += self.smoothing * (target - *attack);
                    let settings = InstrumentControls {
                        attack_ms: *attack,
                        character,
                        noise,
                        saturation,
                        spectral_movement: movement,
                        ..controls
                    };
                    let mut host = i1::Host {
                        character,
                        ..Default::default()
                    };
                    for ch in 0..channels.len() {
                        let [x, low, high] = p.source[ch][i].map(f64::from);
                        host.pre_swell[ch] = x;
                        host.pre_swell_pairs[ch] = [low, high];
                        host.direct[ch] = bands.iter().map(|b| f64::from(b[ch][i])).sum();
                    }
                    let pair = p
                        .stereo
                        .live_tick(
                            &mut p.voices,
                            &p.selector,
                            &mut host,
                            channels.len(),
                            settings,
                        )
                        .unwrap_or([0.; 2]);
                    for (ch, x) in channels.iter_mut().zip(pair) {
                        ch[i] = x;
                    }
                    continue;
                }
                Engine::Legacy(body) => body,
            };
            let (scatter, blend) = body.modulation(noise, movement);
            let mix = 0.66 * character * (2.0 - character);
            // The two pickups discard off-resonance energy. A fixed mix curve
            // limits the level drop without following chord peaks.
            let pickup_trim = 1.0 + 0.90 * mix;
            for (ch, output) in channels.iter_mut().enumerate() {
                let input = std::array::from_fn(|band| f64::from(bands[band][ch][i]));
                let direct = input.iter().sum::<f64>();
                let body = body.pickup(ch, input, scatter, blend, saturation);
                output[i] = ((direct + mix * (body - direct)) * pickup_trim) as f32;
            }
        }
        self.output.process(channels, controls.out);
    }
}

#[cfg(test)]
mod tests;

/// Offline access to the production stream. These probes are absent from the plugin.
#[cfg(feature = "i1-replay")]
pub mod integrated_replay {
    use super::*;
    pub struct Stream(Instrument);
    #[derive(Clone, Copy)]
    pub struct Observation {
        pub owner: Option<(u64, u64)>,
        pub commits: u64,
        pub faults: u64,
        pub cache: [f64; 2],
        pub permission: f64,
        pub has_feature: bool,
        pub m5: f64,
        pub generation: u64,
    }
    impl Stream {
        pub fn new(fs: f64, capacity: usize) -> Option<Self> {
            Instrument::new(fs, capacity, 2).map(Self)
        }
        pub fn process(
            &mut self,
            left: &mut [f32],
            right: &mut [f32],
            settings: InstrumentControls,
        ) {
            assert_eq!(left.len(), right.len());
            self.0.ingest(0, left);
            self.0.ingest(1, right);
            self.0.render(&mut [left, right], settings);
        }
        pub fn reset(&mut self) {
            self.0.reset();
        }
        fn physical(&self) -> &Physical {
            let Engine::Physical(p) = &self.0.engine else {
                panic!("unsupported test rate")
            };
            p
        }
        pub fn observe(&self, ch: usize) -> Observation {
            let stereo = &self.physical().stereo;
            let l = &stereo.lanes[ch];
            Observation {
                owner: l.capture.live.map(|(t, e)| (t.serial, e)),
                commits: l.physical,
                faults: l.invalidations,
                cache: l.cache,
                permission: l.observation.scale,
                has_feature: l.capture.held.is_some(),
                m5: l.m5,
                generation: stereo.clock.generation,
            }
        }
        pub fn carrier(&self, ch: usize) -> (f64, f64) {
            let lane = &self.physical().stereo.lanes[ch];
            (lane.observation.wet[3], lane.q[3])
        }
        pub fn protection(&self) -> (f64, f64) {
            (self.0.output.peak, self.0.output.gain)
        }
        pub fn inject_fault(&mut self) {
            if let Engine::Physical(p) = &mut self.0.engine {
                p.stereo.lanes[0].monitor.phase = f64::INFINITY;
            }
        }
        pub fn storage(&self) -> [usize; 5] {
            let p = self.physical();
            let bands = self
                .0
                .split
                .bands
                .iter()
                .flatten()
                .map(|v| v.capacity() * size_of::<f32>())
                .sum();
            let source = p
                .source
                .iter()
                .map(|v| v.capacity() * size_of::<[f32; 3]>())
                .sum();
            let prepared = &p.stereo.prepared;
            let rings = 4 * ((prepared.fs / 65.).ceil() as usize + 4) * size_of::<f64>();
            let histories = prepared.a1.bytes()
                + prepared.i1.bytes()
                + p.stereo
                    .lanes
                    .iter()
                    .map(|l| l.capture.heap_bytes())
                    .sum::<usize>();
            [
                size_of::<Instrument>() + size_of::<Physical>(),
                histories,
                rings,
                bands,
                source,
            ]
        }
    }
}
