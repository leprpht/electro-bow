//! Isolated pre-link stereo transaction driven by timestamped external controls.
pub mod capture;
pub mod epoch;
mod levels;
pub mod prepared;
pub mod projection;
pub mod stream;
use super::{
    o2::{O2Coefficients, O2Lane},
    waveguide::Guide,
};
use capture::{Capture, Events};
use prepared::Prepared;
use projection::Support;

#[derive(Clone, Copy, Default)]
pub struct Clock {
    pub generation: u64,
    pub origin: u64,
    pub tick: u64,
}
#[derive(Clone, Copy)]
pub struct Receipt {
    pub generation: u64,
    pub epoch: u64,
    pub rate: f64,
    pub issued: u64,
    pub through: u64,
    pub ranges: [[f64; 2]; 4],
}
impl Receipt {
    fn allows(self, c: Clock, epoch: u64, fs: f64, frame: &Controller) -> bool {
        self.generation == c.generation
            && self.epoch == epoch
            && self.rate == fs
            && (self.issued..=self.through).contains(&c.tick)
            && self
                .ranges
                .iter()
                .zip([frame.hz, frame.speed, frame.force, frame.depth])
                .all(|(&[lo, hi], v)| lo.is_finite() && hi.is_finite() && (lo..=hi).contains(&v))
    }
}
#[derive(Clone, Copy, Default)]
pub enum Update {
    #[default]
    Keep,
    Revoke,
    Grant(Receipt),
}

#[derive(Default, Clone, Copy)]
pub struct Controller {
    pub events: Events,
    pub support: Option<Support>,
    pub identity_stamp: Option<(u64, u64)>,
    pub receipt: Update,
    pub observed: bool,
    pub hz: f64,
    pub speed: f64,
    pub force: f64,
    pub depth: f64,
    pub energy: f64,
    pub signed_gain: f64,
}
#[derive(Clone, Copy, Default)]
pub struct Host {
    pub reset: bool,
    pub character: f64,
    pub direct: [f64; 2],
    pub pre_swell: [f64; 2],
    pub pre_swell_pairs: [[f64; 2]; 2],
    pub lanes: [Controller; 2],
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Output {
    pub normalized: f64,
    pub signed: f64,
    pub energy: f64,
    pub product: f64,
    pub mix: f64,
    pub sample: f32,
}
impl Output {
    fn convert(mut self, character: f64, direct: f64) -> Result<Self, i32> {
        self.mix = (1. - character * self.energy) * direct + character * self.product;
        self.sample = self.mix as f32;
        if self.sample.is_finite() {
            Ok(self)
        } else {
            Err(10)
        }
    }
    fn live(wet: f64, f: &Controller, character: f64, direct: f64) -> Result<Self, i32> {
        let signed = f.signed_gain * wet;
        let product = f.energy * signed;
        if !(0.08..=1.4).contains(&f.signed_gain.abs())
            || !signed.is_finite()
            || !product.is_finite()
        {
            return Err(22);
        }
        if !(0. ..=1.).contains(&f.energy) {
            return Err(10);
        }
        Self {
            normalized: wet,
            signed,
            energy: f.energy,
            product,
            ..Self::default()
        }
        .convert(character, direct)
    }
}
#[cfg(feature = "i1-replay")]
#[derive(Default)]
pub enum ReplayOperand {
    #[default]
    None,
    State(i32),
    M5(f64),
    Delivery(f64),
}
pub struct Lane {
    #[cfg(feature = "i1-replay")]
    pub operand: ReplayOperand,

