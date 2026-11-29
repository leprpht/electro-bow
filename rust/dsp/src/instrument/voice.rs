//! A3 uses only the current lane's pre-Attack observations and host clock.
use super::{
    InstrumentControls,
    a2::Frame,
    i1::{
        Clock, Controller, Receipt, Update,
        capture::{Capture, Gesture},
        prepared::Prepared,
        projection::{Support, Token},
    },
};

#[derive(Default)]
struct Confirmation {
    last: f64,
    count: u8,
    peak: f64,
}
impl Confirmation {
    fn observe(&mut self, hz: Option<f64>, amplitude: f64) {
        let Some(hz) = hz else {
            *self = Self::default();
            return;
        };
        if self.count == 0 || (hz / self.last).log2().abs() * 1200. > 65. {
            self.count = 0;
            self.peak = 0.;
        }
        self.last = hz;
        self.peak = self.peak.max(amplitude);
        self.count = self.count.saturating_add(1);
    }
}
struct Acquisition {
    token: Token,
    event: u64,
    peak: f64,
    sign: f64,
    confirmed: Option<(f64, u64)>,
}
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Bowed,
    Hold,
    Release,
}
struct Stroke {
    token: Token,
    phase: Phase,
    hz: f64,
    accepted: f64,
    multiplier: f64,
    retune: usize,
    supported: u64,
    unvoiced: Option<u64>,
    gain: f64,
    dynamic: f64,
    brightness: f64,
    live_dynamic: f64,
    live_brightness: f64,
    speed: f64,
    ratio: f64,
    energy: f64,
    remaining: u64,
    decrement: f64,
}
fn dynamics(a: f64) -> f64 {
    ((20. * a.max(1e-6).log10() + 52.) / 40.).clamp(0., 1.)
}
fn ratio(saturation: f64, u: f64, b: f64) -> f64 {
    1.2 + 1.2 * (0.5 * saturation + 0.25 * (u + b)).clamp(0., 1.)
}
impl Stroke {
    fn release(&mut self, n: u64) {
        if self.phase != Phase::Release || n < self.remaining {
            self.phase = Phase::Release;
            self.remaining = n;
            self.decrement = self.energy / n as f64;
        }
    }
}
pub(super) struct Voice {
    serial: u64,
    floor: f64,
    armed: bool,
    last_pick: Option<u64>,
    last_input: u64,
    mute_level: Option<f64>,
    confirm: Confirmation,
    pending: Option<Acquisition>,
    stroke: Option<Stroke>,
}
impl Default for Voice {
    fn default() -> Self {
        Self {
            serial: 0,
            floor: 0.00032,
            armed: true,
            last_pick: None,
            last_input: 0,
            mute_level: None,
            confirm: Default::default(),
            pending: None,
            stroke: None,
        }
    }
}
impl Voice {
    pub fn reset(&mut self) {
        *self = Self {
            serial: self.serial,
            ..Self::default()
        };
    }
    fn open(&mut self, clock: Clock, peak: f64, sign: f64) -> Option<Token> {
        self.serial = self.serial.checked_add(1)?;
        let token = Token {
            generation: clock.generation,
            serial: self.serial,
        };
        self.pending = Some(Acquisition {
            token,
            event: clock.tick,
            peak,
            sign: if sign < 0. { -1. } else { 1. },
            confirmed: None,
        });
        Some(token)
    }
    pub fn tick(
        &mut self,
        p: &Prepared,
        c: Clock,
        cap: &Capture,
        frame: Option<Frame>,
        x: f64,
        controls: InstrumentControls,
    ) -> Controller {
        let mut out = Controller::default();
        let tick = c.tick;
        let age = tick - c.origin;
        out.events.generation = c.generation;
        if (age + 1).is_multiple_of(p.hop as u64) {
            out.identity_stamp = Some((c.generation, tick));
        }
        if x.abs() > 0.0001 {
            self.last_input = tick;
        }
        if self.pending.as_ref().is_some_and(|a| {
            a.confirmed.map_or(
                tick - a.event >= p.acquisition_expiry_ticks,
                |(_, through)| tick > through,
            )
        }) {
            self.pending = None;
            self.confirm = Default::default();
        }
        if let Some(f) = frame {
            self.observe(p, c, cap, f, controls, &mut out);
        }
        if let Some(s) = &mut self.stroke {
            if s.phase != Phase::Release
                && (tick - s.supported >= (0.750 * p.fs).round() as u64
                    || tick - self.last_input >= (0.800 * p.fs).round() as u64
                    || s.unvoiced
                        .is_some_and(|t| tick - t >= (0.060 * p.fs).round() as u64))
            {
                s.release((0.100 * p.fs).round() as u64);
                self.pending = None;
                out.events.gesture = Gesture::Timeout;
            }
            if s.phase == Phase::Release {
                s.remaining -= 1;
                s.energy = (s.energy - s.decrement).max(0.);
                if s.remaining == 0 {
                    out.events.dispose = Some(s.token.serial);
                    self.stroke = None;
                }
            }
        }
        let mut launched = false;
        if self.stroke.is_none()
            && let Some((hz, _)) = self.pending.as_ref().and_then(|a| a.confirmed)
        {
            let a = self.pending.take().unwrap();
            let dynamic = dynamics(a.peak);
            let brightness = cap.levels.brightness();
            self.stroke = Some(Stroke {
                token: a.token,
                phase: Phase::Bowed,
                hz,
                accepted: hz,
                multiplier: 1.,
                retune: 0,
                supported: tick,
                unvoiced: None,
                gain: a.sign * (a.peak / 0.14).clamp(0.08, 1.4),
                dynamic,
                brightness,
                live_dynamic: dynamic,
                live_brightness: brightness,
                speed: 0.06 + 0.10 * dynamic,
                ratio: ratio(controls.saturation, dynamic, brightness),
                energy: 0.,
                remaining: 0,
                decrement: 0.,
            });
            out.events.launch = Some((a.token, a.token.serial));
            launched = true;
        }
        let Some(s) = &mut self.stroke else {
            return out;
        };
        if s.retune > 0 {
            s.hz = (s.hz * s.multiplier).clamp(65., 1320.);
            s.retune -= 1;
        }
        if s.phase != Phase::Release && !launched {
            s.energy = (s.energy + 1. / (p.fs * (controls.attack_ms * 0.001).max(0.008))).min(1.);
        }
        s.speed += p.coefficient_alpha * (0.06 + 0.10 * s.live_dynamic - s.speed);
        s.ratio += p.coefficient_alpha
            * (ratio(controls.saturation, s.live_dynamic, s.live_brightness) - s.ratio);
        out.hz = s.hz;
        out.speed = s.speed.clamp(0.06, 0.16);
        out.force = if s.phase == Phase::Release {
            0.
        } else {
            s.ratio.clamp(1.2, 2.4) * out.speed / 1.65
        };
        out.depth = controls.noise;
        out.energy = s.energy;
        out.signed_gain = s.gain;
        out.observed = s.phase == Phase::Bowed;
        if !out.observed || launched {
            out.receipt = Update::Revoke;
        } else if let Some(support) = out.support
            && support.good(s.token)
            && cap.live == Some((s.token, s.token.serial))
        {
            // An actual supported observation in the current physical epoch.
            // Limit pitch authority to the measured track and its M2 hop slew.
            let span = (4. * p.a2_hop as f64 / p.fs).exp2();
            out.receipt = Update::Grant(Receipt {
                generation: c.generation,
                epoch: s.token.serial,
                rate: p.fs,
                issued: tick,
                through: tick.saturating_add(p.a2_hop as u64 - 1),
                ranges: [
                    [out.hz.min(support.hz) / span, out.hz.max(support.hz) * span],
                    [0.06, 0.16],
                    [1.2 * 0.06 / 1.65, 2.4 * 0.16 / 1.65],
                    [0., 1.],
                ],
            });
        }
        out
    }
    fn observe(
        &mut self,
        p: &Prepared,
        c: Clock,
        cap: &Capture,
        f: Frame,
        controls: InstrumentControls,
        out: &mut Controller,
    ) {
        let a = f.fast;
        let slow = cap.levels.slow();
        let on = (6. * self.floor).max(0.002);
        let keep = (3. * self.floor).max(0.001);
        let tick = c.tick;
        let previous = cap.levels.amplitude_ago(1);
        if a < 1.18 * slow.max(keep) {
            self.armed = true;
        }
        // A quiet threshold crossing opens an idle lane. A sounding note requires
        // a pick rise: fast-level ripple can cross the threshold during natural decay.
        let opening = self.stroke.is_none() && previous < on && a >= on;
        let pick = (opening || self.armed && a > on && a > 1.65 * slow.max(keep))
            && self
                .last_pick
                .is_none_or(|t| tick - t >= (0.055 * p.fs).round() as u64);
        let old = cap.levels.amplitude_ago(4);
        let muted = self
            .mute_level
            .take()
            .is_some_and(|v| a < keep.max(0.16 * v));
        if !muted && old > 4. * on && a < keep.max(0.16 * old) {
            self.mute_level = Some(old);
        }
        let strong = f.hz.filter(|_| f.start && a >= on);
        let good = f.hz.filter(|_| f.follow && a >= keep);
        if pick {
            self.confirm = Default::default();
            self.last_pick = Some(tick);
            self.armed = false;
            if let Some(token) = self.open(c, a, cap.levels.signed_peak()) {
                out.events.gesture = Gesture::Pick(token);
            }
            if let Some(s) = &mut self.stroke {
                s.release(u64::from(p.ramp));
            }
        } else if muted && (self.stroke.is_some() || self.pending.is_some()) {
            if let Some(s) = &mut self.stroke {
                s.release((0.035 * p.fs).round() as u64);
            }
            self.pending = None;
            self.confirm = Default::default();
            out.events.gesture = Gesture::Mute;
        } else if let Some(s) = &mut self.stroke
            && s.phase != Phase::Release
        {
            let jump = good.is_some_and(|hz| (hz / s.accepted).log2().abs() * 1200. > 150.);
            if let Some(hz) = good.filter(|_| !jump) {
                s.phase = Phase::Bowed;
                s.supported = tick;
                s.unvoiced = None;
                let max = 4. * p.a2_hop as f64 / p.fs;
                s.multiplier = ((hz / s.hz).log2().clamp(-max, max) / p.a2_hop as f64).exp2();
                s.retune = p.a2_hop;
                s.accepted = hz;
                s.live_dynamic = 0.65 * s.dynamic + 0.35 * dynamics(slow);
                s.live_brightness = 0.5 * (s.brightness + cap.levels.brightness());
                self.confirm = Default::default();
                out.events.gesture = Gesture::Compatible;
            } else {
                s.phase = Phase::Hold;
                if a >= on && good.is_none() {
                    s.unvoiced.get_or_insert(tick);
                } else {
                    s.unvoiced = None;
                }
                out.events.gesture = Gesture::Hold;
                self.confirm.observe(strong.filter(|_| jump), a);
                if self.confirm.count >= 3 {
                    s.release(u64::from(p.ramp));
                    let peak = self.confirm.peak;
                    if let Some(token) = self.open(c, peak, cap.levels.signed_peak()) {
                        out.events.gesture = Gesture::Change(token);
                    }
                }
            }
        } else if self.stroke.is_none() && self.pending.is_none() {
            self.confirm.observe(strong, a);
            if self.confirm.count >= 2 {
                if let Some(token) = self.open(c, self.confirm.peak, cap.levels.signed_peak()) {
                    out.events.gesture = Gesture::Change(token);
                }
            } else if strong.is_none() && a < 0.004 {
                self.floor = (self.floor
                    + (-(-((p.a2_hop as f64) / p.fs)).exp_m1()) * (a - self.floor))
                    .clamp(0.0001, 0.002);
            }
        }
        if let Some(pending) = &mut self.pending {
            pending.peak = pending.peak.max(a);
            let fresh = matches!(out.events.gesture, Gesture::Change(_));
            let d = p.a1.decimation;
            let w = (p.fs / d as f64 / 65.).ceil() as usize;
            if !fresh && pending.confirmed.is_none() {
                self.confirm.observe(
                    strong.filter(|_| tick - pending.event >= ((2 * w + 16) * d) as u64),
                    a,
                );
            }
            if self.confirm.count >= 2
                && pending.confirmed.is_none()
                && let Some(hz) = strong
            {
                let through = tick.saturating_add(p.a2_hop as u64);
                pending.confirmed = Some((hz, through));
                out.events.confirm = Some((pending.token, through));
                self.confirm = Default::default();
            }
        }
        if let Some(hz) = good
            && let Some(owner) = self.pending.as_ref().map(|a| a.token).or_else(|| {
                self.stroke
                    .as_ref()
                    .filter(|s| s.phase == Phase::Bowed)
                    .map(|s| s.token)
            })
        {
            out.support = Some(Support {
                owner,
                tick,
                hz,
                quality: f.quality,
                amplitude: a,
                floor: self.floor,
                movement: controls.spectral_movement,
                supported: true,
                compatible: true,
            });
        }
    }
}