    guide: Guide,
    electrical: [O2Lane; 4],
    pub capture: Capture,
    pub monitor: epoch::Epoch,
    pub coefficients: [f64; 12],
    receipt: Option<Receipt>,
    pub cache: [f64; 2],
    fade: u32,
    pub physical: u64,
    pub electrical_commits: u64,
    pub invalidations: u64,
    pub fault: Option<i32>,
    pub m5: f64,
    pub q: [f64; 4],
    pub observation: epoch::Observation,
}
impl Lane {
    fn new(p: &Prepared) -> Option<Self> {
        Some(Self {
            guide: Guide::prepare(p.fs)?,
            electrical: Default::default(),
            capture: Capture::new(p),
            monitor: epoch::Epoch::new(p.fs),
            coefficients: [0.; 12],
            receipt: None,
            cache: [0.; 2],
            fade: 0,
            physical: 0,
            electrical_commits: 0,
            invalidations: 0,
            #[cfg(feature = "i1-replay")]
            operand: Default::default(),
            fault: None,
            m5: 0.,
            q: [0.; 4],
            observation: Default::default(),
        })
    }
    fn clear_wet(&mut self, p: &Prepared) {
        self.guide.invalidate();
        self.electrical.iter_mut().for_each(O2Lane::reset);
        self.monitor = epoch::Epoch::new(p.fs);
        self.receipt = None;
        self.coefficients = [0.; 12];
        self.observation = Default::default();
    }
    fn reset(&mut self, p: &Prepared) {
        self.clear_wet(p);
        self.capture.reset();
        self.cache = [0.; 2];
        self.fade = 0;
        self.fault = None;
    }
    fn live(
        &mut self,
        p: &Prepared,
        o2: &O2Coefficients,
        clock: Clock,
        f: &Controller,
        id: u64,
    ) -> Result<f64, i32> {
        let (sample, observation) = self
            .guide
            .tick_observed(f.hz, f.speed, f.force)
            .map_err(|_| 20)?
            .ok_or(20)?;
        self.physical += 1;
        self.m5 = sample.audio;
        let v = observation.velocity();
        for ((path, q), depth) in self
            .electrical
            .iter_mut()
            .zip(&mut self.q)
            .zip([0., 0.5, 1., f.depth])
        {
            *q = path.tick(o2, v, depth).map_err(|_| 21)?;
        }
        self.electrical_commits += 1;
        for (c, goal) in self.coefficients.iter_mut().zip(self.capture.target) {
            *c += p.coefficient_alpha * (goal - *c);
        }
        match f.receipt {
            Update::Keep => {}
            Update::Revoke => self.receipt = None,
            Update::Grant(r) => {
                self.receipt =
                    (r.issued == clock.tick && r.allows(clock, id, p.fs, f)).then_some(r);
            }
        }
        let input = epoch::Input {
            hz: f.hz,
            m5: self.m5,
            q: self.q,
            coefficients: &self.coefficients,
            observed: f.observed,
            permitted: self.receipt.is_some_and(|r| r.allows(clock, id, p.fs, f)),
        };
        #[cfg(feature = "i1-replay")]
        let input = match std::mem::take(&mut self.operand) {
            ReplayOperand::State(site) => {
                self.observation = self.monitor.probe(input, p.ramp, site)?;
                return Ok(self.observation.wet[3]);
            }
            ReplayOperand::M5(m5) => epoch::Input { m5, ..input },
            ReplayOperand::Delivery(q) => {
                let mut taps = input.q;
                taps[3] = q;
                epoch::Input { q: taps, ..input }
            }
            ReplayOperand::None => input,
        };
        self.observation = self.monitor.tick(input, p.ramp)?;
        Ok(self.observation.wet[3])
    }
    fn tick(
        &mut self,
        p: &Prepared,
        o2: &O2Coefficients,
        clock: Clock,
        host: &Host,
        j: usize,
    ) -> Result<Output, i32> {
        let f = &host.lanes[j];
        let character = host.character;
        let direct = host.direct[j];
        self.fault = None;
        if self.fade == 0 {
            let before = self.capture.live;
            self.capture.update(p, clock, f);
            let changed = self.capture.live != before;
            if changed {
                self.clear_wet(p);
                self.cache = [0.; 2];
            }
            if let Some((_, id)) = self.capture.live {
                let launch = if changed {
                    self.guide.launch(f.hz, f.speed).map_err(|_| 20)
                } else {
                    Ok(())
                };
                match launch
                    .and_then(|()| self.live(p, o2, clock, f, id))
                    .and_then(|wet| Output::live(wet, f, character, direct))
                {
                    Ok(out) => {
                        self.cache = [out.energy, out.product];
                        return Ok(out);
                    }
                    Err(site) => {
                        self.fault = Some(site);
                        self.invalidations += 1;
                        self.capture.retire();
                        self.clear_wet(p);
                        self.fade = p.ramp;
                    }
                }
            }
        }
        let mut out = Output::default();
        if self.fade > 0 {
            self.fade -= 1;
            let scale = f64::from(self.fade) / f64::from(p.ramp);
            out.energy = scale * self.cache[0];
            out.product = scale * self.cache[1];
            if self.fade == 0 {
                self.cache = [0.; 2];
            }
        }
        out.convert(character, direct)
    }
}

pub struct Stereo {
    pub clock: Clock,
    pub prepared: Prepared,
    o2: O2Coefficients,
    pub lanes: [Lane; 2],
}
impl Stereo {
    pub fn prepare(fs: f64) -> Option<Self> {
        let prepared = Prepared::new(fs)?;
        let lanes = [Lane::new(&prepared)?, Lane::new(&prepared)?];
        Some(Self {
            clock: Clock::default(),
            prepared,
            lanes,
            o2: O2Coefficients::prepare(fs).ok()?,
        })
    }
    pub(super) fn reset_clock(&mut self) -> Result<(), i32> {
        self.clock.generation = self.clock.generation.checked_add(1).ok_or(23)?;
        self.clock.origin = self.clock.tick;
        for lane in &mut self.lanes {
            lane.reset(&self.prepared);
        }
        Ok(())
    }
    pub(super) fn live_tick(
        &mut self,
        voices: &mut [super::voice::Voice; 2],
        selector: &super::a2::Selector,
        host: &mut Host,
        channels: usize,
        controls: super::InstrumentControls,
    ) -> Result<[f32; 2], i32> {
        let next = self.clock.tick.checked_add(1).ok_or(23)?;
        let age = self.clock.tick - self.clock.origin;
        let mut samples = [0.; 2];
        for (j, voice) in voices.iter_mut().enumerate().take(channels) {
            let lane = &mut self.lanes[j];
            lane.capture.condition(
                &self.prepared,
                age,
                host.pre_swell[j],
                host.pre_swell_pairs[j],
            );
            if lane.fade == 0 {
                let frame = (age + 1)
                    .is_multiple_of(self.prepared.a2_hop as u64)
                    .then(|| selector.frame(&self.prepared, self.clock, &lane.capture));
                host.lanes[j] = voice.tick(
                    &self.prepared,
                    self.clock,
                    &lane.capture,
                    frame,
                    host.pre_swell[j],
                    controls,
                );
            }
            let output = lane.tick(&self.prepared, &self.o2, self.clock, host, j)?;
            samples[j] = output.sample;
            if lane.fault.is_some() {
                voice.reset();
            }
        }
        self.clock.tick = next;
        Ok(samples)
    }
    pub fn tick(&mut self, host: &Host) -> Result<[Output; 2], i32> {
        let next = self.clock.tick.checked_add(1).ok_or(23)?;
        if host.reset {
            self.reset_clock()?;
        }
        let pair = std::array::from_fn(|j| {
            self.lanes[j].capture.condition(
                &self.prepared,
                self.clock.tick - self.clock.origin,
                host.pre_swell[j],
                host.pre_swell_pairs[j],
            );
            self.lanes[j].tick(&self.prepared, &self.o2, self.clock, host, j)
        });
        self.clock.tick = next;
        let [left, right] = pair;
        Ok([left?, right?])
    }
    pub fn process(&mut self, frames: &[Host], output: &mut [[f32; 2]]) -> Result<(), i32> {
        if frames.len() != output.len() {
            return Err(23);
        }
        for (host, out) in frames.iter().zip(output) {
            *out = self.tick(host)?.map(|s| s.sample);
        }
        Ok(())
    }
}
/// Replay a passive electrical tail through the actual four O2 and I1 banks.
/// The caller supplies zero committed velocity during this isolated tail probe.
#[cfg(feature = "i1-replay")]
impl Lane {
    pub fn seed_electrical_tail(&mut self, x: f64) {
        for path in &mut self.electrical {
            path.seed_tail(x);
        }
    }
    fn tail_tick(&mut self, p: &Prepared, o2: &O2Coefficients) -> Result<f64, i32> {
        for (path, q) in self.electrical.iter_mut().zip(&mut self.q) {
            *q = path.tick(o2, 0., 0.5).map_err(|_| 21)?;
        }
        let obs = self.monitor.tick(
            epoch::Input {
                hz: 196.,
                m5: 0.,
                q: self.q,
                coefficients: &[0.25; 12],
                observed: false,
                permitted: false,
            },
            p.ramp,
        )?;
        Ok(obs.wet[3])
    }
}
#[cfg(feature = "i1-replay")]
impl Stereo {
    pub fn passive_tick(&mut self) -> Result<[f64; 2], i32> {
        let [left, right] = &mut self.lanes;
        Ok([
            left.tail_tick(&self.prepared, &self.o2)?,
            right.tail_tick(&self.prepared, &self.o2)?,
        ])
    }
    pub fn subnormal_histories(&self) -> [bool; 2] {
        [
            self.lanes
                .iter()
                .all(|l| l.electrical.iter().all(O2Lane::has_subnormal)),
            self.lanes.iter().all(|l| l.monitor.has_subnormal()),
        ]
    }
}
